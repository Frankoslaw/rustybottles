use std::fs;
use std::path::{Component, Path};

use anyhow::{Context, Result, ensure};
use chrono::Local;
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use super::{MetadataContext, MetadataValue};

/// Render main's placeholders, retaining unknown or unavailable fields.
pub fn run(context: &mut MetadataContext, template: &str) -> Result<()> {
    let mut rendered = template.to_owned();
    for key in ["game_name", "exe_name", "folder_name"] {
        if let Some(MetadataValue::Text(value)) = context.values.get(key) {
            rendered = rendered.replace(&format!("{{{key}}}"), value);
        }
    }
    if template.contains("{date}") {
        rendered = rendered.replace("{date}", &Local::now().format("%d.%m.%Y").to_string());
    }
    for key in ["folder_hash", "exe_hash"] {
        if let Some(MetadataValue::Text(value)) = context.values.get(key) {
            rendered = rendered.replace(&format!("{{{key}}}"), value);
        }
    }
    context
        .values
        .insert("name".into(), MetadataValue::Text(rendered));
    Ok(())
}

/// Populate name-related fields for the selected executable using main's rules.
pub fn populate(
    context: &mut MetadataContext,
    rpgmaker_quirks: bool,
    template: &str,
) -> Result<()> {
    let executable = match context.values.get("executable") {
        Some(MetadataValue::Path(path)) => path,
        _ => anyhow::bail!("selected executable metadata is required"),
    };
    ensure!(
        executable
            .components()
            .all(|c| matches!(c, Component::Normal(_))),
        "invalid executable path"
    );
    let executable_path = context.root().join(executable);
    let folder = executable_path
        .parent()
        .context("executable has no parent")?;
    let folder_name = folder
        .file_name()
        .and_then(|v| v.to_str())
        .context("folder name is not valid UTF-8")?;
    let exe_name = executable_path
        .file_stem()
        .and_then(|v| v.to_str())
        .context("executable name is not valid UTF-8")?;
    let mut game_name = exe_name.to_owned();

    if rpgmaker_quirks
        && let Ok(data) = fs::read_to_string(folder.join("package.json"))
        && let Ok(package) = serde_json::from_str::<serde_json::Value>(&data)
        && package.get("main").and_then(|v| v.as_str()) == Some("www/index.html")
        && let Some(name) = package
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|v| !v.is_empty())
    {
        game_name = name.to_owned();
    }
    if game_name.to_lowercase().starts_with("game") {
        game_name = folder_name.to_owned();
    }

    let mut fields = vec![
        ("game_name", game_name),
        ("exe_name", exe_name.to_owned()),
        ("folder_name", folder_name.to_owned()),
    ];
    if template.contains("{folder_hash}") {
        fields.push(("folder_hash", hash_directory(folder)?));
    }
    if template.contains("{exe_hash}") {
        fields.push(("exe_hash", hash_file(&executable_path)?));
    }
    for (key, value) in fields {
        context
            .values
            .insert(key.into(), MetadataValue::Text(value));
    }
    run(context, template)
}

fn hash_file(path: &Path) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}

fn hash_directory(path: &Path) -> Result<String> {
    let mut files = Vec::new();
    for entry in WalkDir::new(path) {
        let entry = entry?;
        if entry.file_type().is_file() {
            files.push(entry.into_path());
        }
    }
    files.sort();
    let mut hash = Sha256::new();
    for file in files {
        hash.update(file.strip_prefix(path)?.to_string_lossy().as_bytes());
        hash.update(fs::read(file)?);
    }
    Ok(format!("{:x}", hash.finalize()))
}
