use thiserror::Error;

/// Storage failures.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Validation or invariant failure.
    #[error("{0}")]
    Invalid(String),
    /// Row not found.
    #[error("not found")]
    NotFound,
    /// Optimistic or uniqueness conflict.
    #[error("conflict: {0}")]
    Conflict(String),
    /// Remote clock is too far ahead.
    #[error("clock_ahead")]
    ClockAhead,
    /// Database is on a network filesystem.
    #[error("database path is on a network filesystem: {0}")]
    NetworkFilesystem(String),
    /// Underlying engine error.
    #[error("{0}")]
    Engine(String),
}
