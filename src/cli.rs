use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum, ValueHint};
use clap_complete::{Shell, generate};
use dialoguer::{
    MultiSelect, Select,
    console::{Key, Term},
};
use rustybottles::config::ExtractUntil;
use rustybottles::{
    BottleSelectionMode, ExecutableSelector, ExtractionBackend, InstallRequest, SelectionMode,
    install_game, list_executables_with_settings,
};

#[derive(Parser)]
#[command(
    version,
    about = "Extract applications into an installation directory",
    arg_required_else_help = true
)]
struct Cli {
    /// Generate shell completions and write them to stdout.
    #[arg(long, value_enum, value_name = "SHELL")]
    generate_completion: Option<Shell>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    Install {
        /// Archives, directories, files, or quoted glob patterns to install.
        #[arg(required = true, num_args = 1.., value_hint = ValueHint::AnyPath)]
        archives: Vec<PathBuf>,

        /// Configuration file (defaults to rustybottles.toml in the current directory or home).
        #[arg(short, long)]
        config: Option<PathBuf>,

        /// Existing parent directory in which the game folder will be created.
        #[arg(long)]
        install_path: Option<PathBuf>,

        /// Disable Bottles integration from configuration.
        #[arg(long, conflicts_with_all = ["bottle", "bottle_auto", "bottles_root", "bottles_install_path", "shortcut_entry", "no_shortcut_entry", "library_entry", "no_library_entry", "rpgmaker_quirks", "no_rpgmaker_quirks"])]
        no_bottles: bool,

        /// Select the bottle (takes precedence over metadata overrides).
        #[arg(long)]
        bottle: Option<String>,

        /// Automatically use the bottle resolved from configuration and overrides.
        #[arg(long, conflicts_with = "bottle")]
        bottle_auto: bool,

        /// Skip the file preview before interactive bottle selection.
        #[arg(long)]
        no_bottle_preview: bool,

        /// Directory containing the Bottles bottles.
        #[arg(long)]
        bottles_root: Option<PathBuf>,

        /// Game installation parent relative to the selected bottle.
        #[arg(long)]
        bottles_install_path: Option<PathBuf>,

        /// Enable or disable a Bottles shortcut entry.
        #[arg(long, conflicts_with = "no_shortcut_entry")]
        shortcut_entry: bool,
        /// Disable the Bottles shortcut entry.
        #[arg(long)]
        no_shortcut_entry: bool,

        /// Enable or disable a Bottles library entry.
        #[arg(long, conflicts_with = "no_library_entry")]
        library_entry: bool,
        /// Disable the Bottles library entry.
        #[arg(long)]
        no_library_entry: bool,

        /// Enable or disable RPG Maker compatibility handling.
        #[arg(long, conflicts_with = "no_rpgmaker_quirks")]
        rpgmaker_quirks: bool,
        /// Disable RPG Maker compatibility handling.
        #[arg(long)]
        no_rpgmaker_quirks: bool,

        /// Delete the original source after successful installation.
        #[arg(long)]
        cleanup_source: bool,

        /// Replace an existing installation, preserving it if the new install fails.
        #[arg(long)]
        force: bool,

        /// Keep the original source even when configuration enables cleanup.
        #[arg(long, conflicts_with = "cleanup_source")]
        keep_source: bool,

        /// Refuse to replace an existing installation even when configured to force.
        #[arg(long, conflicts_with = "force")]
        no_force: bool,

        /// Password for encrypted archives (may be visible to local processes).
        #[arg(long)]
        password: Option<String>,

        /// Disable extraction of nested archives.
        #[arg(long)]
        no_recursive: bool,

        /// Enable nested extraction even when disabled in configuration.
        #[arg(long, conflicts_with = "no_recursive")]
        recursive: bool,

        /// Stop extraction at executables, no archives, or the maximum depth.
        #[arg(long, value_enum)]
        extract_until: Option<ExtractUntil>,

        /// Maximum nested archive depth.
        #[arg(long)]
        max_depth: Option<usize>,

        /// Stop after the first completed branch.
        #[arg(long)]
        first_branch: bool,

        /// Process all branches even when configuration requests only the first.
        #[arg(long, conflicts_with = "first_branch")]
        all_branches: bool,

        /// Pattern for executable discovery.
        #[arg(long)]
        executable_pattern: Option<String>,

        /// Template used to derive the game name metadata.
        #[arg(long)]
        name_template: Option<String>,

        /// List executable paths without installing.
        #[arg(long, conflicts_with = "exe")]
        list_executables: bool,

        /// Install the entire extracted archive instead of the selected executable's folder.
        #[arg(long, conflicts_with = "exe")]
        deep_copy: bool,

        /// Automatically choose an executable using configured heuristics.
        #[arg(long, conflicts_with_all = ["exe", "deep_copy"])]
        auto: bool,

        /// Prefer the longest executable name in automatic mode.
        #[arg(long, requires = "auto")]
        prefer_longest: bool,

        /// Ignore common helper executables in automatic mode.
        #[arg(long, requires = "auto")]
        ignore_common: bool,

        /// Exact executable path relative to the extracted root; repeat to install several.
        #[arg(long, value_name = "PATH")]
        exe: Vec<PathBuf>,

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
    let cli = Cli::parse();
    if let Some(shell) = cli.generate_completion {
        ensure!(
            cli.command.is_none(),
            "--generate-completion cannot be used with a command"
        );
        generate(
            shell,
            &mut Cli::command(),
            "rustybottles",
            &mut io::stdout(),
        );
        return Ok(());
    }

    match cli.command.context("a command is required")? {
        Command::Install {
            archives,
            install_path,
            backend,
            config,
            no_bottles,
            bottle,
            bottle_auto,
            no_bottle_preview,
            bottles_root,
            bottles_install_path,
            shortcut_entry,
            no_shortcut_entry,
            library_entry,
            no_library_entry,
            rpgmaker_quirks,
            no_rpgmaker_quirks,
            cleanup_source,
            keep_source,
            force,
            no_force,
            password,
            no_recursive,
            recursive,
            extract_until,
            max_depth,
            first_branch,
            all_branches,
            executable_pattern,
            name_template,
            auto,
            prefer_longest,
            ignore_common,
            deep_copy,
            exe,
            list_executables: list,
        } => {
            let config = load_config(config)?;

            let mut extraction = rustybottles::ExtractionSettings::default();
            let mut pattern = "*.exe".to_owned();
            let mut template = "{game_name}".to_owned();
            let mut clean_source = cleanup_source;

            if let Some(config) = &config {
                extraction.recursive = config.extract.extract_recursive;
                extraction.until = config.extract.extract_until;
                extraction.max_depth = config.extract.max_depth;
                extraction.all_branches = config.extract.extract_all_branches;
                extraction.password = config.extract.password.clone();
                pattern.clone_from(&config.meta.executable_pattern);
                template.clone_from(&config.meta.name_template);
                clean_source |= config.app.cleanup_source;
            }
            if no_recursive {
                extraction.recursive = false;
            } else if recursive {
                extraction.recursive = true;
            }
            if let Some(until) = extract_until {
                extraction.until = until;
            }
            if let Some(depth) = max_depth {
                extraction.max_depth = depth;
            }
            if first_branch {
                extraction.all_branches = false;
            } else if all_branches {
                extraction.all_branches = true;
            }
            if keep_source {
                clean_source = false;
            }
            if let Some(password) = password {
                extraction.password = Some(password);
            }
            if let Some(value) = executable_pattern {
                pattern = value;
            }
            if let Some(value) = name_template {
                template = value;
            }

            let (sources, mut failures) = expand_sources(&archives)?;
            if list {
                let multiple = sources.len() > 1;
                for source in &sources {
                    if multiple {
                        println!("{}:", source.display());
                    }
                    match list_executables_with_settings(
                        source,
                        backend.into(),
                        &extraction,
                        &pattern,
                    ) {
                        Ok(paths) => {
                            for path in paths {
                                println!("{}", path.display());
                            }
                        }
                        Err(error) => {
                            eprintln!(
                                "Error listing {}: {:#}",
                                source.display(),
                                anyhow::Error::new(error)
                            );
                            failures += 1;
                        }
                    }
                }
                ensure!(failures == 0, "{failures} source(s) failed");
                return Ok(());
            }

            let configured_bottles = config.as_ref().and_then(|cfg| cfg.bottles.clone());
            let bottles_enabled = !no_bottles
                && (configured_bottles.is_some()
                    || bottle.is_some()
                    || bottle_auto
                    || bottles_root.is_some()
                    || bottles_install_path.is_some()
                    || shortcut_entry
                    || no_shortcut_entry
                    || library_entry
                    || no_library_entry
                    || rpgmaker_quirks
                    || no_rpgmaker_quirks);
            let bottles = if bottles_enabled {
                Some(match configured_bottles {
                    Some(settings) => settings,
                    None => rustybottles::config::BottlesSettings {
                        root: bottles_root.clone().context(
                            "--bottles-root is required without configured Bottles settings",
                        )?,
                        bottle: bottle.clone().unwrap_or_default(),
                        install_path: None,
                        shortcut_entry: true,
                        library_entry: false,
                        force: false,
                        rpgmaker_quirks: false,
                    },
                })
            } else {
                None
            };
            let bottles_cli = if bottles_enabled {
                Some(rustybottles::config::BottlesSettingsOverride {
                    root: bottles_root,
                    bottle: bottle.clone(),
                    install_path: bottles_install_path,
                    shortcut_entry: if shortcut_entry {
                        Some(true)
                    } else if no_shortcut_entry {
                        Some(false)
                    } else {
                        None
                    },
                    library_entry: if library_entry {
                        Some(true)
                    } else if no_library_entry {
                        Some(false)
                    } else {
                        None
                    },
                    rpgmaker_quirks: if rpgmaker_quirks {
                        Some(true)
                    } else if no_rpgmaker_quirks {
                        Some(false)
                    } else {
                        None
                    },
                    force: None,
                })
            } else {
                None
            };

            ensure!(
                install_path.is_some() || bottles.is_some(),
                "--install-path is required unless Bottles is configured"
            );
            for archive in sources {
                let folder_name = match source_directory_name(&archive) {
                    Ok(name) => name,
                    Err(error) => {
                        eprintln!("Error preparing {}: {error:#}", archive.display());
                        failures += 1;
                        continue;
                    }
                };
                let explicit_install_path = install_path.is_some();
                let destination = match &install_path {
                    Some(parent) => parent.join(&folder_name),
                    None => folder_name,
                };
                let mut request = InstallRequest::new(archive.clone(), destination);
                request.backend = backend.into();
                request.bottle_preview = !no_bottle_preview;
                request.shallow = !deep_copy;
                request.selection = if auto {
                    SelectionMode::Auto {
                        prefer_longest: prefer_longest
                            || config.as_ref().is_some_and(|cfg| cfg.meta.prefer_longest),
                        ignore_common: ignore_common
                            || config.as_ref().is_some_and(|cfg| cfg.meta.ignore_common),
                    }
                } else {
                    if exe.is_empty() {
                        SelectionMode::Ask
                    } else {
                        SelectionMode::ExactMultiple(exe.clone())
                    }
                };
                request.executable_pattern = pattern.clone();
                request.name_template = template.clone();
                request.extraction = extraction.clone();
                request.cleanup_source = clean_source;
                request.force =
                    !no_force && (force || config.as_ref().is_some_and(|cfg| cfg.extract.force));

                request.bottle_selection = if let Some(name) = &bottle {
                    BottleSelectionMode::Exact(name.clone())
                } else if bottle_auto {
                    BottleSelectionMode::Auto
                } else {
                    BottleSelectionMode::Ask
                };
                request.bottles = bottles.clone();
                request.bottles_cli = bottles_cli.clone();
                request.bottles_use_install_path = explicit_install_path;
                request.bottles_force = if force {
                    Some(true)
                } else if no_force {
                    Some(false)
                } else {
                    None
                };

                if let Some(config) = &config {
                    request.overrides = config.overrides.clone();
                    request.engine_rules = Some(
                        config
                            .overrides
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

                match install_game(&request, &mut TerminalSelector) {
                    Ok(result) => {
                        for installed in result.installations {
                            println!("Installed to {}", installed.root.display());
                            if let Some(executable) = installed.executable {
                                println!("Executable: {}", executable.display());
                            }
                        }
                    }
                    Err(error) => {
                        eprintln!(
                            "Error installing {}: {:#}",
                            archive.display(),
                            anyhow::Error::new(error)
                        );
                        failures += 1;
                    }
                }
            }
            ensure!(failures == 0, "{failures} source(s) failed");
        }
    }

    Ok(())
}

fn expand_sources(inputs: &[PathBuf]) -> Result<(Vec<PathBuf>, usize)> {
    let mut sources = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut failures = 0;

    for input in inputs {
        let matches = if input.exists() {
            vec![input.clone()]
        } else {
            let raw = input
                .to_str()
                .context("source pattern is not valid UTF-8")?;
            let expanded =
                shellexpand::full(raw).with_context(|| format!("cannot expand source {raw}"))?;
            let expanded_path = Path::new(expanded.as_ref());
            if expanded_path.exists() {
                vec![expanded_path.to_path_buf()]
            } else {
                let matches = glob::glob(&expanded)
                    .with_context(|| format!("invalid source pattern: {raw}"))?
                    .collect::<Result<Vec<_>, _>>()
                    .with_context(|| format!("cannot read matches for {raw}"))?;
                ensure!(!matches.is_empty(), "no sources match {raw}");
                matches
            }
        };

        for path in matches {
            let resolved = (|| -> Result<PathBuf> {
                let parts = rustybottles::source_parts(&path)?;
                parts
                    .into_iter()
                    .next()
                    .context("source has no archive parts")
            })();
            let first = match resolved {
                Ok(first) => first,
                Err(error) => {
                    eprintln!("Error preparing {}: {error:#}", path.display());
                    failures += 1;
                    continue;
                }
            };
            match std::fs::canonicalize(&first) {
                Ok(canonical) => {
                    if seen.insert(canonical) {
                        sources.push(first);
                    }
                }
                Err(error) => {
                    eprintln!("Error resolving {}: {error}", first.display());
                    failures += 1;
                }
            }
        }
    }
    Ok((sources, failures))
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
    Ok(Some(config))
}

fn source_directory_name(archive: &Path) -> Result<PathBuf> {
    let name = archive
        .file_name()
        .context("archive path has no filename")?;
    let path = Path::new(name);
    if archive.is_file()
        && let Some((base, _, _)) = name.to_str().and_then(rustybottles::archive_part_name)
    {
        return Ok(PathBuf::from(base));
    }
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
    fn select(&mut self, candidates: &[PathBuf]) -> Result<Vec<usize>> {
        ensure!(
            io::stdin().is_terminal(),
            "interactive selection requires a terminal; pass --exe"
        );
        let items: Vec<_> = candidates
            .iter()
            .map(|path| Path::new(path).display().to_string())
            .collect();

        let selected = MultiSelect::new()
            .with_prompt("Choose executables (space to select, enter to confirm)")
            .items(&items)
            .interact_opt()
            .context("could not display executable selection")?
            .context("selection cancelled")?;
        ensure!(!selected.is_empty(), "no executables selected");
        Ok(selected)
    }

    fn preview_executable(&mut self, root: &Path, executable: &Path) -> Result<()> {
        ensure!(
            io::stdin().is_terminal(),
            "interactive bottle selection requires a terminal; pass --bottle or --bottle-auto"
        );
        let parent = executable.parent().context("executable has no parent")?;
        let directory = root.join(parent);
        let mut entries = std::fs::read_dir(&directory)
            .with_context(|| format!("cannot read {}", directory.display()))?
            .collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|entry| entry.file_name());

        let term = Term::stderr();
        term.write_line(&format!("\nExecutable: {}", executable.display()))?;
        let folder = if parent.as_os_str().is_empty() {
            ".".to_owned()
        } else {
            parent.display().to_string()
        };
        term.write_line(&format!("{folder}/"))?;
        let count = entries.len();
        for (index, entry) in entries.into_iter().enumerate() {
            let branch = if index + 1 == count {
                "└──"
            } else {
                "├──"
            };
            let suffix = if entry.file_type()?.is_dir() { "/" } else { "" };
            term.write_line(&format!(
                "{branch} {}{suffix}",
                entry.file_name().to_string_lossy()
            ))?;
        }
        term.write_line("Press Space or Enter to choose a bottle (Esc to cancel).")?;
        loop {
            match term
                .read_key()
                .context("cannot read preview confirmation")?
            {
                Key::Enter | Key::Char(' ') => return Ok(()),
                Key::Escape | Key::CtrlC => anyhow::bail!("bottle selection cancelled"),
                _ => {}
            }
        }
    }

    fn select_bottle(&mut self, candidates: &[String]) -> Result<usize> {
        ensure!(
            io::stdin().is_terminal(),
            "interactive bottle selection requires a terminal; pass --bottle or --bottle-auto"
        );
        Select::new()
            .with_prompt("Choose a bottle")
            .items(candidates)
            .default(0)
            .interact_opt()
            .context("could not display bottle selection")?
            .context("selection cancelled")
    }
}
