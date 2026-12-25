use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result};
use flate2::read::MultiGzDecoder;

use super::ArchiveFormat;

pub(super) fn extract(source: &Path, target: &Path, format: ArchiveFormat) -> Result<()> {
    match format {
        ArchiveFormat::TarGzip => extract_tar_gzip(source, target),
    }
}

fn extract_tar_gzip(source: &Path, target: &Path) -> Result<()> {
    let file = File::open(source).context("could not open archive")?;
    let decoder = MultiGzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);

    archive.set_preserve_permissions(false);
    archive.set_preserve_ownerships(false);

    archive.unpack(target).context("could not unpack archive")
}
