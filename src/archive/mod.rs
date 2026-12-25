mod unpack;

#[cfg(feature = "builtin-unpacking")]
mod unpack_builtin;

use std::fs::File;
use std::io::Read;
use std::path::Path;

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
}

pub(crate) fn detect_format(source: &Path) -> Result<ArchiveFormat> {
    let mut file =
        File::open(source).with_context(|| format!("cannot open archive {}", source.display()))?;
    let mut header = [0; 3];

    file.read_exact(&mut header)
        .with_context(|| format!("cannot read compression header from {}", source.display()))?;

    match header {
        [0x1f, 0x8b, 0x08] => Ok(ArchiveFormat::TarGzip),
        _ => bail!("unsupported compression header in {}", source.display()),
    }
}

pub(crate) fn extract(
    source: &Path,
    target: &Path,
    backend: ExtractionBackend,
    format: ArchiveFormat,
) -> Result<()> {
    match backend {
        ExtractionBackend::Command => unpack::extract(source, target, format),
        #[cfg(feature = "builtin-unpacking")]
        ExtractionBackend::Builtin => unpack_builtin::extract(source, target, format),
    }
}
