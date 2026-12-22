//! Push, pull, and negotiation message shapes.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Change;

/// Protocol version spoken by this crate.
pub const PROTOCOL_VERSION: u32 = 1;

/// Distinct protocol error codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncErrorCode {
    /// Client protocol is incompatible.
    UpdateRequired,
    /// Remote HLC is too far ahead.
    ClockAhead,
    /// Device cursor is behind the tombstone purge watermark.
    ResyncRequired,
    /// Caller cannot write this table or field.
    Forbidden,
    /// Payload exceeded batch or size limits.
    PayloadTooLarge,
    /// Authentication failed.
    Unauthorized,
}

impl SyncErrorCode {
    /// Wire text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UpdateRequired => "update_required",
            Self::ClockAhead => "clock_ahead",
            Self::ResyncRequired => "resync_required",
            Self::Forbidden => "forbidden",
            Self::PayloadTooLarge => "payload_too_large",
            Self::Unauthorized => "unauthorized",
        }
    }
}

/// Protocol negotiation request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NegotiateRequest {
    /// Client protocol version.
    pub protocol_version: u32,
    /// Device id.
    pub device_id: String,
    /// Device label.
    pub device_name: String,
}

/// Protocol negotiation response.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NegotiateResponse {
    /// Server protocol version.
    pub protocol_version: u32,
    /// Server application version.
    pub server_version: String,
    /// True when the client must upgrade.
    pub update_required: bool,
}

/// Push batch.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PushRequest {
    /// Protocol version.
    pub protocol_version: u32,
    /// Device.
    pub device_id: String,
    /// Company.
    pub company_id: String,
    /// Changes in outbox order.
    pub changes: Vec<Change>,
}

/// Per-change push result.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PushResult {
    /// Change id.
    pub change_id: String,
    /// accepted, merged, conflict, or rejected.
    pub status: String,
    /// Optional reason or error code.
    pub reason: Option<String>,
    /// Authoritative field values when server state differs.
    pub authoritative: Option<Value>,
    /// Assigned server sequence, when accepted.
    pub server_seq: Option<i64>,
}

/// Push response.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PushResponse {
    /// Per-change results.
    pub results: Vec<PushResult>,
    /// Highest assigned sequence.
    pub server_seq: i64,
}

/// Pull request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PullRequest {
    /// Cursor (`server_seq`).
    pub cursor: i64,
    /// Page size.
    pub limit: i64,
    /// Device.
    pub device_id: String,
}

/// Pull response.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PullResponse {
    /// Changes after the cursor.
    pub changes: Vec<PulledChange>,
    /// Next cursor.
    pub next_cursor: i64,
    /// True when more pages remain.
    pub has_more: bool,
    /// True when the client must re-snapshot.
    pub resync_required: bool,
}

/// One pulled change with server sequence.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PulledChange {
    /// Server sequence.
    pub server_seq: i64,
    /// Change body.
    pub change: Change,
}

/// Admin clock recovery action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockAction {
    /// Accept the future HLC with an audit record.
    Accept,
    /// Rebase the device clock and retry.
    Rebase,
}
