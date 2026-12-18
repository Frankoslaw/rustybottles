use crate::{
    bottles::install::{self, PreparedInstall},
    config::Config,
};
use anyhow::{Context, Result, bail};
use std::path::Path;
mod executable;
mod extract;
pub mod labels;
mod source;

pub fn prepare(input: &Path, config: &Config, workspace: &Path) -> Result<Vec<PreparedInstall>> {
    log::info!("[1/3] Copying source");
    let staged = source::process(input, workspace).context("Source stage failed")?;
    log::info!("[2/3] Extracting and finding executables");
    let branches = if config.extract.is_some() {
        extract::process(&staged, config).context("Extraction stage failed")?
    } else {
        vec![staged]
    };
    let mut prepared = Vec::new();
    if let (Some(exe_cfg), Some(bottle_cfg)) = (&config.executable, &config.bottles) {
        for branch in branches {
            let mut labels = labels::Labels::default();
            if let Some(overrides) = &config.overrides {
                labels.apply_overrides(&branch, overrides);
            }
            for exe in executable::find_executables(&branch, exe_cfg)? {
                log::info!("[3/3] Installing files for {}", exe.display());
                prepared.push(
                    install::prepare(&exe, bottle_cfg, config.overrides.as_ref(), &labels)
                        .context("File installation stage failed")?,
                );
            }
        }
        if prepared.is_empty() {
            bail!("No executable found; source preserved");
        }
    }
    Ok(prepared)
}
