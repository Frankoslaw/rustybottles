use anyhow::{Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn process(input: &Path, workspace: &Path) -> Result<PathBuf> {
    let dest = workspace.join(input.file_name().context("Input has no filename")?);
    fs::copy(input, &dest).with_context(|| format!("Failed to copy {}", input.display()))?;
    Ok(dest)
}
