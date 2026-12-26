use std::fs;
use std::path::Path;
use std::process::Command;

fn fixture(root: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let source = root.join("game");
    let bottles = root.join("bottles");
    fs::create_dir_all(source.join("www")).unwrap();
    fs::write(source.join("Game.exe"), "game").unwrap();
    fs::write(source.join("UnityPlayer.dll"), "marker").unwrap();
    fs::write(source.join("www/icon.png"), "icon").unwrap();
    fs::write(
        source.join("package.json"),
        r#"{"main":"www/index.html","name":"Game","window":{"icon":"www/icon.png"}}"#,
    )
    .unwrap();
    for name in ["default", "unity"] {
        let bottle = bottles.join(name);
        fs::create_dir_all(&bottle).unwrap();
        fs::write(
            bottle.join("bottle.yml"),
            "Name: keep\nExternal_Programs: {}\nCustom_Field: preserved\n",
        )
        .unwrap();
    }
    fs::write(
        root.join("library.yml"),
        "foreign-entry:\n  custom: preserved\n",
    )
    .unwrap();
    let config = root.join("config.toml");
    fs::write(
        &config,
        format!(
            r#"
[meta]
name_template = "{{game_name}}"
[bottles]
root = {:?}
bottle = "default"
install_path = "drive_c/games"
shortcut_entry = true
library_entry = true
rpgmaker_quirks = true
[overrides.unity]
search_files = ["UnityPlayer*.*"]
search_recursive = true
[overrides.unity.bottles]
bottle = "unity"
"#,
            bottles.to_str().unwrap()
        ),
    )
    .unwrap();
    (source, config)
}

#[test]
fn resolves_override_and_registers_bottles_entries() {
    let temp = tempfile::tempdir().unwrap();
    let (source, config) = fixture(temp.path());
    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .args(["install", "--bottle-auto"])
        .arg(&source)
        .arg("--config")
        .arg(&config)
        .arg("--deep-copy")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let installed = temp.path().join("bottles/unity/drive_c/games/game");
    assert!(installed.join("Game.exe").is_file());
    assert!(source.join("Game.exe").is_file());
    let bottle: serde_yaml::Value = serde_yaml::from_str(
        &fs::read_to_string(temp.path().join("bottles/unity/bottle.yml")).unwrap(),
    )
    .unwrap();
    assert_eq!(bottle["Custom_Field"].as_str(), Some("preserved"));
    assert_eq!(bottle["External_Programs"].as_mapping().unwrap().len(), 1);
    let library: serde_yaml::Value =
        serde_yaml::from_str(&fs::read_to_string(temp.path().join("library.yml")).unwrap())
            .unwrap();
    assert_eq!(
        library["foreign-entry"]["custom"].as_str(),
        Some("preserved")
    );
    assert_eq!(library.as_mapping().unwrap().len(), 2);
    assert!(temp.path().join("bottles/unity/icons/game.png").is_file());
}

