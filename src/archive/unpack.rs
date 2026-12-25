use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, ensure};

use super::ArchiveFormat;

pub(super) fn extract(source: &Path, target: &Path, format: ArchiveFormat) -> Result<()> {
    match format {
        ArchiveFormat::TarGzip => extract_tar_gzip(source, target),
    }
}

fn extract_tar_gzip(source: &Path, target: &Path) -> Result<()> {
    let output = Command::new("tar")
        .arg("--extract")
        .arg("--gzip")
        .arg("--no-same-owner")
        .arg("--no-same-permissions")
        .arg("--file")
        .arg(source)
        .arg("--directory")
        .arg(target)
        .stdin(Stdio::null())
        .output()
        .context("could not start tar; ensure it is installed and available on PATH")?;

    ensure!(
        output.status.success(),
        "tar failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    );

    Ok(())
}
