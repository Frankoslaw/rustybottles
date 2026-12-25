use std::fs;
use std::process::Command;

#[test]
fn installs_literal_and_glob_sources_once_each() {
    let temp = tempfile::tempdir().unwrap();
    let sources = temp.path().join("sources");
    let target = temp.path().join("games");
    fs::create_dir_all(&sources).unwrap();
    fs::create_dir(&target).unwrap();
    fs::write(sources.join("[literal].exe"), "first").unwrap();
    fs::write(sources.join("second.exe"), "second").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .current_dir(temp.path())
        .env("HOME", temp.path())
        .arg("install")
        .arg(sources.join("[literal].exe"))
        .arg(sources.join("*.exe"))
        .arg("--install-path")
        .arg(&target)
        .arg("--deep-copy")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(target.join("[literal]/[literal].exe").is_file());
    assert!(target.join("second/second.exe").is_file());
}

#[test]
fn unmatched_patterns_fail_before_installing_any_source() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("first.exe");
    let target = temp.path().join("games");
    fs::write(&source, "first").unwrap();
    fs::create_dir(&target).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .current_dir(temp.path())
        .env("HOME", temp.path())
        .arg("install")
        .arg(source)
        .arg(temp.path().join("missing*.exe"))
        .arg("--install-path")
        .arg(&target)
        .arg("--deep-copy")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no sources match"));
    assert!(!target.join("first").exists());
}
