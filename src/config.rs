use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

fn default_true() -> bool {
    true
}
fn default_pattern() -> String {
    "*.exe".into()
}
fn default_template() -> String {
    "{game_name}".into()
}
fn default_max_depth() -> usize {
    32
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub app: AppSettings,
    pub extract: ExtractSettings,
    pub meta: MetaSettings,
    pub bottles: Option<BottlesSettings>,
    pub overrides: BTreeMap<String, OverrideSettings>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppSettings {
    pub cleanup_source: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum ExtractUntil {
    Executable,
    #[default]
    #[serde(alias = "no_archives", alias = "no-archives")]
    NoArchives,
    #[serde(alias = "max_depth", alias = "max-depth")]
    MaxDepth,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExtractSettings {
    pub force: bool,
    pub password: Option<String>,
    #[serde(default = "default_true")]
    pub extract_recursive: bool,
    pub extract_until: ExtractUntil,
    #[serde(default = "default_max_depth")]
    pub max_depth: usize,
    #[serde(default = "default_true")]
    pub extract_all_branches: bool,
}

impl std::fmt::Debug for ExtractSettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ExtractSettings")
            .field("force", &self.force)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .field("extract_recursive", &self.extract_recursive)
            .field("extract_until", &self.extract_until)
            .field("max_depth", &self.max_depth)
            .field("extract_all_branches", &self.extract_all_branches)
            .finish()
    }
}

impl Default for ExtractSettings {
    fn default() -> Self {
        Self {
            force: false,
            password: None,
            extract_recursive: true,
            extract_until: ExtractUntil::NoArchives,
            max_depth: 32,
            extract_all_branches: true,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MetaSettings {
    #[serde(default = "default_pattern")]
    pub executable_pattern: String,
    #[serde(default = "default_template")]
    pub name_template: String,
    pub prefer_longest: bool,
    pub ignore_common: bool,
}

impl Default for MetaSettings {
    fn default() -> Self {
        Self {
            executable_pattern: default_pattern(),
            name_template: default_template(),
            prefer_longest: false,
            ignore_common: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BottlesSettings {
    pub root: PathBuf,
    pub bottle: String,
    pub install_path: Option<PathBuf>,
    #[serde(default = "default_true")]
    pub shortcut_entry: bool,
    #[serde(default)]
    pub library_entry: bool,
    #[serde(default)]
    pub force: bool,
    #[serde(default)]
    pub rpgmaker_quirks: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverrideSettings {
    pub search_files: Vec<PathBuf>,
    #[serde(default)]
    pub search_recursive: bool,
    pub bottles: Option<BottlesSettingsOverride>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BottlesSettingsOverride {
    pub root: Option<PathBuf>,
    pub bottle: Option<String>,
    pub install_path: Option<PathBuf>,
    pub shortcut_entry: Option<bool>,
    pub library_entry: Option<bool>,
    pub force: Option<bool>,
    pub rpgmaker_quirks: Option<bool>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read config {}", path.display()))?;
        let mut config: Self = toml::from_str(&content)
            .with_context(|| format!("cannot parse config {}", path.display()))?;
        if let Some(bottles) = &mut config.bottles {
            bottles.root = expand(&bottles.root)?;
        }
        for rule in config.overrides.values_mut() {
            if let Some(root) = rule.bottles.as_mut().and_then(|b| b.root.as_mut()) {
                *root = expand(root)?;
            }
        }
        Ok(config)
    }
}

fn expand(path: &Path) -> Result<PathBuf> {
    let raw = path.to_str().context("config path is not valid UTF-8")?;
    Ok(PathBuf::from(shellexpand::full(raw)?.into_owned()))
}
