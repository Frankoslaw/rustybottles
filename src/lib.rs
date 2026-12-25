use std::path::PathBuf;

// TODO: future releases should implement auto policies to decide which file is most likely to be proper name and exact which takes flag during cli trigger without asking during runtime for non-interactive modes
#[derive(Debug)]
pub enum SelectionPolicy {
    Ask,
}

#[derive(Debug)]
pub struct InstallRequest {
    pub archive: PathBuf,
    pub target: PathBuf,
    pub selection: SelectionPolicy,
}

#[derive(Debug)]
pub struct InstallReport {
    pub root: PathBuf,
    pub executable: PathBuf,
    pub warnings: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("installation is not implemented yet")]
    NotImplemented,
}

pub fn install(_request: InstallRequest) -> Result<InstallReport, InstallError> {
    Err(InstallError::NotImplemented)
}
