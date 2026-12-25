use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use rustybottles::{ExtractionBackend, InstallRequest, install_game};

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

        #[arg(long)]
        target: PathBuf,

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
        } => {
            let request = InstallRequest {
                archive,
                target,
                backend: backend.into(),
            };

            let result = install_game(&request)?;
            println!("Installed to {}", result.root.display());
        }
    }

    Ok(())
}
