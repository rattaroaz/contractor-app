use thiserror::Error;

/// Domain validation and arithmetic failures.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    /// A value failed validation.
    #[error("{0}")]
    Invalid(String),
    /// Checked arithmetic overflowed.
    #[error("arithmetic overflow")]
    Overflow,
    /// Currencies did not match.
    #[error("currency mismatch: {left} vs {right}")]
    CurrencyMismatch { left: String, right: String },
}
