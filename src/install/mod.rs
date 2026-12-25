mod error;

use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

pub use error::InstallError;

use crate::{ExecutableSelector, InstallRequest, InstallResult, SelectionMode, archive};

pub(super) fn install_game(
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<InstallResult, InstallError> {
    if request.shallow {
        install_shallow(request, selector)
    } else {
        install_full(request)
    }
}

fn install_full(request: &InstallRequest) -> Result<InstallResult, InstallError> {
    let source = fs::canonicalize(&request.archive)
        .with_context(|| format!("cannot resolve archive {}", request.archive.display()))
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

    archive::extract_nested(&root, request.backend)
        .with_context(|| {
            format!(
                "nested extraction failed; partial installation preserved at {}",
                root.display()
            )
        })
        .map_err(InstallError::Extraction)?;

    Ok(InstallResult {
        root,
        executable: None,
    })
}

pub(super) fn list_executables(
    archive: &Path,
    backend: crate::ExtractionBackend,
) -> Result<Vec<PathBuf>, InstallError> {
    let staging = tempfile::tempdir()
        .context("cannot create temporary staging directory")
        .map_err(InstallError::Preparation)?;

    let request = InstallRequest {
        archive: archive.to_path_buf(),
        target: staging.path().join("extracted"),
        backend,
        shallow: false,
        selection: SelectionMode::Ask,
    };

    let staged = install_full(&request)?;
    let candidates = find_executables(&staged.root).map_err(InstallError::Selection)?;

    staging
        .close()
        .context("cannot clean temporary staging directory")
        .map_err(InstallError::Preparation)?;

    Ok(candidates)
}

fn install_shallow(
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<InstallResult, InstallError> {
    let staging = tempfile::tempdir()
        .context("cannot create temporary staging directory")
        .map_err(InstallError::Preparation)?;

    let staged_request = InstallRequest {
        archive: request.archive.clone(),
        target: staging.path().join("extracted"),
        backend: request.backend,
        shallow: false,
        selection: SelectionMode::Ask,
    };

    let staged = install_full(&staged_request)?;
    let candidates = find_executables(&staged.root).map_err(InstallError::Selection)?;
    let executable = select_executable(&candidates, &request.selection, selector)
        .map_err(InstallError::Selection)?;

    let source = staged.root.join(&executable);
    let source_dir = source.parent().expect("relative executable has a parent");
    let name = source
        .file_name()
        .expect("discovered executable has a name");

    copy_to_destination(source_dir, &request.target).map_err(InstallError::Copy)?;

    let root = fs::canonicalize(&request.target)
        .context("cannot resolve installation target")
        .map_err(InstallError::Copy)?;
    let executable = root.join(name);

    staging
        .close()
        .context("cannot clean temporary staging directory")
        .map_err(InstallError::Copy)?;

    Ok(InstallResult {
        root,
        executable: Some(executable),
    })
}

fn find_executables(root: &Path) -> Result<Vec<PathBuf>> {
    let mut pending = vec![PathBuf::new()];
    let mut found = Vec::new();

    while let Some(relative) = pending.pop() {
        let directory = root.join(&relative);
        for entry in fs::read_dir(&directory)
            .with_context(|| format!("cannot read {}", directory.display()))?
        {
            let entry = entry?;
            let path = relative.join(entry.file_name());
            let kind = entry.file_type()?;

            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            {
                found.push(path);
            }
        }
    }

    found.sort();
    Ok(found)
}

fn select_executable(
    candidates: &[PathBuf],
    mode: &SelectionMode,
    selector: &mut dyn ExecutableSelector,
) -> Result<PathBuf> {
    match mode {
        SelectionMode::Exact(path) => {
            ensure!(
                path.components().all(|c| matches!(c, Component::Normal(_))),
                "executable must be a relative path within the archive"
            );
            ensure!(
                candidates.contains(path),
                "executable not found in archive: {}",
                path.display()
            );
            Ok(path.clone())
        }
        SelectionMode::Ask => match candidates.len() {
            0 => bail!("no executables found in archive"),
            1 => Ok(candidates[0].clone()),
            _ => {
                let index = selector.select(candidates)?;
                candidates
                    .get(index)
                    .cloned()
                    .context("selector returned an invalid index")
            }
        },
    }
}

fn copy_to_destination(source: &Path, target: &Path) -> Result<()> {
    fs::create_dir(target).with_context(|| {
        format!(
            "cannot create target {}; it must not exist and its parent must exist",
            target.display()
        )
    })?;

    let mut pending = vec![(source.to_path_buf(), target.to_path_buf())];
    while let Some((from, to)) = pending.pop() {
        for entry in
            fs::read_dir(&from).with_context(|| format!("cannot read {}", from.display()))?
        {
            let entry = entry?;
            let source = entry.path();
            let destination = to.join(entry.file_name());
            let kind = entry.file_type()?;

            if kind.is_dir() {
                fs::create_dir(&destination)?;
                pending.push((source, destination));
            } else if kind.is_file() {
                fs::copy(&source, &destination).with_context(|| {
                    format!(
                        "cannot copy {} to {}",
                        source.display(),
                        destination.display()
                    )
                })?;
            } else {
                bail!("unsupported entry in installation: {}", source.display());
            }
        }
    }

    Ok(())
}
