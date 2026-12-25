use std::fs;
use std::path::PathBuf;
use std::process::Command;

use rustybottles::{
    ExecutableSelector, ExtractionBackend, InstallRequest, SelectionMode, install_game,
};

struct Selector;
impl ExecutableSelector for Selector {
    fn select(&mut self, _: &[PathBuf]) -> anyhow::Result<usize> {
        anyhow::bail!("selection cancelled")
    }
}

#[test]
fn cleanup_source_only_after_success_and_never_inside_source() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("game.exe"), "data").unwrap();

    let mut request = InstallRequest::new(source.clone(), dir.path().join("installed"));
    request.backend = ExtractionBackend::Command;
    request.cleanup_source = true;
    request.selection = SelectionMode::Exact("missing.exe".into());
    assert!(install_game(&request, &mut Selector).is_err());
    assert!(source.join("game.exe").is_file());

    request.install_path = source.join("installed");
    request.selection = SelectionMode::Ask;
    assert!(install_game(&request, &mut Selector).is_err());
    assert!(source.join("game.exe").is_file());

    request.install_path = dir.path().join("installed");
    let result = install_game(&request, &mut Selector).unwrap();
    assert!(result.root.join("game.exe").is_file());
    assert!(!source.exists());
}

#[test]
fn force_preserves_previous_install_on_failure() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("game.exe");
    let target = dir.path().join("installed");
    fs::write(&source, "new").unwrap();
    fs::create_dir(&target).unwrap();
    fs::write(target.join("old.txt"), "old").unwrap();

    let mut request = InstallRequest::new(source, target);
    request.backend = ExtractionBackend::Command;
    request.force = true;
    request.selection = SelectionMode::Exact("missing.exe".into());
    assert!(install_game(&request, &mut Selector).is_err());

    let backup = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".rustybottles-backup-")
        })
        .unwrap();
    assert_eq!(
        fs::read_to_string(backup.join("previous-install/old.txt")).unwrap(),
        "old"
    );
}

#[test]
fn termination_and_depth_keep_unvisited_nested_archives() {
    let dir = tempfile::tempdir().unwrap();
    let inner = dir.path().join("inner");
    let source = dir.path().join("source");
    fs::create_dir(&inner).unwrap();
    fs::create_dir(&source).unwrap();
    fs::write(inner.join("nested.exe"), "exe").unwrap();
    fs::write(source.join("outer.exe"), "exe").unwrap();
    let nested = source.join("nested.tar.gz");
    assert!(
        Command::new("tar")
            .args(["-czf"])
            .arg(&nested)
            .arg("-C")
            .arg(&inner)
            .arg(".")
            .status()
            .unwrap()
            .success()
    );

    let mut request = InstallRequest::new(source.clone(), dir.path().join("executable-stop"));
    request.backend = ExtractionBackend::Command;
    request.shallow = false;
    request.extraction.until = rustybottles::config::ExtractUntil::Executable;
    let result = install_game(&request, &mut Selector).unwrap();
    assert!(result.root.join("nested.tar.gz").is_file());

    request.install_path = dir.path().join("depth-stop");
    request.extraction.until = rustybottles::config::ExtractUntil::MaxDepth;
    request.extraction.max_depth = 0;
    let result = install_game(&request, &mut Selector).unwrap();
    assert!(result.root.join("nested.tar.gz").is_file());

    request.install_path = dir.path().join("unpacked");
    request.extraction.until = rustybottles::config::ExtractUntil::NoArchives;
    request.extraction.max_depth = 32;
    let result = install_game(&request, &mut Selector).unwrap();
    assert!(result.root.join("nested/nested.exe").is_file());
    assert!(!result.root.join("nested.tar.gz").exists());
}
