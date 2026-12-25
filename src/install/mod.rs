mod error;
mod extract;
mod post;
mod prepare;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

pub use error::InstallError;

use crate::{ExecutableSelector, InstallRequest, InstallResult, metadata};

fn staging_directory(source: &Path) -> Result<tempfile::TempDir> {
    let temp_override = std::env::var_os("TMPDIR").filter(|value| !value.is_empty());
    if temp_override.is_none()
        && let Ok(source) = std::fs::canonicalize(source)
        && let Some(parent) = source.parent()
        && let Ok(staging) = tempfile::Builder::new()
            .prefix(".rustybottles-staging-")
            .tempdir_in(parent)
    {
        return Ok(staging);
    }

    tempfile::Builder::new()
        .prefix("rustybottles-staging-")
        .tempdir()
        .context("cannot create temporary staging directory")
}

pub(super) fn install_game(
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<InstallResult, InstallError> {
    let source = std::fs::canonicalize(&request.archive)
        .context("cannot resolve source")
        .map_err(InstallError::Preparation)?;
    if source.is_dir() && request.bottles.is_none() {
        let parent = request
            .install_path
            .parent()
            .unwrap_or_else(|| Path::new("."));
        let parent = std::fs::canonicalize(parent)
            .context("cannot resolve installation parent")
            .map_err(InstallError::Preparation)?;
        if parent.starts_with(&source) {
            return Err(InstallError::Preparation(anyhow::anyhow!(
                "installation target cannot be inside the source directory"
            )));
        }
    }

    if request.bottles.is_none()
        && !request.shallow
        && request.force
        && std::fs::symlink_metadata(&request.install_path).is_ok()
    {
        return replace_existing(request, selector);
    }

    run_install(request, selector)
}

fn replace_existing(
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<InstallResult, InstallError> {
    let parent = request
        .install_path
        .parent()
        .unwrap_or_else(|| Path::new("."));
    let backup = tempfile::Builder::new()
        .prefix(".rustybottles-backup-")
        .tempdir_in(parent)
        .context("cannot create backup directory")
        .map_err(InstallError::Preparation)?;
    let backup_path = backup.path().join("previous-install");
    std::fs::rename(&request.install_path, &backup_path)
        .context("cannot move existing installation into backup")
        .map_err(InstallError::Preparation)?;

    match run_install(request, selector) {
        Ok(result) => {
            backup
                .close()
                .with_context(|| {
                    format!(
                        "installation completed at {}, but backup cleanup failed",
                        result.installations[0].root.display()
                    )
                })
                .map_err(InstallError::Cleanup)?;
            Ok(result)
        }
        Err(error) => {
            let backup_dir = backup.keep();
            Err(InstallError::Preparation(
                anyhow::Error::new(error).context(format!(
                    "replacement failed; previous installation preserved at {}",
                    backup_dir.join("previous-install").display()
                )),
            ))
        }
    }
}

fn run_install(
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<InstallResult, InstallError> {
    let staging = if request.shallow || request.bottles.is_some() {
        Some(staging_directory(&request.archive).map_err(InstallError::Preparation)?)
    } else {
        None
    };

    let extraction_target = staging
        .as_ref()
        .map(|dir| dir.path().join("extracted"))
        .unwrap_or_else(|| request.install_path.clone());

    let mut context = metadata::MetadataContext::new(extraction_target.clone());
    if let Some(name) = request
        .install_path
        .file_name()
        .and_then(|value| value.to_str())
    {
        context.values.insert(
            "game_folder_name".into(),
            metadata::MetadataValue::Text(name.to_owned()),
        );
    }

    context.executable_pattern = request.executable_pattern.clone();
    context.engine_rules = request.engine_rules.clone();
    context.bottles = request.bottles.clone();
    context.bottles_cli = request.bottles_cli.clone();
    context.overrides = request.overrides.clone();
    context.stages.engine = context.engine_rules.is_some() || context.bottles.is_some();
    context.stages.hashes = context.bottles.is_some()
        && (request.name_template.contains("{exe_hash}")
            || request.name_template.contains("{folder_hash}"));
    if request.shallow || context.bottles.is_some() {
        context.stages.name_template = Some(request.name_template.clone());
    }

    if request.shallow || context.bottles.is_some() {
        context.selection = Some(request.selection.clone());
    }

    let prepared = prepare::prepare(&mut context, &request.archive, &extraction_target)?;
    let cleanup_sources = match &prepared {
        prepare::Source::Archive(parts, _) if parts.len() > 1 => parts.clone(),
        _ => vec![request.archive.clone()],
    };
    extract::extract(
        &mut context,
        prepared,
        request.backend,
        &request.extraction,
        &request.executable_pattern,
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
    let selections = if let Some(mode) = &context.selection {
        let candidates = metadata::executable::find_matching_executables(
            context.root(),
            &request.executable_pattern,
        )
        .map_err(InstallError::Selection)?;
        metadata::executable::select_executables(&candidates, mode, selector)
            .map_err(InstallError::Selection)?
    } else {
        Vec::new()
    };
    let multiple = selections.len() > 1;
    let mut game_requests = Vec::new();
    if selections.is_empty() {
        game_requests.push((request.clone(), None));
    } else {
        for selected in selections {
            let mut game_request = request.clone();
            if multiple {
                let name = selected
                    .file_stem()
                    .context("executable has no filename")
                    .map_err(InstallError::Selection)?;
                let mut folder = name.to_os_string();
                let mut suffix = 2;
                loop {
                    game_request.install_path = request.install_path.with_file_name(&folder);
                    if !game_requests.iter().any(
                        |(other, _): &(InstallRequest, Option<PathBuf>)| {
                            other.install_path == game_request.install_path
                        },
                    ) {
                        break;
                    }
                    folder = name.to_os_string();
                    folder.push(format!("-{suffix}"));
                    suffix += 1;
                }
            }
            game_requests.push((game_request, Some(selected)));
        }
    }

    let mut installations = Vec::new();
    for (game_request, selected) in game_requests {
        let mut game_context = context.clone();
        game_context.selection = selected.map(crate::SelectionMode::Exact);
        let executable = post::post_install(&mut game_context, &game_request, selector)?;
        installations.push(crate::InstalledGame {
            root: game_context.root().to_path_buf(),
            executable,
            metadata: game_context,
        });
    }
    let first = installations.first().expect("at least one installation");
    let root = first.root.clone();

    if let Some(staging) = staging {
        staging
            .close()
            .context("installation completed, but temporary staging cleanup failed")
            .map_err(InstallError::Cleanup)?;
    }

    if request.cleanup_source {
        for source in &cleanup_sources {
            let metadata = std::fs::symlink_metadata(source)
                .with_context(|| {
                    format!(
                        "installation completed at {}, but cannot inspect source {}",
                        root.display(),
                        source.display()
                    )
                })
                .map_err(InstallError::Cleanup)?;
            let cleanup = if metadata.is_dir() {
                std::fs::remove_dir_all(source)
            } else {
                std::fs::remove_file(source)
            };
            cleanup
                .with_context(|| {
                    format!(
                        "installation completed at {}, but cannot remove source {}",
                        root.display(),
                        source.display()
                    )
                })
                .map_err(InstallError::Cleanup)?;
        }
    }

    Ok(InstallResult { installations })
}

pub(super) fn list_executables(
    source: &Path,
    backend: crate::ExtractionBackend,
    settings: &crate::ExtractionSettings,
    pattern: &str,
) -> Result<Vec<PathBuf>, InstallError> {
    let staging = staging_directory(source).map_err(InstallError::Preparation)?;

    let target = staging.path().join("extracted");
    let mut context = metadata::MetadataContext::new(target.clone());
    let prepared = prepare::prepare(&mut context, source, &target)?;
    extract::extract(&mut context, prepared, backend, settings, pattern)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staging_uses_source_parent_or_explicit_tmpdir_and_cleans_up() {
        let fixture = tempfile::tempdir().unwrap();
        let source = fixture.path().join("game");
        std::fs::create_dir(&source).unwrap();
        let staging = staging_directory(&source).unwrap();
        let path = staging.path().to_path_buf();
        let expected = if std::env::var_os("TMPDIR").is_some_and(|value| !value.is_empty()) {
            std::env::temp_dir()
        } else {
            fixture.path().to_path_buf()
        };
        assert_eq!(
            path.parent().unwrap().canonicalize().unwrap(),
            expected.canonicalize().unwrap()
        );
        assert!(!path.starts_with(&source));
        drop(staging);
        assert!(!path.exists());
    }
}
