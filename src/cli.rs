use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use dialoguer::Select;
use rustybottles::{
    ExecutableSelector, ExtractionBackend, InstallRequest, SelectionMode, install_game,
    list_executables,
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
        archive: PathBuf,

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
            deep_copy,
            exe,
            list_executables: list,
        } => {
            if list {
                for path in list_executables(&archive, backend.into())? {
                    println!("{}", path.display());
                }
                return Ok(());
            }

            let request = InstallRequest {
                archive,
                target: target.context("--target is required for installation")?,
                backend: backend.into(),
                shallow: !deep_copy,
                selection: exe.map_or(SelectionMode::Ask, SelectionMode::Exact),
            };

            let result = install_game(&request, &mut TerminalSelector)?;
            println!("Installed to {}", result.root.display());
            if let Some(executable) = result.executable {
                println!("Executable: {}", executable.display());
            }
        }
    }

    Ok(())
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
