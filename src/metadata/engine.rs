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
    let root = match context.values.get("executable") {
        Some(MetadataValue::Path(path)) => context
            .root()
            .join(path.parent().unwrap_or_else(|| Path::new(""))),
        _ => context.root().to_path_buf(),
    };
    let mut labels = Vec::new();
    for (name, rule) in rules {
        for marker in &rule.search_files {
            if matches_marker(&root, marker, rule.search_recursive)? {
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

/// Apply the optional RPG Maker package naming quirk after settings are resolved.
pub fn apply_rpgmaker_quirks(context: &mut MetadataContext) {
    if let Some(MetadataValue::Path(executable)) = context.values.get("executable")
        && executable
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        && let Some(folder) = context.root().join(executable).parent()
        && let Ok(data) = std::fs::read_to_string(folder.join("package.json"))
        && let Ok(package) = serde_json::from_str::<serde_json::Value>(&data)
        && package.get("main").and_then(|v| v.as_str()) == Some("www/index.html")
        && let Some(name) = package
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|name| !name.is_empty())
    {
        let game_name = if name.to_lowercase().starts_with("game") {
            match context.values.get("folder_name") {
                Some(MetadataValue::Text(folder)) => folder.clone(),
                _ => name.to_owned(),
            }
        } else {
            name.to_owned()
        };
        context
            .values
            .insert("game_name".into(), MetadataValue::Text(game_name));
    }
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
