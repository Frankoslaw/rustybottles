use anyhow::{Context, Result, bail};
use clap::{CommandFactory, Parser, ValueHint};
use clap_complete::{Shell, generate};
use rustybottles::config::Config;
use rustybottles::{batch, logging};
use std::{env, num::NonZeroUsize, path::PathBuf};

#[derive(Parser, Debug)]
#[command(author, version)]
struct Args {
    #[arg(required_unless_present = "generate_completion", num_args = 1.., value_hint = ValueHint::AnyPath)]
    paths_or_globs: Vec<String>,
    #[arg(long, hide = true)]
    worker: Option<String>,
    #[arg(long, hide = true)]
    workspace: Option<PathBuf>,

    #[arg(short, long, value_name = "FILE", value_hint = ValueHint::FilePath)]
    config: Option<PathBuf>,

    /// Maximum concurrent file preparations (overrides app.parallel_installs; default: 4).
    #[arg(short = 'j', long, visible_alias = "jobs", value_name = "COUNT")]
    parallel_installs: Option<NonZeroUsize>,

    #[arg(long, value_enum, value_name = "SHELL")]
    generate_completion: Option<Shell>,
}

fn main() -> Result<()> {
    logging::init();

    let args = Args::parse();

    if let Some(shell) = args.generate_completion {
        generate(
            shell,
            &mut Args::command(),
            "rustybottles",
            &mut std::io::stdout(),
        );
        return Ok(());
    }

    let config_path = resolve_config_path(args.config)?;
    let mut config = Config::load(&config_path).context("Failed to load configuration file")?;
    if let Some(parallel_installs) = args.parallel_installs {
        config.app.parallel_installs = parallel_installs;
    }

    if let Some(mode) = args.worker {
        return batch::worker(
            &mode,
            &config,
            &PathBuf::from(&args.paths_or_globs[0]),
            &args.workspace.context("Worker workspace missing")?,
        );
    }
    let inputs = rustybottles::input::discover(&args.paths_or_globs)?;
    batch::run(inputs, &std::fs::canonicalize(config_path)?, &config)
}

fn resolve_config_path(explicit: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        return Ok(path);
    }

    let current_dir = env::current_dir().context("Failed to determine current directory")?;
    let home_dir = env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .context("HOME environment variable is not set")?;

    let candidate = [&current_dir, &home_dir]
        .into_iter()
        .flat_map(|directory| {
            ["rustybottles.toml", ".rustybottles.toml"].map(|name| directory.join(name))
        })
        .find(|path| path.is_file());
    if let Some(path) = candidate {
        return Ok(path);
    }

    bail!("No configuration file found")
}
