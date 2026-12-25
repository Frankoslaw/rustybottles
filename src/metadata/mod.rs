//! Ordered metadata stages operating on an extracted game tree.

pub mod engine;
pub mod executable;
pub mod hash;
pub mod icon;
pub mod name;
pub mod overrides;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataValue {
    Text(String),
    TextList(Vec<String>),
    IconSource(icon::IconSource),
    /// A path relative to the context root.
    Path(PathBuf),
}

#[derive(Debug, Clone)]
pub struct MetadataContext {
    root: PathBuf,
    pub values: HashMap<String, MetadataValue>,
    pub selection: Option<crate::SelectionMode>,
    pub stages: MetadataStages,
    pub executable_pattern: String,
    pub engine_rules: Option<std::collections::BTreeMap<String, engine::EngineRule>>,
    pub bottles: Option<crate::config::BottlesSettings>,
    pub overrides: std::collections::BTreeMap<String, crate::config::OverrideSettings>,
    pub bottles_cli: Option<crate::config::BottlesSettingsOverride>,
}

impl MetadataContext {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            values: HashMap::new(),
            selection: None,
            stages: MetadataStages::default(),
            executable_pattern: "*.exe".into(),
            engine_rules: None,
            bottles: None,
            overrides: std::collections::BTreeMap::new(),
            bottles_cli: None,
        }
    }

    pub(crate) fn set_root(&mut self, root: PathBuf) {
        self.root = root;
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

/// Optional metadata stages, run after executable selection in dependency order.
#[derive(Debug, Default, Clone)]
pub struct MetadataStages {
    pub engine: bool,
    pub hashes: bool,
    pub icon: bool,
    pub rpgmaker_quirks: bool,
    pub name_template: Option<String>,
}

/// Run enabled stages in order: executable, engine, overrides, icon, hashes, then name.
pub fn run(
    context: &mut MetadataContext,
    selector: &mut dyn crate::ExecutableSelector,
) -> anyhow::Result<()> {
    if let Some(selection) = context.selection.clone() {
        executable::run(context, &selection, selector)?;
    }

    if context.stages.engine {
        if let Some(rules) = context.engine_rules.clone() {
            engine::run_with_rules(context, &rules)?;
        } else {
            engine::run(context)?;
        }
    }

    if context.stages.engine {
        overrides::run(context)?;
    }

    if let (Some(settings), Some(cli)) = (&mut context.bottles, &context.bottles_cli) {
        overrides::apply(settings, cli);
    }

    if context
        .bottles
        .as_ref()
        .map_or(context.stages.rpgmaker_quirks, |settings| {
            settings.rpgmaker_quirks
        })
    {
        engine::apply_rpgmaker_quirks(context);
    }

    if context.stages.icon {
        icon::run(context)?;
    }

    if context.stages.hashes {
        hash::run(context)?;
    }

    if let Some(template) = context.stages.name_template.clone() {
        name::run(context, &template)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ExecutableSelector, SelectionMode};
    use std::fs;

    struct Selector;
    impl ExecutableSelector for Selector {
        fn select(&mut self, _: &[PathBuf]) -> anyhow::Result<Vec<usize>> {
            Ok(vec![0])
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

        engine::run_with_rules(&mut context, &std::collections::BTreeMap::new()).unwrap();
        name::run(&mut context, "{game_name}: {unknown}").unwrap();

        assert_eq!(
            context.values.get("name"),
            Some(&MetadataValue::Text("game: {unknown}".into()))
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

        context.selection = Some(SelectionMode::Ask);
        context.stages = MetadataStages {
            engine: true,
            hashes: true,
            icon: false,
            rpgmaker_quirks: true,
            name_template: Some("{game_name}|{exe_name}|{exe_hash}|{unknown}".into()),
        };
        run(&mut context, &mut Selector).unwrap();
        assert_eq!(context.values.get("name"), Some(&MetadataValue::Text("Cool RPG|Game|ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad|{unknown}".into())));
    }
}
