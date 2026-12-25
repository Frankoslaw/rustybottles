mod error;
mod executable;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use fs_extra::dir::{CopyOptions, copy};

pub use error::InstallError;

use crate::{ExecutableSelector, InstallRequest, InstallResult, archive};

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

    let prepared = prepare(&request.archive, &extraction_target)?;
    let root = extract(prepared, request.backend, staging.is_none())?;
    let result = post_install(&root, request, selector)?;

    if let Some(staging) = staging {
        staging
            .close()
            .context("installation completed, but temporary staging cleanup failed")
            .map_err(InstallError::Cleanup)?;
    }

    Ok(result)
}

fn prepare(source: &Path, target: &Path) -> Result<PreparedInstall, InstallError> {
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

    Ok(PreparedInstall {
        source,
        format,
        root,
    })
}

fn extract(
    prepared: PreparedInstall,
    backend: crate::ExtractionBackend,
    preserve_target: bool,
) -> Result<PathBuf, InstallError> {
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

    Ok(prepared.root)
}

fn post_install(
    extracted_root: &Path,
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<InstallResult, InstallError> {
    if !request.shallow {
        return Ok(InstallResult {
            root: extracted_root.to_path_buf(),
            executable: None,
        });
    }

    let candidates =
        executable::find_executables(extracted_root).map_err(InstallError::Selection)?;
    let executable = executable::select_executable(&candidates, &request.selection, selector)
        .map_err(InstallError::Selection)?;
    let source = extracted_root.join(&executable);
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

    Ok(InstallResult {
        root,
        executable: Some(executable),
    })
}

pub(super) fn list_executables(
    source: &Path,
    backend: crate::ExtractionBackend,
) -> Result<Vec<PathBuf>, InstallError> {
    let staging = tempfile::tempdir()
        .context("cannot create temporary staging directory")
        .map_err(InstallError::Preparation)?;

    let prepared = prepare(source, &staging.path().join("extracted"))?;
    let root = extract(prepared, backend, false)?;
    let candidates = executable::find_executables(&root).map_err(InstallError::Selection)?;

    staging
        .close()
        .context("cannot clean temporary staging directory")
        .map_err(InstallError::Cleanup)?;

    Ok(candidates)
}
