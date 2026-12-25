use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, ensure};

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
        ArchiveFormat::Zip | ArchiveFormat::SevenZip => extract_with_7z(source, target, password),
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

fn extract_rar(source: &Path, target: &Path, password: Option<&str>) -> Result<()> {
    let mut password_arg = OsString::from("-p");
    password_arg.push(password.unwrap_or("-"));
    let output = Command::new("unrar")
        .args(["x", "-o-", "-idq", "-y"])
        .arg(password_arg)
        .arg("--")
        .arg(source)
        .arg(target.join(""))
        .stdin(Stdio::null())
        .output()
        .context("could not start unrar; ensure it is available on PATH")?;
    ensure!(
        output.status.success(),
        "unrar failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}

fn extract_with_7z(source: &Path, target: &Path, password: Option<&str>) -> Result<()> {
    let mut output_arg = OsString::from("-o");
    output_arg.push(target.as_os_str());
    let mut password_arg = OsString::from("-p");
    password_arg.push(password.unwrap_or("-"));

    let output = Command::new("7z")
        .args(["x", "-y", "-aos", "-bd"])
        .arg(output_arg)
        .arg(password_arg)
        .arg("--")
        .arg(source)
        .stdin(Stdio::null())
        .output()
        .context("could not start 7z; ensure it is available on PATH")?;

    ensure!(
        output.status.success(),
        "7z failed ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}
