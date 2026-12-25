mod unpack;

#[cfg(feature = "builtin-unpacking")]
mod unpack_builtin;

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

#[derive(Debug, Default, Clone, Copy)]
pub enum ExtractionBackend {
    /// Invoke a local archive utility.
    #[cfg_attr(not(feature = "builtin-unpacking"), default)]
    Command,

    /// Unpack using the optional Rust dependencies.
    #[cfg(feature = "builtin-unpacking")]
    #[default]
    Builtin,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ArchiveFormat {
    TarGzip,
    Rar,
}

pub(crate) fn detect_format(source: &Path) -> Result<Option<ArchiveFormat>> {
    let mut file =
        File::open(source).with_context(|| format!("cannot open file {}", source.display()))?;
    let mut header = [0; 8];
    let mut read = 0;

    while read < header.len() {
        let count = file
            .read(&mut header[read..])
            .with_context(|| format!("cannot read header from {}", source.display()))?;
        if count == 0 {
            break;
        }
        read += count;
    }

    Ok(match &header[..read] {
        [0x1f, 0x8b, 0x08, ..] => Some(ArchiveFormat::TarGzip),
        bytes
            if bytes.starts_with(b"Rar!\x1a\x07\x00")
                || bytes.starts_with(b"Rar!\x1a\x07\x01\x00") =>
        {
            Some(ArchiveFormat::Rar)
        }
        _ => None,
    })
}

/// Extract nested archives into sibling directories and remove each archive after success.
pub(crate) fn extract_nested(
    root: &Path,
    backend: ExtractionBackend,
    password: Option<&str>,
) -> Result<()> {
    const MAX_ARCHIVE_DEPTH: usize = 32;
    let mut pending = vec![(PathBuf::from(root), 0)];

    while let Some((directory, depth)) = pending.pop() {
        let entries = fs::read_dir(&directory)
            .with_context(|| format!("cannot read {}", directory.display()))?;

        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;

            if kind.is_dir() {
                pending.push((path, depth));
            } else if kind.is_file() {
                let Some(format) = detect_format(&path)? else {
                    continue;
                };

                if depth >= MAX_ARCHIVE_DEPTH {
                    bail!(
                        "nested archive depth exceeds {MAX_ARCHIVE_DEPTH}: {}",
                        path.display()
                    );
                }

                let target = match format {
                    ArchiveFormat::Rar => {
                        directory.join(Path::new(&entry.file_name()).with_extension(""))
                    }
                    ArchiveFormat::TarGzip => {
                        let name = entry.file_name();
                        let path = Path::new(&name);
                        if path
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("gz"))
                        {
                            let stem = path.with_extension("");
                            if stem
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("tar"))
                            {
                                directory.join(stem.with_extension(""))
                            } else {
                                directory.join(stem)
                            }
                        } else {
                            directory.join(path.with_extension(""))
                        }
                    }
                };
                fs::create_dir(&target).with_context(|| {
                    format!("cannot create nested archive target {}", target.display())
                })?;

                extract(&path, &target, backend, format, password)
                    .with_context(|| format!("cannot extract nested archive {}", path.display()))?;
                fs::remove_file(&path).with_context(|| {
                    format!("cannot remove extracted archive {}", path.display())
                })?;

                pending.push((target, depth + 1));
            }
        }
    }

    Ok(())
}

pub(crate) fn extract(
    source: &Path,
    target: &Path,
    backend: ExtractionBackend,
    format: ArchiveFormat,
    password: Option<&str>,
) -> Result<()> {
    match backend {
        ExtractionBackend::Command => unpack::extract(source, target, format, password),
        #[cfg(feature = "builtin-unpacking")]
        ExtractionBackend::Builtin => unpack_builtin::extract(source, target, format, password),
    }
}
