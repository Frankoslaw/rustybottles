use std::fs;
use std::path::{Component, Path};

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use super::{MetadataContext, MetadataValue};

/// Populate hashes for the selected executable and its containing folder.
pub fn run(context: &mut MetadataContext) -> Result<()> {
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
    let path = context.root().join(executable);
    let folder = path.parent().context("executable has no parent")?;
    let exe_hash = format!("{:x}", Sha256::digest(fs::read(&path)?));
    let folder_hash = hash_directory(folder)?;

    context
        .values
        .insert("exe_hash".into(), MetadataValue::Text(exe_hash));
    context
        .values
        .insert("folder_hash".into(), MetadataValue::Text(folder_hash));
    Ok(())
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
