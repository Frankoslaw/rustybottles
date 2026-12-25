use std::fs;

use rustybottles::config::Config;

#[test]
fn parses_config_sections_and_bottles_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rustybottles.toml");
    fs::write(
        &path,
        r#"
[app]
cleanup_source = false

[extract]
extract_recursive = false
extract_until = "noarchives"

[meta]
executable_pattern = "Game*.exe"
name_template = "{game_name}"
prefer_longest = false

[bottles]
root = "/tmp/bottles"
bottle = "games"
install_path = "drive_c/games"
shortcut_entry = true

[overrides.unity]
search_files = ["UnityPlayer*.*"]
search_recursive = true
[overrides.unity.bottles]
bottle = "unity"
"#,
    )
    .unwrap();

    let config = Config::load(&path).unwrap();
    assert!(!config.extract.extract_recursive);
    let executable = config.meta;
    assert_eq!(executable.executable_pattern, "Game*.exe");
    assert!(!executable.prefer_longest);
    assert_eq!(config.bottles.unwrap().bottle, "games");
    let unity = &config.overrides["unity"];
    assert!(unity.search_recursive);
    assert_eq!(
        unity.bottles.as_ref().unwrap().bottle.as_deref(),
        Some("unity")
    );
}
