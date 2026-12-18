use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub fn discover(patterns: &[String]) -> Result<Vec<PathBuf>> {
    let mut inputs = BTreeSet::new();
    for pattern in patterns {
        inputs.extend(expand(pattern)?);
    }
    Ok(inputs.into_iter().collect())
}

fn expand(pattern: &str) -> Result<Vec<PathBuf>> {
    let expanded = shellexpand::full(pattern)?;
    if Path::new(expanded.as_ref()).is_file() {
        return Ok(vec![fs::canonicalize(expanded.as_ref())?]);
    }
    let paths = glob::glob(&expanded)?
        .map(|entry| entry.context("Failed to read glob entry"))
        .collect::<Result<Vec<_>>>()?;
    let files = paths
        .into_iter()
        .filter(|path| path.is_file())
        .map(fs::canonicalize)
        .collect::<std::io::Result<Vec<_>>>()?;
    ensure!(!files.is_empty(), "No files match {pattern}");
    Ok(files)
}
