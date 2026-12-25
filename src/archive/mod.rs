mod parts;
mod unpack;

#[cfg(feature = "builtin-unpacking")]
mod unpack_builtin;

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use parts::is_rar_volume;
pub use parts::{part_name, source_parts};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArchiveFormat {
    TarGzip,
    Rar,
    RarParts,
    Zip,
    SevenZip,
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
        [0x50, 0x4b, 0x03, 0x04, ..]
        | [0x50, 0x4b, 0x05, 0x06, ..]
        | [0x50, 0x4b, 0x07, 0x08, ..] => Some(ArchiveFormat::Zip),
        [0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c, ..] => Some(ArchiveFormat::SevenZip),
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
    settings: &crate::ExtractionSettings,
    executable_pattern: &str,
) -> Result<()> {
    use crate::config::ExtractUntil;
    let pattern = glob::Pattern::new(executable_pattern).context("invalid executable pattern")?;
    enum Task {
        Directory(PathBuf, usize),
        Archive(PathBuf, ArchiveFormat, usize),
    }

    let mut pending = vec![Task::Directory(root.to_path_buf(), 0)];
    while let Some(task) = pending.pop() {
        let (directory, depth) = match task {
            Task::Directory(path, depth) => (path, depth),
            Task::Archive(path, format, depth) => {
                if !path.exists() {
                    continue;
                }
                let parts = source_parts(&path)?;
                let format = group_format(&parts, format)?;
                let directory = path.parent().context("nested archive has no parent")?;
                let target = match format {
                    ArchiveFormat::Rar
                    | ArchiveFormat::RarParts
                    | ArchiveFormat::Zip
                    | ArchiveFormat::SevenZip => {
                        let name = path.file_name().context("archive has no name")?;
                        if let Some((base, _, _)) = name.to_str().and_then(part_name) {
                            directory.join(base)
                        } else {
                            directory.join(name).with_extension("")
                        }
                    }
                    ArchiveFormat::TarGzip => {
                        let name = Path::new(path.file_name().context("archive has no name")?);
                        if name
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("gz"))
                        {
                            let stem = name.with_extension("");
                            if stem
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("tar"))
                            {
                                directory.join(stem.with_extension(""))
                            } else {
                                directory.join(stem)
                            }
                        } else {
                            directory.join(name.with_extension(""))
                        }
                    }
                };
                fs::create_dir(&target).with_context(|| {
                    format!("cannot create nested archive target {}", target.display())
                })?;
                extract_parts(
                    &parts,
                    &target,
                    backend,
                    format,
                    settings.password.as_deref(),
                )
                .with_context(|| format!("cannot extract nested archive {}", path.display()))?;
                for part in parts {
                    fs::remove_file(&part).with_context(|| {
                        format!("cannot remove extracted archive {}", part.display())
                    })?;
                }
                (target, depth + 1)
            }
        };

        let mut entries = fs::read_dir(&directory)
            .with_context(|| format!("cannot read {}", directory.display()))?
            .collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|entry| entry.file_name());

        let mut children = Vec::new();
        let mut has_executable = false;
        for entry in entries {
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                children.push(Task::Directory(path, depth));
            } else if kind.is_file() {
                if entry.file_name().to_str().is_some_and(|name| {
                    pattern.matches_with(
                        name,
                        glob::MatchOptions {
                            case_sensitive: false,
                            ..Default::default()
                        },
                    )
                }) {
                    has_executable = true;
                }
                if depth < settings.max_depth
                    && let Some(format) = detect_format(&path)?
                {
                    children.push(Task::Archive(path, format, depth));
                }
            }
        }

        if (settings.until == ExtractUntil::Executable && has_executable) || children.is_empty() {
            if !settings.all_branches {
                break;
            }
            continue;
        }

        children.reverse();
        pending.extend(children);
    }
    Ok(())
}

pub(crate) fn extract_parts(
    parts: &[PathBuf],
    target: &Path,
    backend: ExtractionBackend,
    format: ArchiveFormat,
    password: Option<&str>,
) -> Result<()> {
    let first = parts.first().context("archive has no parts")?;
    if matches!(format, ArchiveFormat::RarParts) {
        return extract(first, target, backend, format, password);
    }
    for part in parts {
        extract(part, target, backend, format, password)
            .with_context(|| format!("cannot extract archive part {}", part.display()))?;
    }
    Ok(())
}

pub(crate) fn group_format(parts: &[PathBuf], format: ArchiveFormat) -> Result<ArchiveFormat> {
    if parts.len() > 1 && is_rar_volume(&parts[0], format)? {
        Ok(ArchiveFormat::RarParts)
    } else {
        Ok(format)
    }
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
