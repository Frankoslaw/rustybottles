use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use fs_extra::dir::{CopyOptions, copy};

use super::prepare::Source;
use crate::{archive, metadata};

pub(super) fn extract(
    context: &mut metadata::MetadataContext,
    source: Source,
    backend: crate::ExtractionBackend,
    settings: &crate::ExtractionSettings,
    pattern: &str,
) -> Result<()> {
    let root = context.root();

    extract_source(&source, root, backend, settings.password.as_deref())?;
    if settings.recursive {
        archive::extract_nested(root, backend, settings, pattern)?;
    }

    Ok(())
}

fn extract_source(
    source: &Source,
    root: &Path,
    backend: crate::ExtractionBackend,
    password: Option<&str>,
) -> Result<()> {
    match source {
        Source::Directory(path) => {
            let options = CopyOptions::new().content_only(true);
            copy(path, root, &options)
                .with_context(|| format!("cannot copy directory {}", path.display()))?;
        }
        Source::Archive(parts, format) => {
            archive::extract_parts(parts, root, backend, *format, password)?
        }
        Source::File(path) => {
            let name = path.file_name().context("source has no filename")?;
            fs::copy(path, root.join(name))
                .with_context(|| format!("cannot copy file {}", path.display()))?;
        }
    }

    Ok(())
}
