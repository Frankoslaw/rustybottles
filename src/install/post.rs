use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use fs_extra::dir::{CopyOptions, copy};

use super::InstallError;
use crate::{ExecutableSelector, InstallRequest, bottles, metadata};

pub(super) fn post_install(
    metadata: &mut metadata::MetadataContext,
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<Option<PathBuf>, InstallError> {
    metadata::run(metadata, selector).map_err(InstallError::Selection)?;
    if let Some(force) = request.bottles_force
        && let Some(settings) = &mut metadata.bottles
    {
        settings.force = force;
    }

    let selected = match metadata.values.get("executable") {
        Some(metadata::MetadataValue::Path(path)) => Some(path.clone()),
        Some(_) => {
            return Err(InstallError::Selection(anyhow::anyhow!(
                "executable metadata must be a path"
            )));
        }
        None => None,
    };
    let preview_root = metadata.root().to_path_buf();
    let preview = selected
        .as_deref()
        .filter(|_| request.bottle_preview)
        .map(|path| (preview_root.as_path(), path));
    if let Some(settings) = &mut metadata.bottles {
        settings.bottle =
            crate::bottles::select_bottle(settings, &request.bottle_selection, selector, preview)
                .map_err(InstallError::Bottles)?;
    }

    if !request.shallow && metadata.bottles.is_none() {
        return Ok(None);
    }
    if metadata
        .bottles
        .as_ref()
        .is_some_and(|settings| settings.shortcut_entry || settings.library_entry)
        && selected.is_none()
    {
        return Err(InstallError::Bottles(anyhow::anyhow!(
            "Bottles registration requires an executable"
        )));
    }

    let source_dir = if request.shallow {
        match &selected {
            Some(path) => metadata
                .root()
                .join(path)
                .parent()
                .context("executable has no parent")
                .map_err(InstallError::Selection)?
                .to_path_buf(),
            None => metadata.root().to_path_buf(),
        }
    } else {
        metadata.root().to_path_buf()
    };

    let target = match &metadata.bottles {
        Some(settings) if !request.bottles_use_install_path => {
            let folder = request
                .install_path
                .file_name()
                .and_then(|value| value.to_str())
                .context("game folder name must be valid UTF-8")
                .map_err(InstallError::Bottles)?;
            bottles::destination(settings, folder).map_err(InstallError::Bottles)?
        }
        _ => request.install_path.clone(),
    };
    let source = fs::canonicalize(&request.archive)
        .context("cannot resolve source")
        .map_err(InstallError::Preparation)?;
    let parent = target
        .parent()
        .context("target has no parent")
        .map_err(InstallError::Preparation)?;
    let canonical_parent = fs::canonicalize(parent)
        .context("cannot resolve installation parent")
        .map_err(InstallError::Preparation)?;
    let target_name = target
        .file_name()
        .context("target has no filename")
        .map_err(InstallError::Preparation)?;
    if source.is_dir()
        && (canonical_parent.starts_with(&source) || canonical_parent.join(target_name) == source)
    {
        return Err(InstallError::Preparation(anyhow::anyhow!(
            "installation target cannot be inside the source directory"
        )));
    }

    let force = request.force
        || metadata
            .bottles
            .as_ref()
            .is_some_and(|settings| settings.force);
    let backup = if force && fs::symlink_metadata(&target).is_ok() {
        let parent = target
            .parent()
            .context("target has no parent")
            .map_err(InstallError::Preparation)?;
        let dir = tempfile::Builder::new()
            .prefix(".rustybottles-backup-")
            .tempdir_in(parent)
            .context("cannot create backup directory")
            .map_err(InstallError::Preparation)?;
        fs::rename(&target, dir.path().join("previous-install"))
            .context("cannot back up existing installation")
            .map_err(InstallError::Preparation)?;
        Some(dir)
    } else {
        None
    };

    let result = copy_and_register(
        metadata,
        &source_dir,
        &target,
        selected.as_deref(),
        request.shallow,
    );
    match (result, backup) {
        (Ok(executable), Some(backup)) => {
            backup
                .close()
                .with_context(|| {
                    format!(
                        "installation completed at {}, but backup cleanup failed",
                        target.display()
                    )
                })
                .map_err(InstallError::Cleanup)?;
            Ok(executable)
        }
        (Ok(executable), None) => Ok(executable),
        (Err(error), Some(backup)) => {
            let previous = backup.keep().join("previous-install");
            Err(InstallError::Bottles(anyhow::Error::new(error).context(
                format!("previous installation preserved at {}", previous.display()),
            )))
        }
        (Err(error), None) => Err(error),
    }
}

fn copy_and_register(
    metadata: &mut metadata::MetadataContext,
    source: &Path,
    target: &Path,
    selected: Option<&Path>,
    shallow: bool,
) -> Result<Option<PathBuf>, InstallError> {
    fs::create_dir(target)
        .with_context(|| {
            format!(
                "cannot create target {}; it must not exist and its parent must exist",
                target.display()
            )
        })
        .map_err(InstallError::Copy)?;
    copy(source, target, &CopyOptions::new().content_only(true))
        .with_context(|| {
            format!(
                "copy failed; partial installation may remain at {}",
                target.display()
            )
        })
        .map_err(InstallError::Copy)?;

    let root = fs::canonicalize(target)
        .context("cannot resolve installation target")
        .map_err(InstallError::Copy)?;
    let relative = selected.map(|path| {
        if shallow {
            PathBuf::from(path.file_name().unwrap_or_default())
        } else {
            path.to_path_buf()
        }
    });
    if let Some(path) = &relative {
        metadata.values.insert(
            "executable".into(),
            metadata::MetadataValue::Path(path.clone()),
        );
    }
    metadata.set_root(root.clone());
    let executable = relative.map(|path| root.join(path));

    if let Some(settings) = metadata.bottles.clone()
        && let Some(executable) = &executable
    {
        metadata::icon::run_with_quirks(metadata, settings.rpgmaker_quirks)
            .map_err(InstallError::Bottles)?;
        bottles::register(&settings, metadata, executable)
            .with_context(|| {
                format!(
                    "files installed at {}; Bottles registration failed",
                    root.display()
                )
            })
            .map_err(InstallError::Bottles)?;
    }
    Ok(executable)
}
