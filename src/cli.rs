use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use dialoguer::Select;
use rustybottles::{
    ExecutableSelector, ExtractionBackend, InstallRequest, SelectionMode, install_game,
    list_executables_with_settings,
};

#[derive(Debug, Parser)]
#[command(version, about = "Extract applications into an installation directory")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Install {
        /// Archive, directory, or individual file to install.
        archive: PathBuf,

        /// Configuration file (defaults to rustybottles.toml in the current directory or home).
        #[arg(short, long)]
        config: Option<PathBuf>,

        /// Existing parent directory in which the game folder will be created.
        #[arg(long, required_unless_present = "list_executables")]
        target: Option<PathBuf>,

        /// List executable paths without installing.
        #[arg(long, conflicts_with = "exe")]
        list_executables: bool,

        /// Install the entire extracted archive instead of the selected executable's folder.
        #[arg(long, conflicts_with = "exe")]
        deep_copy: bool,

        /// Exact executable path relative to the extracted archive root.
        #[arg(long, value_name = "PATH")]
        exe: Option<PathBuf>,

        /// Extraction backend; builtin is the default when compiled in.
        #[arg(long, value_enum, default_value_t = CliExtractionBackend::default())]
        backend: CliExtractionBackend,
    },
}

#[derive(Debug, Default, Clone, Copy, ValueEnum)]
enum CliExtractionBackend {
    #[cfg_attr(not(feature = "builtin-unpacking"), default)]
    Command,

    #[cfg(feature = "builtin-unpacking")]
    #[default]
    Builtin,
}

impl From<CliExtractionBackend> for ExtractionBackend {
    fn from(backend: CliExtractionBackend) -> Self {
        match backend {
            CliExtractionBackend::Command => Self::Command,
            #[cfg(feature = "builtin-unpacking")]
            CliExtractionBackend::Builtin => Self::Builtin,
        }
    }
}

pub(super) fn run() -> Result<()> {
    match Cli::parse().command {
        Command::Install {
            archive,
            target,
            backend,
            config,
            deep_copy,
            exe,
            list_executables: list,
        } => {
            let config = load_config(config)?;

            if list {
                let recursive = config
                    .as_ref()
                    .and_then(|cfg| cfg.extract.as_ref())
                    .is_none_or(|cfg| cfg.extract_recursive);
                let pattern = config
                    .as_ref()
                    .and_then(|cfg| cfg.executable.as_ref())
                    .map_or("*.exe", |cfg| cfg.search_pattern.as_str());
                for path in list_executables_with_settings(
                    &archive,
                    backend.into(),
                    recursive,
                    pattern,
                    config
                        .as_ref()
                        .and_then(|cfg| cfg.extract.as_ref())
                        .and_then(|cfg| cfg.password.as_deref()),
                )? {
                    println!("{}", path.display());
                }
                return Ok(());
            }

            let parent = target.context("--target is required for installation")?;
            let target = parent.join(source_directory_name(&archive)?);

            let mut request = InstallRequest::new(archive, target);
            request.backend = backend.into();
            request.shallow = !deep_copy;
            request.selection = exe.map_or(SelectionMode::Ask, SelectionMode::Exact);

            if let Some(config) = &config {
                if let Some(settings) = &config.executable {
                    request.executable_pattern = settings.search_pattern.clone();
                }
                if let Some(settings) = &config.extract {
                    request.extract_recursive = settings.extract_recursive;
                    request.password = settings.password.clone();
                }
                if let Some(overrides) = &config.overrides {
                    request.engine_rules = Some(
                        overrides
                            .iter()
                            .map(|(name, rule)| {
                                (
                                    name.clone(),
                                    rustybottles::metadata::engine::EngineRule {
                                        search_files: rule.search_files.clone(),
                                        search_recursive: rule.search_recursive,
                                    },
                                )
                            })
                            .collect(),
                    );
                }
            }

            let result = install_game(&request, &mut TerminalSelector)?;
            println!("Installed to {}", result.root.display());
            if let Some(executable) = result.executable {
                println!("Executable: {}", executable.display());
            }
        }
    }

    Ok(())
}

fn load_config(explicit: Option<PathBuf>) -> Result<Option<rustybottles::config::Config>> {
    let path = explicit.or_else(|| {
        let current = std::env::current_dir().ok();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        current
            .into_iter()
            .chain(home)
            .flat_map(|dir| {
                ["rustybottles.toml", ".rustybottles.toml"].map(move |name| dir.join(name))
            })
            .find(|path| path.is_file())
    });

    let Some(path) = path else {
        return Ok(None);
    };
    let config = rustybottles::config::Config::load(&path)?;
    eprintln!(
        "Loaded config {}; legacy workdir, deletion, automatic selection, extraction branching, force, and Bottles settings are not applied",
        path.display()
    );
    Ok(Some(config))
}

fn source_directory_name(archive: &Path) -> Result<PathBuf> {
    let name = archive
        .file_name()
        .context("archive path has no filename")?;
    let path = Path::new(name);
    if archive.is_dir() {
        return Ok(path.to_path_buf());
    }

    let extension = path.extension();

    let stem = match extension.and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("gz") => {
            let stem = path.with_extension("");
            if stem
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("tar"))
            {
                stem.with_extension("")
            } else {
                stem
            }
        }
        Some(ext)
            if ["tgz", "zip", "rar", "7z", "tar", "exe"]
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known)) =>
        {
            path.with_extension("")
        }
        _ => path.to_path_buf(),
    };

    ensure!(
        !stem.as_os_str().is_empty(),
        "archive filename has no usable game name"
    );
    Ok(stem)
}

struct TerminalSelector;

impl ExecutableSelector for TerminalSelector {
    fn select(&mut self, candidates: &[PathBuf]) -> Result<usize> {
        ensure!(
            io::stdin().is_terminal(),
            "interactive selection requires a terminal; pass --exe"
        );
        let items: Vec<_> = candidates
            .iter()
            .map(|path| Path::new(path).display().to_string())
            .collect();

        Select::new()
            .with_prompt("Choose an executable")
            .items(&items)
            .default(0)
            .interact_opt()
            .context("could not display executable selection")?
            .context("selection cancelled")
    }
}
