use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use rustybottles::{InstallRequest, SelectionPolicy, install};

#[derive(Debug, Parser)]
#[command(version, about)]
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
    },
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Install {
            archive,
            target,
        } => {
            println!("Installing: {:#?}", archive);

            let selection = SelectionPolicy::Ask;

            let request = InstallRequest {
                archive,
                target,
                selection,
            };

            let report = install(request)?;

            println!("Installed to {}", report.root.display());
            println!("Executable: {}", report.executable.display());

            for warning in report.warnings {
                eprintln!("Warning: {warning}");
            }
        }
    }

    Ok(())
}
