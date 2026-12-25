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

#[test]
fn failed_archive_does_not_stop_later_glob_matches() {
    if Command::new("7z").arg("-h").output().is_err() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let inputs = temp.path().join("inputs");
    let target = temp.path().join("games");
    fs::create_dir(&inputs).unwrap();
    fs::create_dir(&target).unwrap();
    fs::write(inputs.join("a-broken.zip"), b"PK\x03\x04bad").unwrap();
    let executable = temp.path().join("game.exe");
    fs::write(&executable, "game").unwrap();
    let good = inputs.join("b-good.zip");
    let output = Command::new("7z")
        .arg("a")
        .arg("-tzip")
        .arg(&good)
        .arg(&executable)
        .output()
        .unwrap();
    assert!(output.status.success());

    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .current_dir(temp.path())
        .env("HOME", temp.path())
        .arg("install")
        .arg(inputs.join("*.zip"))
        .arg("--install-path")
        .arg(&target)
        .args(["--deep-copy", "--backend", "command"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("a-broken.zip"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("7z failed"));
    assert!(target.join("b-good/game.exe").is_file());
}

#[test]
fn invalid_multipart_group_does_not_block_other_sources() {
    if Command::new("7z").arg("-h").output().is_err() {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let inputs = temp.path().join("inputs");
    let target = temp.path().join("games");
    fs::create_dir(&inputs).unwrap();
    fs::create_dir(&target).unwrap();
    let executable = temp.path().join("game.exe");
    fs::write(&executable, "game").unwrap();
    for name in ["a.part1.zip", "a.part3.zip", "b.zip"] {
        let output = Command::new("7z")
            .arg("a")
            .arg("-tzip")
            .arg(inputs.join(name))
            .arg(&executable)
            .output()
            .unwrap();
        assert!(output.status.success());
    }
    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .current_dir(temp.path())
        .env("HOME", temp.path())
        .arg("install")
        .arg(inputs.join("*.zip"))
        .arg("--install-path")
        .arg(&target)
        .args(["--deep-copy", "--backend", "command"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing archive part 2"));
    assert!(target.join("b/game.exe").is_file());
}
