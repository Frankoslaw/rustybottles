use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result};
use flate2::read::MultiGzDecoder;

use super::ArchiveFormat;

pub(super) fn extract(
    source: &Path,
    target: &Path,
    format: ArchiveFormat,
    password: Option<&str>,
) -> Result<()> {
    match format {
        ArchiveFormat::TarGzip => extract_tar_gzip(source, target),
        ArchiveFormat::Rar => extract_rar(source, target, password),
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

fn extract_rar(source: &Path, target: &Path, password: Option<&str>) -> Result<()> {
    use std::path::Component;
    let archive = match password {
        Some(password) => unrar::Archive::with_password(source, password),
        None => unrar::Archive::new(source),
    };
    let mut archive = archive
        .open_for_processing()
        .context("cannot open RAR archive")?;
    while let Some(header) = archive.read_header().context("cannot read RAR entry")? {
        anyhow::ensure!(
            header
                .entry()
                .filename
                .components()
                .all(|c| matches!(c, Component::Normal(_) | Component::CurDir)),
            "unsafe path in RAR archive"
        );
        archive = header
            .extract_with_base(target)
            .context("cannot extract RAR entry")?;
    }
    Ok(())
}
