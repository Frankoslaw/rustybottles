mod archive;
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
}

impl InstallRequest {
    pub fn new(archive: PathBuf, target: PathBuf) -> Self {
        Self {
            archive,
            target,
            backend: ExtractionBackend::default(),
            shallow: true,
            selection: SelectionMode::Ask,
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
    install::list_executables(archive, backend)
}
