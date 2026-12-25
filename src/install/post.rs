use std::fs;
use std::path::PathBuf;

use anyhow::Context;
use fs_extra::dir::{CopyOptions, copy};

use super::InstallError;
use crate::{ExecutableSelector, InstallRequest, metadata};

pub(super) fn post_install(
    metadata: &mut metadata::MetadataContext,
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<Option<PathBuf>, InstallError> {
    metadata::run(metadata, selector).map_err(InstallError::Selection)?;

    if !request.shallow {
        return Ok(None);
    }
    let source = match metadata.values.get("executable") {
        Some(metadata::MetadataValue::Path(path)) => Some(metadata.root().join(path)),
        Some(_) => {
            return Err(InstallError::Selection(anyhow::anyhow!(
                "executable metadata must be a path"
            )));
        }
        None => None,
    };
    let source_dir = match &source {
        Some(path) => path
            .parent()
            .context("executable has no parent")
            .map_err(InstallError::Selection)?,
        None => metadata.root(),
    };
    let name = source
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_os_string());

    fs::create_dir(&request.install_path)
        .with_context(|| {
            format!(
                "cannot create target {}; it must not exist and its parent must exist",
                request.install_path.display()
            )
        })
        .map_err(InstallError::Copy)?;

    let options = CopyOptions::new().content_only(true);
    copy(source_dir, &request.install_path, &options)
        .with_context(|| {
            format!(
                "copy failed; partial installation may remain at {}",
                request.install_path.display()
            )
        })
        .map_err(InstallError::Copy)?;

    let root = fs::canonicalize(&request.install_path)
        .with_context(|| {
            format!(
                "cannot resolve installation target {}",
                request.install_path.display()
            )
        })
        .map_err(InstallError::Copy)?;
    let executable = name.as_ref().map(|name| root.join(name));

    if let Some(name) = name {
        metadata.values.insert(
            "executable".into(),
            metadata::MetadataValue::Path(PathBuf::from(name)),
        );
    }
    metadata.set_root(root.clone());

    Ok(executable)
}
