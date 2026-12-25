use std::fs;
use std::path::PathBuf;
use std::process::Command;

use rustybottles::{
    ExecutableSelector, ExtractionBackend, InstallRequest, install_game, list_executables,
    source_parts,
};

struct Selector;
impl ExecutableSelector for Selector {
    fn select(&mut self, _: &[PathBuf]) -> anyhow::Result<Vec<usize>> {
        anyhow::bail!("unexpected selection")
    }
}

fn archive(source: &std::path::Path, archive: &std::path::Path) {
    let output = Command::new("7z")
        .arg("a")
        .arg("-tzip")
        .arg(archive)
        .arg(source)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn independent_parts_are_installed_together_and_cleaned_after_success() {
    if Command::new("7z").arg("-h").output().is_err() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let first = temp.path().join("Game.part01.zip");
    let second = temp.path().join("Game.part02.zip");
    let exe = temp.path().join("game.exe");
    let data = temp.path().join("data.txt");
    fs::write(&exe, "exe").unwrap();
    fs::write(&data, "data").unwrap();
    archive(&exe, &first);
    archive(&data, &second);
    assert_eq!(
        source_parts(&second).unwrap(),
        vec![first.clone(), second.clone()]
    );
    assert_eq!(
        list_executables(&second, ExtractionBackend::Command).unwrap(),
        vec![PathBuf::from("game.exe")]
    );

    let mut request = InstallRequest::new(second.clone(), temp.path().join("installed"));
    request.shallow = false;
    request.cleanup_source = true;
    let result = install_game(&request, &mut Selector).unwrap();
    assert_eq!(
        fs::read_to_string(result.installations[0].root.join("game.exe")).unwrap(),
        "exe"
    );
    assert_eq!(
        fs::read_to_string(result.installations[0].root.join("data.txt")).unwrap(),
        "data"
    );
    assert!(!first.exists() && !second.exists());
}

#[test]
fn missing_parts_fail_without_deleting_sources() {
    if Command::new("7z").arg("-h").output().is_err() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let exe = temp.path().join("game.exe");
    fs::write(&exe, "exe").unwrap();
    let first = temp.path().join("Game.part1.zip");
    let third = temp.path().join("Game.part3.zip");
    archive(&exe, &first);
    archive(&exe, &third);
    let mut request = InstallRequest::new(first.clone(), temp.path().join("installed"));
    request.cleanup_source = true;
    assert!(install_game(&request, &mut Selector).is_err());
    assert!(first.exists() && third.exists());
    assert!(!request.install_path.exists());
}

#[test]
fn cli_deduplicates_parts_and_uses_the_archive_basename() {
    if Command::new("7z").arg("-h").output().is_err() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let exe = temp.path().join("game.exe");
    let data = temp.path().join("data.txt");
    fs::write(&exe, "exe").unwrap();
    fs::write(&data, "data").unwrap();
    let first = temp.path().join("[Group] Game.part1.zip");
    let second = temp.path().join("[Group] Game.part2.zip");
    archive(&exe, &first);
    archive(&data, &second);
    let target = temp.path().join("installed");
    fs::create_dir(&target).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .current_dir(temp.path())
        .env("HOME", temp.path())
        .arg("install")
        .arg(&second)
        .arg(&first)
        .arg("--install-path")
        .arg(&target)
        .args(["--deep-copy", "--cleanup-source"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(target.join("[Group] Game/game.exe").is_file());
    assert!(target.join("[Group] Game/data.txt").is_file());
    assert!(!first.exists() && !second.exists());
}

#[test]
fn extraction_failure_keeps_every_part() {
    if Command::new("7z").arg("-h").output().is_err() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let exe = temp.path().join("game.exe");
    fs::write(&exe, "exe").unwrap();
    let first = temp.path().join("Game.part1.zip");
    let second = temp.path().join("Game.part2.zip");
    archive(&exe, &first);
    fs::write(&second, b"PK\x03\x04broken").unwrap();
    let mut request = InstallRequest::new(first.clone(), temp.path().join("installed"));
    request.shallow = false;
    request.cleanup_source = true;
    assert!(install_game(&request, &mut Selector).is_err());
    assert!(first.exists() && second.exists());
}

#[test]
fn nested_numbered_archives_are_extracted_as_one_group() {
    if Command::new("7z").arg("-h").output().is_err() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    fs::create_dir(&source).unwrap();
    let exe = temp.path().join("game.exe");
    let data = temp.path().join("data.txt");
    fs::write(&exe, "exe").unwrap();
    fs::write(&data, "data").unwrap();
    archive(&exe, &source.join("inner.part1.zip"));
    archive(&data, &source.join("inner.part2.zip"));
    let mut request = InstallRequest::new(source, temp.path().join("installed"));
    request.shallow = false;
    let result = install_game(&request, &mut Selector).unwrap();
    let nested = result.installations[0].root.join("inner");
    assert!(nested.join("game.exe").is_file());
    assert!(nested.join("data.txt").is_file());
}
