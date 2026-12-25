use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use glob::Pattern;
use walkdir::WalkDir;

use super::{MetadataContext, MetadataValue};

/// Marker rules use the same filename globs and recursive option as main's overrides.
#[derive(Debug, Clone)]
pub struct EngineRule {
    pub search_files: Vec<PathBuf>,
    pub search_recursive: bool,
}

pub fn default_rules() -> BTreeMap<String, EngineRule> {
    [
        (
            "rpgmaker",
            vec!["www", "Game.rgss3a", "package.json", "manifest.json"],
        ),
        (
            "unity",
            vec!["UnityPlayer*.*", "UnityCrashHandler*.*", "MonoBleedingEdge"],
        ),
    ]
    .into_iter()
    .map(|(name, markers)| {
        (
            name.to_owned(),
            EngineRule {
                search_files: markers.into_iter().map(PathBuf::from).collect(),
                search_recursive: false,
            },
        )
    })
    .collect()
}

/// Match every rule against the context root; multiple labels can apply.
pub fn run(context: &mut MetadataContext) -> Result<()> {
    run_with_rules(context, &default_rules())
}

pub fn run_with_rules(
    context: &mut MetadataContext,
    rules: &BTreeMap<String, EngineRule>,
) -> Result<()> {
    let mut labels = Vec::new();
    for (name, rule) in rules {
        for marker in &rule.search_files {
            if matches_marker(context.root(), marker, rule.search_recursive)? {
                labels.push(name.clone());
                break;
            }
        }
    }
    context
        .values
        .insert("engines".into(), MetadataValue::TextList(labels));
    Ok(())
}

fn matches_marker(root: &Path, marker: &Path, recursive: bool) -> Result<bool> {
    if root.join(marker).exists() {
        return Ok(true);
    }
    let pattern = Pattern::new(&marker.to_string_lossy())
        .with_context(|| format!("invalid marker pattern {}", marker.display()))?;
    let depth = if recursive { usize::MAX } else { 1 };
    for entry in WalkDir::new(root).min_depth(1).max_depth(depth) {
        let entry = entry?;
        if entry
            .file_name()
            .to_str()
            .is_some_and(|name| pattern.matches(name))
        {
            return Ok(true);
        }
    }
    Ok(false)
}
