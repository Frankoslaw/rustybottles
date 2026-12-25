use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

use crate::{ExecutableSelector, SelectionMode};

pub fn find_executables(root: &Path) -> Result<Vec<PathBuf>> {
    find_matching_executables(root, "*.exe")
}

pub fn find_matching_executables(root: &Path, pattern: &str) -> Result<Vec<PathBuf>> {
    let pattern = glob::Pattern::new(pattern).context("invalid executable search pattern")?;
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
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        pattern.matches_with(
                            name,
                            glob::MatchOptions {
                                case_sensitive: false,
                                ..Default::default()
                            },
                        )
                    })
            {
                found.push(path);
            }
        }
    }

    found.sort();
    Ok(found)
}

pub fn select_executables(
    candidates: &[PathBuf],
    mode: &SelectionMode,
    selector: &mut dyn ExecutableSelector,
) -> Result<Vec<PathBuf>> {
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
            Ok(vec![path.clone()])
        }
        SelectionMode::ExactMultiple(paths) => {
            ensure!(!paths.is_empty(), "no executables selected");
            let mut selected = Vec::new();
            for path in paths {
                ensure!(
                    path.components().all(|c| matches!(c, Component::Normal(_))),
                    "executable must be a relative path within the archive"
                );
                ensure!(
                    candidates.contains(path),
                    "executable not found in archive: {}",
                    path.display()
                );
                ensure!(
                    !selected.contains(path),
                    "executable selected more than once: {}",
                    path.display()
                );
                selected.push(path.clone());
            }
            Ok(selected)
        }
        SelectionMode::Auto {
            prefer_longest,
            ignore_common,
        } => {
            let filtered: Vec<_> = candidates
                .iter()
                .filter(|path| {
                    let name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase();
                    !ignore_common
                        || !["notification", "crash", "error", "helper"]
                            .iter()
                            .any(|part| name.contains(part))
                })
                .collect();
            let options: Vec<_> = if filtered.is_empty() {
                candidates.iter().collect()
            } else {
                filtered
            };
            if options.is_empty() {
                bail!("no executables found in archive");
            }
            if options.len() == 1 {
                return Ok(vec![options[0].clone()]);
            }
            if *prefer_longest {
                let max = options
                    .iter()
                    .map(|path| path.file_name().map_or(0, |name| name.len()))
                    .max()
                    .unwrap_or(0);
                let longest: Vec<_> = options
                    .into_iter()
                    .filter(|path| path.file_name().map_or(0, |name| name.len()) == max)
                    .collect();
                if longest.len() == 1 {
                    return Ok(vec![longest[0].clone()]);
                }
            }
            bail!("automatic executable selection is ambiguous; use --exe")
        }
        SelectionMode::Ask if candidates.is_empty() => Ok(Vec::new()),
        SelectionMode::Ask if candidates.len() == 1 => Ok(vec![candidates[0].clone()]),
        SelectionMode::Ask => {
            let indexes = selector.select(candidates)?;
            ensure!(!indexes.is_empty(), "no executables selected");
            let mut selected = Vec::new();
            for index in indexes {
                let path = candidates
                    .get(index)
                    .context("selector returned an invalid index")?;
                ensure!(
                    !selected.contains(path),
                    "selector returned a duplicate executable"
                );
                selected.push(path.clone());
            }
            Ok(selected)
        }
    }
}

/// Find and select an executable, storing its path relative to the context root.
pub fn run(
    context: &mut super::MetadataContext,
    mode: &SelectionMode,
    selector: &mut dyn ExecutableSelector,
) -> Result<()> {
    let candidates = find_matching_executables(context.root(), &context.executable_pattern)?;
    if candidates.is_empty() && matches!(mode, SelectionMode::Ask) {
        return Ok(());
    }

    let selected = select_executables(&candidates, mode, selector)?;
    ensure!(
        selected.len() == 1,
        "metadata stage requires one executable"
    );
    let selected = selected.into_iter().next().unwrap();
    let exe_name = selected
        .file_stem()
        .and_then(|value| value.to_str())
        .context("executable name is not valid UTF-8")?
        .to_owned();
    let folder_name = selected
        .parent()
        .and_then(|parent| parent.file_name())
        .and_then(|value| value.to_str())
        .or_else(|| match context.values.get("game_folder_name") {
            Some(super::MetadataValue::Text(name)) => Some(name.as_str()),
            _ => context.root().file_name().and_then(|value| value.to_str()),
        })
        .context("game folder name is not valid UTF-8")?
        .to_owned();
    let game_name = if exe_name.to_lowercase().starts_with("game") {
        folder_name.clone()
    } else {
        exe_name.clone()
    };

    context
        .values
        .insert("exe_name".into(), super::MetadataValue::Text(exe_name));
    context.values.insert(
        "folder_name".into(),
        super::MetadataValue::Text(folder_name),
    );
    context
        .values
        .insert("game_name".into(), super::MetadataValue::Text(game_name));
    context
        .values
        .insert("executable".into(), super::MetadataValue::Path(selected));
    Ok(())
}
