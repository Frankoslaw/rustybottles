use std::fs;

use rustybottles::config::Config;

#[test]
fn parses_legacy_sections_and_bottles_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rustybottles.toml");
    fs::write(
        &path,
        r#"
[app]
workdir = "/tmp/work"
source_strategy = "copy"
cleanup_workdir = true
delete_original = false

[extract]
extract_recursive = false
extract_until = "noarchives"

[executable]
search_pattern = "Game*.exe"
use_longest_name = false

[bottles]
root = "/tmp/bottles"
bottle = "games"
install_path = "drive_c/games"
create_shortcut = true

[overrides.unity]
search_files = ["UnityPlayer*.*"]
search_recursive = true
[overrides.unity.bottles]
bottle = "unity"
"#,
    )
    .unwrap();

    let config = Config::load(&path).unwrap();
    assert!(!config.extract.unwrap().extract_recursive);
    let executable = config.executable.unwrap();
    assert_eq!(executable.search_pattern, "Game*.exe");
    assert!(!executable.prefer_longest);
    assert_eq!(config.bottles.unwrap().bottle, "games");
    let unity = &config.overrides.unwrap()["unity"];
    assert!(unity.search_recursive);
    assert_eq!(
        unity.bottles.as_ref().unwrap().bottle.as_deref(),
        Some("unity")
    );
}
