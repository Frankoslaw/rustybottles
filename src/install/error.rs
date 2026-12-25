#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("installation preparation failed")]
    Preparation(#[source] anyhow::Error),

    #[error("archive extraction failed")]
    Extraction(#[source] anyhow::Error),

    #[error("executable selection failed")]
    Selection(#[source] anyhow::Error),

    #[error("copy to destination failed")]
    Copy(#[source] anyhow::Error),

    #[error("Bottles integration failed")]
    Bottles(#[source] anyhow::Error),

    #[error("temporary cleanup failed")]
    Cleanup(#[source] anyhow::Error),
}
