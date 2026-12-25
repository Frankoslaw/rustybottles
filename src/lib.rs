mod archive;
mod install;

use std::path::PathBuf;

pub use archive::ExtractionBackend;
pub use install::InstallError;

#[derive(Debug)]
pub struct InstallRequest {
    pub archive: PathBuf,
    pub target: PathBuf,
    pub backend: ExtractionBackend,
}

#[derive(Debug)]
pub struct InstallResult {
    pub root: PathBuf,
}

pub fn install_game(request: &InstallRequest) -> Result<InstallResult, InstallError> {
    install::install_game(request)
}
