use std::fs;
use std::path::PathBuf;

use rustybottles::{BottleSelectionMode, ExecutableSelector, InstallRequest, install_game};

struct Selector {
    bottles: Vec<Vec<String>>,
}

impl ExecutableSelector for Selector {
    fn select(&mut self, candidates: &[PathBuf]) -> anyhow::Result<Vec<usize>> {
        Ok((0..candidates.len()).collect())
    }

    fn select_bottle(&mut self, candidates: &[String]) -> anyhow::Result<usize> {
        self.bottles.push(candidates.to_vec());
        Ok(1)
    }
}

#[test]
fn installs_selected_executables_in_separate_folders() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("first.exe"), "first").unwrap();
    fs::write(source.join("second.exe"), "second").unwrap();

    let mut request = InstallRequest::new(source, temp.path().join("game"));
    request.cleanup_source = true;
    let result = install_game(
        &request,
        &mut Selector {
            bottles: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(result.installations.len(), 2);
    assert!(temp.path().join("first/first.exe").is_file());
    assert!(temp.path().join("second/second.exe").is_file());
    assert!(!request.archive.exists());
}

#[test]
fn chooses_one_existing_bottle_per_game() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    let bottles = temp.path().join("bottles");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("game.exe"), "game").unwrap();
    fs::create_dir_all(bottles.join("alpha")).unwrap();
    fs::create_dir_all(bottles.join("beta")).unwrap();
    fs::write(bottles.join("not-a-bottle"), "file").unwrap();

    let mut request = InstallRequest::new(source, "game".into());
    request.bottles = Some(rustybottles::config::BottlesSettings {
        root: bottles.clone(),
        bottle: "alpha".into(),
        install_path: Some("drive_c/games".into()),
        shortcut_entry: false,
        library_entry: false,
        force: false,
        rpgmaker_quirks: false,
    });
    request.bottle_selection = BottleSelectionMode::Ask;
    let mut selector = Selector {
        bottles: Vec::new(),
    };
    let result = install_game(&request, &mut selector).unwrap();
    assert_eq!(selector.bottles, vec![vec!["alpha", "beta"]]);
    assert!(
        result.installations[0]
            .root
            .starts_with(bottles.join("beta"))
    );
}

#[test]
fn same_executable_names_get_distinct_destinations() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    fs::create_dir_all(source.join("one")).unwrap();
    fs::create_dir_all(source.join("two")).unwrap();
    fs::write(source.join("one/Game.exe"), "first").unwrap();
    fs::write(source.join("two/Game.exe"), "second").unwrap();
    let request = InstallRequest::new(source, temp.path().join("game"));
    let result = install_game(
        &request,
        &mut Selector {
            bottles: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(result.installations.len(), 2);
    assert_eq!(
        fs::read_to_string(temp.path().join("Game/Game.exe")).unwrap(),
        "first"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("Game-2/Game.exe")).unwrap(),
        "second"
    );
}

#[test]
fn later_failure_keeps_source_and_prior_installation() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("first.exe"), "first").unwrap();
    fs::write(source.join("second.exe"), "second").unwrap();
    fs::create_dir(temp.path().join("second")).unwrap();
    let mut request = InstallRequest::new(source.clone(), temp.path().join("game"));
    request.cleanup_source = true;
    assert!(
        install_game(
            &request,
            &mut Selector {
                bottles: Vec::new()
            }
        )
        .is_err()
    );
    assert!(source.join("first.exe").is_file());
    assert!(temp.path().join("first/first.exe").is_file());
}

#[test]
fn automatic_bottle_overrides_are_scoped_to_each_executable_folder() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    let bottles = temp.path().join("bottles");
    fs::create_dir_all(source.join("unity")).unwrap();
    fs::create_dir_all(source.join("other")).unwrap();
    fs::write(source.join("unity/one.exe"), "first").unwrap();
    fs::write(source.join("unity/UnityPlayer.dll"), "marker").unwrap();
    fs::write(source.join("other/two.exe"), "second").unwrap();
    fs::create_dir_all(bottles.join("default")).unwrap();
    fs::create_dir_all(bottles.join("unity")).unwrap();

    let config: rustybottles::config::Config = toml::from_str(&format!(
        r#"
[bottles]
root = {:?}
bottle = "default"
install_path = "drive_c/games"
shortcut_entry = false
[overrides.unity]
search_files = ["UnityPlayer*.*"]
[overrides.unity.bottles]
bottle = "unity"
"#,
        bottles.to_str().unwrap()
    ))
    .unwrap();
    let mut request = InstallRequest::new(source, "archive".into());
    request.bottles = config.bottles;
    request.overrides = config.overrides.clone();
    request.engine_rules = Some(
        config
            .overrides
            .iter()
            .map(|(name, rule)| {
                (
                    name.clone(),
                    rustybottles::metadata::engine::EngineRule {
                        search_files: rule.search_files.clone(),
                        search_recursive: rule.search_recursive,
                    },
                )
            })
            .collect(),
    );
    request.bottle_selection = BottleSelectionMode::Auto;
    let result = install_game(
        &request,
        &mut Selector {
            bottles: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(result.installations.len(), 2);
    assert!(bottles.join("unity/drive_c/games/one/one.exe").is_file());
    assert!(bottles.join("default/drive_c/games/two/two.exe").is_file());
}

#[test]
fn previews_each_executable_before_asking_for_a_bottle() {
    struct RecordingSelector(Vec<String>);
    impl ExecutableSelector for RecordingSelector {
        fn select(&mut self, _: &[PathBuf]) -> anyhow::Result<Vec<usize>> {
            Ok(vec![0, 1])
        }
        fn preview_executable(
            &mut self,
            root: &std::path::Path,
            executable: &std::path::Path,
        ) -> anyhow::Result<()> {
            assert!(root.join(executable).is_file());
            self.0.push(format!("preview:{}", executable.display()));
            Ok(())
        }
        fn select_bottle(&mut self, _: &[String]) -> anyhow::Result<usize> {
            self.0.push("bottle".into());
            Ok(0)
        }
    }

    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    let bottles = temp.path().join("bottles");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("first.exe"), "first").unwrap();
    fs::write(source.join("second.exe"), "second").unwrap();
    fs::create_dir_all(bottles.join("alpha")).unwrap();
    fs::create_dir_all(bottles.join("beta")).unwrap();
    let mut request = InstallRequest::new(source, "game".into());
    request.bottles = Some(rustybottles::config::BottlesSettings {
        root: bottles,
        bottle: "alpha".into(),
        install_path: Some("drive_c/games".into()),
        shortcut_entry: false,
        library_entry: false,
        force: false,
        rpgmaker_quirks: false,
    });
    let mut selector = RecordingSelector(Vec::new());
    install_game(&request, &mut selector).unwrap();
    assert_eq!(
        selector.0,
        [
            "preview:first.exe",
            "bottle",
            "preview:second.exe",
            "bottle"
        ]
    );

    request.bottle_preview = false;
    request.force = true;
    selector.0.clear();
    install_game(&request, &mut selector).unwrap();
    assert_eq!(selector.0, ["bottle", "bottle"]);
}
