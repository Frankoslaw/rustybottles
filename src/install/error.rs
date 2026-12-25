#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("installation preparation failed")]
    Preparation(#[source] anyhow::Error),

    #[error("archive extraction failed")]
    Extraction(#[source] anyhow::Error),
}
