use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use super::{ArchiveFormat, detect_format};

/// Resolve numbered sibling archives, starting at part 1.
pub fn source_parts(source: &Path) -> Result<Vec<PathBuf>> {
    if !source.is_file() || detect_format(source)?.is_none() {
        return Ok(vec![source.to_path_buf()]);
    }
    let Some((base, _, extension)) = source
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(part_name)
    else {
        return Ok(vec![source.to_path_buf()]);
    };
    let parent = source
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut parts = BTreeMap::new();
    for entry in
        fs::read_dir(parent).with_context(|| format!("cannot scan {}", parent.display()))?
    {
        let entry = entry?;
        let name = entry.file_name();
        let Some((other_base, number, other_extension)) = name.to_str().and_then(part_name) else {
            continue;
        };
        if other_base != base
            || !other_extension.eq_ignore_ascii_case(extension)
            || !entry.file_type()?.is_file()
        {
            continue;
        }
        ensure!(
            parts.insert(number, entry.path()).is_none(),
            "duplicate archive part {number} for {base}"
        );
    }
    ensure!(
        !parts.is_empty(),
        "no archive parts found for {}",
        source.display()
    );
    for (expected, number) in (1u64..).zip(parts.keys().copied()) {
        ensure!(
            number == expected,
            "missing archive part {expected} for {base}"
        );
    }
    let parts: Vec<_> = parts.into_values().collect();
    let format =
        detect_format(&parts[0])?.context("first archive part has an unsupported format")?;
    for part in &parts[1..] {
        ensure!(
            detect_format(part)? == Some(format),
            "archive part has an incompatible format: {}",
            part.display()
        );
    }
    Ok(parts)
}

/// Split an archive name into its base, numeric index and archive extension.
pub fn part_name(name: &str) -> Option<(&str, u64, &str)> {
    let dot = name.rfind('.')?;
    let extension = &name[dot..];
    if ![".rar", ".zip", ".7z"]
        .iter()
        .any(|e| extension.eq_ignore_ascii_case(e))
    {
        return None;
    }
    let (base, part) = name[..dot].rsplit_once('.')?;
    if !part
        .get(..4)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("part"))
    {
        return None;
    }
    let number = &part[4..];
    if base.is_empty() || number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number = number.parse().ok()?;
    if number == 0 {
        return None;
    }
    Some((base, number, extension))
}

/// RAR volumes must be handed to unrar once, beginning with the first volume.
pub(super) fn is_rar_volume(path: &Path, format: ArchiveFormat) -> Result<bool> {
    if !matches!(format, ArchiveFormat::Rar) {
        return Ok(false);
    }
    let mut header = [0u8; 1024];
    let n = File::open(path)?.read(&mut header)?;
    let bytes = &header[..n];
    if bytes.starts_with(b"Rar!\x1a\x07\x00") {
        ensure!(
            bytes.len() >= 12 && bytes[9] == 0x73,
            "invalid RAR4 main header"
        );
        return Ok(u16::from_le_bytes([bytes[10], bytes[11]]) & 1 != 0);
    }
    if bytes.starts_with(b"Rar!\x1a\x07\x01\x00") {
        let mut offset = 12;
        let _header_size = vint(bytes, &mut offset)?;
        let header_type = vint(bytes, &mut offset)?;
        ensure!(header_type == 1, "cannot inspect RAR5 main header");
        let flags = vint(bytes, &mut offset)?;
        if flags & 1 != 0 {
            let _extra_size = vint(bytes, &mut offset)?;
        }
        if flags & 2 != 0 {
            let _data_size = vint(bytes, &mut offset)?;
        }
        return Ok(vint(bytes, &mut offset)? & 1 != 0);
    }
    anyhow::bail!("invalid RAR header")
}

fn vint(bytes: &[u8], offset: &mut usize) -> Result<u64> {
    let mut value = 0u64;
    for shift in (0..70).step_by(7) {
        let byte = *bytes.get(*offset).context("truncated RAR header")?;
        *offset += 1;
        ensure!(
            shift < 64 && (shift != 63 || byte & 0x7e == 0),
            "invalid RAR header integer"
        );
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    anyhow::bail!("invalid RAR header integer")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_rar4_and_rar5_volume_headers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.rar");
        fs::write(&path, b"Rar!\x1a\x07\x00\0\0\x73\x01\x00").unwrap();
        assert!(is_rar_volume(&path, ArchiveFormat::Rar).unwrap());
        fs::write(&path, b"Rar!\x1a\x07\x00\0\0\x73\x00\x00").unwrap();
        assert!(!is_rar_volume(&path, ArchiveFormat::Rar).unwrap());
        fs::write(&path, b"Rar!\x1a\x07\x01\x00\0\0\0\0\x03\x01\x00\x01").unwrap();
        assert!(is_rar_volume(&path, ArchiveFormat::Rar).unwrap());
        fs::write(&path, b"Rar!\x1a\x07\x01\x00\0\0\0\0\x03\x01\x00\x00").unwrap();
        assert!(!is_rar_volume(&path, ArchiveFormat::Rar).unwrap());
        // A RAR5 main header with an extra area, as used by multi-volume archives.
        fs::write(&path, b"Rar!\x1a\x07\x01\x00\0\0\0\0\x19\x01\x05\x15\x19").unwrap();
        assert!(is_rar_volume(&path, ArchiveFormat::Rar).unwrap());
        assert_eq!(
            super::super::group_format(&[path.clone(), path.clone()], ArchiveFormat::Rar).unwrap(),
            ArchiveFormat::RarParts
        );
    }
}