#[test]
fn registration_failure_preserves_source() {
    let temp = tempfile::tempdir().unwrap();
    let (source, config) = fixture(temp.path());
    fs::write(temp.path().join("bottles/unity/bottle.yml"), "invalid: [").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .args(["install", "--bottle-auto"])
        .arg(&source)
        .arg("--config")
        .arg(&config)
        .args(["--deep-copy", "--cleanup-source"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(source.join("Game.exe").is_file());
    assert!(
        temp.path()
            .join("bottles/unity/drive_c/games/game/Game.exe")
            .is_file()
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("Bottles registration failed"));
}

#[test]
fn explicit_install_path_takes_precedence_over_bottle_default() {
    let temp = tempfile::tempdir().unwrap();
    let (source, config) = fixture(temp.path());
    let custom = temp.path().join("custom");
    fs::create_dir(&custom).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .arg("install")
        .arg("--bottle-auto")
        .arg(&source)
        .arg("--config")
        .arg(&config)
        .arg("--install-path")
        .arg(&custom)
        .arg("--deep-copy")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(custom.join("game/Game.exe").is_file());
    assert!(
        !temp
            .path()
            .join("bottles/unity/drive_c/games/game")
            .exists()
    );
}

#[test]
fn no_force_overrides_bottle_force_and_preserves_existing_files() {
    let temp = tempfile::tempdir().unwrap();
    let (source, config) = fixture(temp.path());
    let contents = fs::read_to_string(&config).unwrap().replace(
        "shortcut_entry = true",
        "shortcut_entry = true\nforce = true",
    );
    fs::write(&config, contents).unwrap();
    let target = temp.path().join("bottles/unity/drive_c/games/game");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("keep.txt"), "preserve").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .arg("install")
        .arg("--bottle-auto")
        .arg(&source)
        .arg("--config")
        .arg(&config)
        .args(["--deep-copy", "--no-force"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(
        fs::read_to_string(target.join("keep.txt")).unwrap(),
        "preserve"
    );
}

#[test]
fn cli_bottle_and_entry_flags_override_matched_config() {
    let temp = tempfile::tempdir().unwrap();
    let (source, config) = fixture(temp.path());

    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .arg("install")
        .arg(&source)
        .arg("--config")
        .arg(&config)
        .args(["--deep-copy", "--bottle", "default", "--no-library-entry"])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        temp.path()
            .join("bottles/default/drive_c/games/game/Game.exe")
            .is_file()
    );
    assert!(
        !temp
            .path()
            .join("bottles/unity/drive_c/games/game")
            .exists()
    );
    let library: serde_yaml::Value =
        serde_yaml::from_str(&fs::read_to_string(temp.path().join("library.yml")).unwrap())
            .unwrap();
    assert_eq!(library.as_mapping().unwrap().len(), 1);
}

#[test]
fn no_bottles_skips_configured_integration() {
    let temp = tempfile::tempdir().unwrap();
    let (source, config) = fixture(temp.path());
    let target = temp.path().join("custom");
    fs::create_dir(&target).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .arg("install")
        .arg(&source)
        .arg("--config")
        .arg(&config)
        .arg("--install-path")
        .arg(&target)
        .args(["--deep-copy", "--no-bottles"])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(target.join("game/Game.exe").is_file());
    let bottle: serde_yaml::Value = serde_yaml::from_str(
        &fs::read_to_string(temp.path().join("bottles/unity/bottle.yml")).unwrap(),
    )
    .unwrap();
    assert!(bottle["External_Programs"].as_mapping().unwrap().is_empty());
}

#[test]
fn missing_wrestool_warns_only_when_executable_icon_is_needed() {
    let temp = tempfile::tempdir().unwrap();
    let (source, config) = fixture(temp.path());
    let contents = fs::read_to_string(&config)
        .unwrap()
        .replace("rpgmaker_quirks = true", "rpgmaker_quirks = false");
    fs::write(&config, contents).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .arg("install")
        .arg("--bottle-auto")
        .arg(&source)
        .arg("--config")
        .arg(&config)
        .arg("--deep-copy")
        .env("PATH", "")
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Warning:"));
    assert!(stderr.contains("wrestool is not installed or not on PATH"));
}

#[test]
fn bottles_flags_work_without_bottles_configuration() {
    let temp = tempfile::tempdir().unwrap();
    let (source, config) = fixture(temp.path());
    fs::write(&config, "[meta]\nname_template = '{game_name}'\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .arg("install")
        .arg(&source)
        .arg("--config")
        .arg(&config)
        .arg("--bottles-root")
        .arg(temp.path().join("bottles"))
        .args([
            "--bottle",
            "default",
            "--bottles-install-path",
            "drive_c/games",
            "--deep-copy",
        ])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        temp.path()
            .join("bottles/default/drive_c/games/game/Game.exe")
            .is_file()
    );
}

#[test]
fn bottle_dates_are_saved_as_quoted_strings() {
    let temp = tempfile::tempdir().unwrap();
    let (source, config) = fixture(temp.path());
    let path = temp.path().join("bottles/unity/bottle.yml");
    fs::write(&path, "Name: keep\nCreation_Date: 2026-10-26 21:29:09.720600\nUpdate_Date: 2026-12-25 15:25:28.661972\nExternal_Programs: {}\nCustom_Field: preserved\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rustybottles"))
        .args(["install", "--bottle-auto"])
        .arg(&source)
        .arg("--config")
        .arg(&config)
        .arg("--deep-copy")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = fs::read_to_string(path).unwrap();
    assert!(saved.contains("Creation_Date: '2026-10-26 21:29:09.720600'"));
    assert!(
        saved
            .lines()
            .any(|line| line.starts_with("Update_Date: '") && line.ends_with('\''))
    );
    let document: serde_yaml::Value = serde_yaml::from_str(&saved).unwrap();
    let updated = document["Update_Date"].as_str().unwrap();
    chrono::NaiveDateTime::parse_from_str(updated, "%Y-%m-%d %H:%M:%S%.f").unwrap();
    assert_eq!(document["Custom_Field"].as_str(), Some("preserved"));
    assert_eq!(document["External_Programs"].as_mapping().unwrap().len(), 1);
}
