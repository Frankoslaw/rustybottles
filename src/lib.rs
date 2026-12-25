mod archive;
pub mod config;
mod install;
pub mod metadata;

use std::path::{Path, PathBuf};

pub use archive::ExtractionBackend;
pub use install::InstallError;

#[derive(Debug)]
pub struct InstallRequest {
    pub archive: PathBuf,
    pub target: PathBuf,
    pub backend: ExtractionBackend,
    pub shallow: bool,
    pub selection: SelectionMode,
    pub executable_pattern: String,
    pub extract_recursive: bool,
    pub password: Option<String>,
    pub engine_rules: Option<std::collections::BTreeMap<String, metadata::engine::EngineRule>>,
}

impl InstallRequest {
    pub fn new(archive: PathBuf, target: PathBuf) -> Self {
        Self {
            archive,
            target,
            backend: ExtractionBackend::default(),
            shallow: true,
            selection: SelectionMode::Ask,
            executable_pattern: "*.exe".into(),
            extract_recursive: true,
            password: None,
            engine_rules: None,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub enum SelectionMode {
    #[default]
    Ask,
    Exact(PathBuf),
}

pub trait ExecutableSelector {
    fn select(&mut self, candidates: &[PathBuf]) -> anyhow::Result<usize>;
}

#[derive(Debug)]
pub struct InstallResult {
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

/// List executable paths relative to the extracted archive root.
pub fn list_executables(
    archive: &Path,
    backend: ExtractionBackend,
) -> Result<Vec<PathBuf>, InstallError> {
    install::list_executables(archive, backend, true, "*.exe", None)
}

/// List executables using the supplied extraction and discovery settings.
pub fn list_executables_with_settings(
    source: &Path,
    backend: ExtractionBackend,
    recursive: bool,
    pattern: &str,
    password: Option<&str>,
) -> Result<Vec<PathBuf>, InstallError> {
    install::list_executables(source, backend, recursive, pattern, password)
}
