mod error;
mod extract;
mod post;
mod prepare;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

pub use error::InstallError;

use crate::{ExecutableSelector, InstallRequest, InstallResult, metadata};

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
    if let Some(name) = request.target.file_name().and_then(|value| value.to_str()) {
        context.values.insert(
            "game_folder_name".into(),
            metadata::MetadataValue::Text(name.to_owned()),
        );
    }

    context.executable_pattern = request.executable_pattern.clone();
    context.engine_rules = request.engine_rules.clone();
    context.stages.engine = context.engine_rules.is_some();

    if request.shallow {
        context.selection = Some(request.selection.clone());
    }

    let prepared = prepare::prepare(&mut context, &request.archive, &extraction_target)?;
    extract::extract(
        &mut context,
        prepared,
        request.backend,
        request.extract_recursive,
        request.password.as_deref(),
    )
    .with_context(|| {
        if staging.is_some() {
            "temporary extraction failed".to_owned()
        } else {
            format!(
                "partial installation preserved at {}",
                context.root().display()
            )
        }
    })
    .map_err(InstallError::Extraction)?;
    let executable = post::post_install(&mut context, request, selector)?;

    if let Some(staging) = staging {
        staging
            .close()
            .context("installation completed, but temporary staging cleanup failed")
            .map_err(InstallError::Cleanup)?;
    }

    Ok(InstallResult {
        root: context.root().to_path_buf(),
        executable,
        metadata: context,
    })
}

pub(super) fn list_executables(
    source: &Path,
    backend: crate::ExtractionBackend,
    recursive: bool,
    pattern: &str,
    password: Option<&str>,
) -> Result<Vec<PathBuf>, InstallError> {
    let staging = tempfile::tempdir()
        .context("cannot create temporary staging directory")
        .map_err(InstallError::Preparation)?;

    let target = staging.path().join("extracted");
    let mut context = metadata::MetadataContext::new(target.clone());
    let prepared = prepare::prepare(&mut context, source, &target)?;
    extract::extract(&mut context, prepared, backend, recursive, password)
        .context("temporary extraction failed")
        .map_err(InstallError::Extraction)?;
    let candidates = metadata::executable::find_matching_executables(context.root(), pattern)
        .map_err(InstallError::Selection)?;

    staging
        .close()
        .context("cannot clean temporary staging directory")
        .map_err(InstallError::Cleanup)?;

    Ok(candidates)
}
