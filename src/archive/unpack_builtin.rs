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
        ArchiveFormat::Rar | ArchiveFormat::RarParts => extract_rar(source, target, password),
        ArchiveFormat::Zip => extract_zip(source, target, password),
        ArchiveFormat::SevenZip => extract_7z(source, target, password),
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

fn extract_zip(source: &Path, target: &Path, password: Option<&str>) -> Result<()> {
    let file = File::open(source).context("cannot open ZIP archive")?;
    let mut archive = zip::ZipArchive::new(file).context("cannot read ZIP archive")?;

    for index in 0..archive.len() {
        let mut entry = match password {
            Some(password) => archive.by_index_decrypt(index, password.as_bytes()),
            None => archive.by_index(index),
        }
        .context("cannot read ZIP entry")?;
        let path = entry
            .enclosed_name()
            .context("unsafe path in ZIP archive")?;
        anyhow::ensure!(
            !entry.is_symlink(),
            "symbolic links in ZIP archives are not supported"
        );
        let destination = target.join(path);

        if entry.is_dir() {
            std::fs::create_dir_all(&destination)?;
        } else {
            if let Some(parent) = destination.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut output = File::create(&destination)?;
            std::io::copy(&mut entry, &mut output)?;
        }
    }
    Ok(())
}

fn extract_7z(source: &Path, target: &Path, password: Option<&str>) -> Result<()> {
    use std::path::Component;
    let file = File::open(source).context("cannot open 7-Zip archive")?;
    let password = password.unwrap_or("").into();
    sevenz_rust2::decompress_with_extract_fn_and_password(
        file,
        target,
        password,
        |entry, reader, destination| {
            let safe = Path::new(entry.name())
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
            if !safe {
                return Err(sevenz_rust2::Error::Other(
                    "unsafe path in 7-Zip archive".into(),
                ));
            }
            sevenz_rust2::default_entry_extract_fn(entry, reader, destination)
        },
    )
    .context("cannot extract 7-Zip archive")
}
