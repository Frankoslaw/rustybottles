mod error;

use std::fs;

use anyhow::Context;

pub use error::InstallError;

use crate::{InstallRequest, InstallResult, archive};

pub(super) fn install_game(request: &InstallRequest) -> Result<InstallResult, InstallError> {
    let source = fs::canonicalize(&request.archive)
        .with_context(|| format!("cannot resolve archive {}", request.archive.display()))
        .map_err(InstallError::Preparation)?;

    if !source.is_file() {
        return Err(InstallError::Preparation(anyhow::anyhow!(
            "source is not a regular file: {}",
            source.display()
        )));
    }

    let format = archive::detect_format(&source).map_err(InstallError::Preparation)?;

    fs::create_dir(&request.target)
        .with_context(|| {
            format!(
                "cannot create target {}; it must not exist and its parent must exist",
                request.target.display()
            )
        })
        .map_err(InstallError::Preparation)?;

    let root = fs::canonicalize(&request.target)
        .with_context(|| format!("cannot resolve target {}", request.target.display()))
        .map_err(InstallError::Preparation)?;

    archive::extract(&source, &root, request.backend, format)
        .with_context(|| {
            format!(
                "extraction failed; partial installation preserved at {}",
                root.display()
            )
        })
        .map_err(InstallError::Extraction)?;

    Ok(InstallResult { root })
}
