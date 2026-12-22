use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Structured command error codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// Input failed validation.
    Validation,
    /// Actor is not allowed.
    Forbidden,
    /// Optimistic or uniqueness conflict.
    Conflict,
    /// Dollar or rate limit exceeded.
    LimitExceeded,
    /// Target row missing.
    NotFound,
}

/// Command failure with an optional field path.
#[derive(Debug, Error, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[error("{code:?}: {message}")]
pub struct CommandError {
    /// Code.
    pub code: ErrorCode,
    /// Message.
    pub message: String,
    /// Field path, if any.
    pub field: Option<String>,
}

impl CommandError {
    /// Validation error.
    pub fn validation(field: &str, message: impl Into<String>) -> Self {
        Self {
            code: ErrorCode::Validation,
            message: message.into(),
            field: Some(field.into()),
        }
    }

    /// Forbidden.
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self {
            code: ErrorCode::Forbidden,
            message: message.into(),
            field: None,
        }
    }

    /// Not found.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            code: ErrorCode::NotFound,
            message: message.into(),
            field: None,
        }
    }

    /// Conflict.
    pub fn conflict(message: impl Into<String>) -> Self {
        Self {
            code: ErrorCode::Conflict,
            message: message.into(),
            field: None,
        }
    }

    /// Limit exceeded.
    pub fn limit(message: impl Into<String>) -> Self {
        Self {
            code: ErrorCode::LimitExceeded,
            message: message.into(),
            field: None,
        }
    }
}
