//! Independent metadata stages operating on an extracted game tree.

pub mod engine;
pub mod executable;
pub mod name;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataValue {
    Text(String),
    TextList(Vec<String>),
    /// A path relative to the context root.
    Path(PathBuf),
}

#[derive(Debug, Clone)]
pub struct MetadataContext {
    root: PathBuf,
    pub values: HashMap<String, MetadataValue>,
}

impl MetadataContext {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            values: HashMap::new(),
        }
    }

    pub(crate) fn set_root(&mut self, root: PathBuf) {
        self.root = root;
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ExecutableSelector, SelectionMode};
    use std::fs;

    struct Selector;
    impl ExecutableSelector for Selector {
        fn select(&mut self, _: &[PathBuf]) -> anyhow::Result<usize> {
            Ok(0)
        }
    }

    #[test]
    fn stages_share_metadata_and_render_names() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("game")).unwrap();
        fs::write(dir.path().join("game/game.exe"), "").unwrap();
        fs::write(dir.path().join("game/UnityPlayer.dll"), "").unwrap();
        let mut context = MetadataContext::new(dir.path().to_path_buf());

        executable::run(&mut context, &SelectionMode::Ask, &mut Selector).unwrap();
        context
            .values
            .insert("game_name".into(), MetadataValue::Text("Game".into()));
        engine::run_with_rules(&mut context, &std::collections::BTreeMap::new()).unwrap();
        name::run(&mut context, "{game_name}: {unknown}").unwrap();

        assert_eq!(
            context.values.get("name"),
            Some(&MetadataValue::Text("Game: {unknown}".into()))
        );
    }

    #[test]
    fn recognizes_rpgmaker_and_rejects_missing_template_fields() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("www")).unwrap();
        fs::write(dir.path().join("www/index.html"), "").unwrap();
        fs::write(dir.path().join("package.json"), "{}").unwrap();
        let mut context = MetadataContext::new(dir.path().to_path_buf());

        engine::run(&mut context).unwrap();
        assert_eq!(
            context.values.get("engines"),
            Some(&MetadataValue::TextList(vec!["rpgmaker".into()]))
        );
        name::run(&mut context, "{missing}").unwrap();
        assert_eq!(
            context.values.get("name"),
            Some(&MetadataValue::Text("{missing}".into()))
        );
    }
    #[test]
    fn main_marker_rules_can_match_multiple_engines() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("UnityCrashHandler64.exe"), "").unwrap();
        fs::write(dir.path().join("manifest.json"), "").unwrap();
        let mut context = MetadataContext::new(dir.path().to_path_buf());

        engine::run(&mut context).unwrap();
        assert_eq!(
            context.values.get("engines"),
            Some(&MetadataValue::TextList(vec![
                "rpgmaker".into(),
                "unity".into()
            ]))
        );
    }

    #[test]
    fn main_name_template_uses_package_and_hashes() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Game.exe"), "abc").unwrap();
        fs::write(
            dir.path().join("package.json"),
            r#"{"name":"Cool RPG","main":"www/index.html"}"#,
        )
        .unwrap();
        let mut context = MetadataContext::new(dir.path().to_path_buf());
        context
            .values
            .insert("executable".into(), MetadataValue::Path("Game.exe".into()));

        name::populate(
            &mut context,
            true,
            "{game_name}|{exe_name}|{exe_hash}|{unknown}",
        )
        .unwrap();
        assert_eq!(context.values.get("name"), Some(&MetadataValue::Text("Cool RPG|Game|ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad|{unknown}".into())));
    }
}
