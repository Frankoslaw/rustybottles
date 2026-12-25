mod error;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use fs_extra::dir::{CopyOptions, copy};

pub use error::InstallError;

use crate::{ExecutableSelector, InstallRequest, InstallResult, archive, metadata};

struct PreparedInstall {
    source: PathBuf,
    format: archive::ArchiveFormat,
    root: PathBuf,
}

pub(super) fn install_game(
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<InstallResult, InstallError> {
    let staging = if request.shallow {
        Some(
            tempfile::tempdir()
                .context("cannot create temporary staging directory")
                .map_err(InstallError::Preparation)?,
        )
    } else {
        None
    };

    let extraction_target = staging
        .as_ref()
        .map(|dir| dir.path().join("extracted"))
        .unwrap_or_else(|| request.target.clone());

    let mut context = metadata::MetadataContext::new(extraction_target.clone());

    let prepared = prepare(&mut context, &request.archive, &extraction_target)?;
    extract(&mut context, prepared, request.backend, staging.is_none())?;
    let result = post_install(&mut context, request, selector)?;

    if let Some(staging) = staging {
        staging
            .close()
            .context("installation completed, but temporary staging cleanup failed")
            .map_err(InstallError::Cleanup)?;
    }

    Ok(result)
}

fn prepare(
    context: &mut metadata::MetadataContext,
    source: &Path,
    target: &Path,
) -> Result<PreparedInstall, InstallError> {
    let source = fs::canonicalize(source)
        .with_context(|| format!("cannot resolve archive {}", source.display()))
        .map_err(InstallError::Preparation)?;

    if !source.is_file() {
        return Err(InstallError::Preparation(anyhow::anyhow!(
            "source is not a regular file: {}",
            source.display()
        )));
    }

    let format = archive::detect_format(&source)
        .and_then(|format| format.context("unsupported archive format"))
        .map_err(InstallError::Preparation)?;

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

    Ok(PreparedInstall {
        source,
        format,
        root,
    })
}

fn extract(
    context: &mut metadata::MetadataContext,
    prepared: PreparedInstall,
    backend: crate::ExtractionBackend,
    preserve_target: bool,
) -> Result<(), InstallError> {
    let result = archive::extract(&prepared.source, &prepared.root, backend, prepared.format)
        .and_then(|()| archive::extract_nested(&prepared.root, backend));

    result
        .with_context(|| {
            if preserve_target {
                format!(
                    "partial installation preserved at {}",
                    prepared.root.display()
                )
            } else {
                "temporary extraction failed".to_owned()
            }
        })
        .map_err(InstallError::Extraction)?;

    context.set_root(prepared.root);
    Ok(())
}

fn post_install(
    metadata: &mut metadata::MetadataContext,
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<InstallResult, InstallError> {
    if !request.shallow {
        return Ok(InstallResult {
            root: metadata.root().to_path_buf(),
            executable: None,
            metadata: metadata.clone(),
        });
    }

    metadata::executable::run(metadata, &request.selection, selector)
        .map_err(InstallError::Selection)?;
    let Some(metadata::MetadataValue::Path(executable)) = metadata.values.get("executable") else {
        return Err(InstallError::Selection(anyhow::anyhow!(
            "executable stage returned no path"
        )));
    };
    let source = metadata.root().join(executable);
    let source_dir = source.parent().expect("relative executable has a parent");
    let name = source
        .file_name()
        .expect("discovered executable has a name");

    fs::create_dir(&request.target)
        .with_context(|| {
            format!(
                "cannot create target {}; it must not exist and its parent must exist",
                request.target.display()
            )
        })
        .map_err(InstallError::Copy)?;

    let options = CopyOptions::new().content_only(true);
    copy(source_dir, &request.target, &options)
        .with_context(|| {
            format!(
                "copy failed; partial installation may remain at {}",
                request.target.display()
            )
        })
        .map_err(InstallError::Copy)?;

    let root = fs::canonicalize(&request.target)
        .with_context(|| {
            format!(
                "cannot resolve installation target {}",
                request.target.display()
            )
        })
        .map_err(InstallError::Copy)?;
    let executable = root.join(name);

    metadata.values.insert(
        "executable".into(),
        metadata::MetadataValue::Path(PathBuf::from(name)),
    );
    metadata.set_root(root.clone());

    Ok(InstallResult {
        root,
        executable: Some(executable),
        metadata: metadata.clone(),
    })
}

pub(super) fn list_executables(
    source: &Path,
    backend: crate::ExtractionBackend,
) -> Result<Vec<PathBuf>, InstallError> {
    let staging = tempfile::tempdir()
        .context("cannot create temporary staging directory")
        .map_err(InstallError::Preparation)?;

    let target = staging.path().join("extracted");
    let mut context = metadata::MetadataContext::new(target.clone());
    let prepared = prepare(&mut context, source, &target)?;
    extract(&mut context, prepared, backend, false)?;
    let candidates =
        metadata::executable::find_executables(context.root()).map_err(InstallError::Selection)?;

    staging
        .close()
        .context("cannot clean temporary staging directory")
        .map_err(InstallError::Cleanup)?;

    Ok(candidates)
}
