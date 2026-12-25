mod archive;
pub mod bottles;
pub mod config;
mod install;
pub mod metadata;

use std::path::{Path, PathBuf};

pub use archive::part_name as archive_part_name;
pub use archive::{ExtractionBackend, source_parts};
pub use install::InstallError;

#[derive(Debug, Clone)]
pub struct InstallRequest {
    pub archive: PathBuf,
    pub install_path: PathBuf,
    pub backend: ExtractionBackend,
    pub shallow: bool,
    pub selection: SelectionMode,
    pub bottle_selection: BottleSelectionMode,
    pub bottle_preview: bool,
    pub executable_pattern: String,
    pub extraction: ExtractionSettings,
    pub cleanup_source: bool,
    pub force: bool,
    pub name_template: String,
    pub engine_rules: Option<std::collections::BTreeMap<String, metadata::engine::EngineRule>>,
    pub bottles: Option<config::BottlesSettings>,
    pub bottles_cli: Option<config::BottlesSettingsOverride>,
    /// Whether an explicit installation path takes precedence over the bottle default.
    pub bottles_use_install_path: bool,
    /// Explicitly override the resolved Bottles force setting.
    pub bottles_force: Option<bool>,
    pub overrides: std::collections::BTreeMap<String, config::OverrideSettings>,
}

impl InstallRequest {
    pub fn new(archive: PathBuf, install_path: PathBuf) -> Self {
        Self {
            archive,
            install_path,
            backend: ExtractionBackend::default(),
            shallow: true,
            selection: SelectionMode::Ask,
            bottle_selection: BottleSelectionMode::Ask,
            bottle_preview: true,
            executable_pattern: "*.exe".into(),
            extraction: ExtractionSettings::default(),
            cleanup_source: false,
            force: false,
            name_template: "{game_name}".into(),
            engine_rules: None,
            bottles: None,
            bottles_cli: None,
            bottles_use_install_path: false,
            bottles_force: None,
            overrides: std::collections::BTreeMap::new(),
        }
    }
}

#[derive(Clone)]
pub struct ExtractionSettings {
    pub recursive: bool,
    pub until: config::ExtractUntil,
    pub max_depth: usize,
    pub all_branches: bool,
    pub password: Option<String>,
}

impl Default for ExtractionSettings {
    fn default() -> Self {
        Self {
            recursive: true,
            until: config::ExtractUntil::NoArchives,
            max_depth: 32,
            all_branches: true,
            password: None,
        }
    }
}

impl std::fmt::Debug for ExtractionSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtractionSettings")
            .field("recursive", &self.recursive)
            .field("until", &self.until)
            .field("max_depth", &self.max_depth)
            .field("all_branches", &self.all_branches)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

#[derive(Debug, Default, Clone)]
pub enum SelectionMode {
    #[default]
    Ask,
    Exact(PathBuf),
    ExactMultiple(Vec<PathBuf>),
    Auto {
        prefer_longest: bool,
        ignore_common: bool,
    },
}

#[derive(Debug, Default, Clone)]
pub enum BottleSelectionMode {
    #[default]
    Ask,
    Exact(String),
    Auto,
}

pub trait ExecutableSelector {
    fn select(&mut self, candidates: &[PathBuf]) -> anyhow::Result<Vec<usize>>;

    fn preview_executable(&mut self, _root: &Path, _executable: &Path) -> anyhow::Result<()> {
        Ok(())
    }

    fn select_bottle(&mut self, _candidates: &[String]) -> anyhow::Result<usize> {
        anyhow::bail!("interactive bottle selection is unavailable")
    }
}

#[derive(Debug)]
pub struct InstallResult {
    pub installations: Vec<InstalledGame>,
}

#[derive(Debug)]
pub struct InstalledGame {
    pub root: PathBuf,
    pub executable: Option<PathBuf>,
    pub metadata: metadata::MetadataContext,
}

pub fn install_game(
    request: &InstallRequest,
    selector: &mut dyn ExecutableSelector,
) -> Result<InstallResult, InstallError> {
    install::install_game(request, selector)
}

/// List executable paths relative to the extracted source root.
pub fn list_executables(
    source: &Path,
    backend: ExtractionBackend,
) -> Result<Vec<PathBuf>, InstallError> {
    install::list_executables(source, backend, &ExtractionSettings::default(), "*.exe")
}

pub fn list_executables_with_settings(
    source: &Path,
    backend: ExtractionBackend,
    settings: &ExtractionSettings,
    pattern: &str,
) -> Result<Vec<PathBuf>, InstallError> {
    install::list_executables(source, backend, settings, pattern)
}
