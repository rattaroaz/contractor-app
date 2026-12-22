//! Consistent API error format.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

/// API error.
#[derive(Debug)]
pub struct ApiError {
    /// HTTP status.
    pub status: StatusCode,
    /// Machine code.
    pub code: String,
    /// Message.
    pub message: String,
    /// Details.
    pub details: Value,
    /// Request id.
    pub request_id: String,
}

impl ApiError {
    /// Build an error.
    pub fn new(status: StatusCode, code: &str, message: impl Into<String>, request_id: impl Into<String>) -> Self {
        Self {
            status,
            code: code.into(),
            message: message.into(),
            details: json!({}),
            request_id: request_id.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = json!({
            "code": self.code,
            "message": self.message,
            "details": self.details,
            "request_id": self.request_id
        });
        (self.status, Json(body)).into_response()
    }
}
