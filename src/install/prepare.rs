use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context;

use super::InstallError;
use crate::{archive, metadata};

pub(super) enum Source {
    Directory(PathBuf),
    Archive(Vec<PathBuf>, archive::ArchiveFormat),
    File(PathBuf),
}

pub(super) fn prepare(
    context: &mut metadata::MetadataContext,
    source: &Path,
    target: &Path,
) -> Result<Source, InstallError> {
    let source = fs::canonicalize(source)
        .with_context(|| format!("cannot resolve source {}", source.display()))
        .map_err(InstallError::Preparation)?;

    if !source.is_file() && !source.is_dir() {
        return Err(InstallError::Preparation(anyhow::anyhow!(
            "source is not a regular file or directory: {}",
            source.display()
        )));
    }

    let format = if source.is_file() {
        archive::detect_format(&source).map_err(InstallError::Preparation)?
    } else {
        None
    };

    let prepared = match format {
        Some(format) => {
            let parts = archive::source_parts(&source).map_err(InstallError::Preparation)?;
            let format =
                archive::group_format(&parts, format).map_err(InstallError::Preparation)?;
            Source::Archive(parts, format)
        }
        None if source.is_dir() => Source::Directory(source.clone()),
        None => Source::File(source.clone()),
    };

    if source.is_dir() {
        let parent = target.parent().unwrap_or_else(|| Path::new("."));
        let parent = fs::canonicalize(parent)
            .with_context(|| format!("cannot resolve target parent {}", parent.display()))
            .map_err(InstallError::Preparation)?;
        if parent.starts_with(&source) {
            return Err(InstallError::Preparation(anyhow::anyhow!(
                "target cannot be inside the source directory: {}",
                target.display()
            )));
        }
    }

    fs::create_dir(target)
        .with_context(|| {
            format!(
                "cannot create target {}; it must not exist and its parent must exist",
                target.display()
            )
        })
        .map_err(InstallError::Preparation)?;

    let root = fs::canonicalize(target)
        .with_context(|| format!("cannot resolve target {}", target.display()))
        .map_err(InstallError::Preparation)?;

    context.set_root(root.clone());

    Ok(prepared)
}
