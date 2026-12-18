use std::{fs, process::Command};

#[test]
fn mixed_batch_preserves_failed_source_and_finishes_successful_input() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good.zip");
    let bad = dir.path().join("bad.zip");
    let file = fs::File::create(&good).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    zip.start_file("game.exe", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.finish().unwrap();
    fs::write(&bad, b"invalid archive").unwrap();
    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            r#"
[app]
workdir = {:?}
delete_original = true
source_strategy = "move"
parallel_installs = 2
[extract]
extract_recursive = false
"#,
            dir.path().join("work")
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .arg("--config")
        .arg(config)
        .arg(dir.path().join("*.zip"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(bad.exists());
    assert!(!good.exists());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("1 succeeded, 1 failed"), "{stderr}");
}

#[test]
fn rejects_zero_timeout() {
    let config: Result<rustybottles::config::Config, _> =
        toml::from_str("[app]\ninstall_timeout_secs = 0");
    assert!(config.is_err());
}

#[test]
fn parallel_installs_register_all_shortcuts_without_lost_updates() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("bottles");
    let bottle = root.join("games");
    fs::create_dir_all(&bottle).unwrap();
    fs::write(bottle.join("bottle.yml"), "External_Programs: {}\n").unwrap();
    for name in ["one", "two", "three"] {
        let file = fs::File::create(dir.path().join(format!("{name}.zip"))).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file("game.exe", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.finish().unwrap();
    }
    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            r#"
[app]
workdir = {:?}
delete_original = true
parallel_installs = 3
[extract]
extract_recursive = false
[executable]
[bottles]
root = {:?}
bottle = "games"
install_path = "drive_c/games"
"#,
            dir.path().join("work"),
            root
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .arg("--config")
        .arg(config)
        .arg(dir.path().join("*.zip"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let yaml: serde_yaml::Value =
        serde_yaml::from_str(&fs::read_to_string(bottle.join("bottle.yml")).unwrap()).unwrap();
    assert_eq!(yaml["External_Programs"].as_mapping().unwrap().len(), 3);
    for name in ["one", "two", "three"] {
        assert!(
            bottle
                .join(format!("drive_c/games/{name}/game.exe"))
                .is_file()
        );
        assert!(!dir.path().join(format!("{name}.zip")).exists());
    }
}

#[test]
fn concurrency_defaults_to_four_and_rejects_zero() {
    let config: rustybottles::config::Config = toml::from_str("[app]").unwrap();
    assert_eq!(config.app.parallel_installs.get(), 4);
    assert!(
        toml::from_str::<rustybottles::config::Config>("[app]\nparallel_installs = 0").is_err()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .args(["-j", "0", "game.zip"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn cli_overrides_config_and_workers_preserve_color_policy() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("game.zip");
    let file = fs::File::create(&source).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    zip.start_file("game.exe", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.finish().unwrap();
    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "[app]\nworkdir = {:?}\nparallel_installs = 3\n[extract]\nextract_recursive = false\n",
            dir.path().join("work")
        ),
    )
    .unwrap();
    for (flag, style, no_color, expected, limit) in [
        ("-j", "always", "", true, "1"),
        ("--parallel-installs", "never", "", false, "2"),
        ("--jobs", "auto", "", false, "1"),
        ("-j", "always", "1", false, "1"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
            .arg("--config")
            .arg(&config)
            .args([flag, limit])
            .arg(&source)
            .env("RUST_LOG_STYLE", style)
            .env("RUST_LOG", "info")
            .env("NO_COLOR", no_color)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{stderr}");
        assert!(
            stderr.contains(&format!("Concurrency: up to {limit} parallel installs")),
            "{stderr}"
        );
        let stage = stderr
            .lines()
            .find(|line| line.contains("[1/3] Copying source"))
            .unwrap();
        assert_eq!(
            stage.contains("\x1b["),
            expected,
            "style={style}, NO_COLOR={no_color}: {stderr}"
        );
        if !expected {
            assert!(!stderr.contains("\x1b["), "{stderr}");
        }
    }
}
