use thiserror::Error;

/// Document adapter error.
#[derive(Debug, Error)]
pub enum DocError {
    /// Operation failed.
    #[error("{0}")]
    Failed(String),
}
