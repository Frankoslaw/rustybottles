use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

use crate::{ExecutableSelector, SelectionMode};

pub(super) fn find_executables(root: &Path) -> Result<Vec<PathBuf>> {
    let mut pending = vec![PathBuf::new()];
    let mut found = Vec::new();

    while let Some(relative) = pending.pop() {
        let directory = root.join(&relative);
        for entry in fs::read_dir(&directory)
            .with_context(|| format!("cannot read {}", directory.display()))?
        {
            let entry = entry?;
            let path = relative.join(entry.file_name());
            let kind = entry.file_type()?;

            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            {
                found.push(path);
            }
        }
    }

    found.sort();
    Ok(found)
}

pub(super) fn select_executable(
    candidates: &[PathBuf],
    mode: &SelectionMode,
    selector: &mut dyn ExecutableSelector,
) -> Result<PathBuf> {
    match mode {
        SelectionMode::Exact(path) => {
            ensure!(
                path.components().all(|c| matches!(c, Component::Normal(_))),
                "executable must be a relative path within the archive"
            );
            ensure!(
                candidates.contains(path),
                "executable not found in archive: {}",
                path.display()
            );
            Ok(path.clone())
        }
        SelectionMode::Ask => match candidates.len() {
            0 => bail!("no executables found in archive"),
            1 => Ok(candidates[0].clone()),
            _ => {
                let index = selector.select(candidates)?;
                candidates
                    .get(index)
                    .cloned()
                    .context("selector returned an invalid index")
            }
        },
    }
}
