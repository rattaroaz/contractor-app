//! Transport-agnostic sync wire types, HLC merge, conflict model, and idempotency keys.

mod change;
mod merge;
mod protocol;
mod replica;

pub use change::{Change, ChangeOp, FieldMap};
pub use merge::{
    APPEND_ONLY_TABLES, DERIVED_FINANCIAL_FIELDS, FINANCIAL_AGGREGATES, FieldVersion, MergeOutcome, apply_change,
    field_wins, is_append_only, is_derived_financial, is_financial_aggregate, requires_review,
};
pub use protocol::{
    ClockAction, NegotiateRequest, NegotiateResponse, PROTOCOL_VERSION, PullRequest, PullResponse, PulledChange,
    PushRequest, PushResponse, PushResult, SyncErrorCode,
};
pub use replica::{Replica, SimChange};

use ca_storage_core::{Hlc, OutboxOp};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Delta envelope pushed or pulled between devices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeltaEnvelope {
    /// Protocol version.
    pub protocol_version: u32,
    /// Sending device.
    pub device_id: String,
    /// Company.
    pub company_id: String,
    /// Outbox sequence on the sender.
    pub outbox_seq: i64,
    /// Table.
    pub table_name: String,
    /// Row id.
    pub row_id: String,
    /// Operation.
    pub op: OutboxOp,
    /// Changed columns.
    pub payload_json: String,
    /// HLC of the change.
    pub hlc_ts: String,
    /// Idempotency key for this envelope.
    pub idempotency_key: String,
}

/// Field-level conflict recorded when apply cannot proceed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictRecord {
    /// Table.
    pub table_name: String,
    /// Row.
    pub row_id: String,
    /// Column, or `*` for a row-level conflict.
    pub column_name: String,
    /// Local HLC.
    pub local_hlc: String,
    /// Remote HLC.
    pub remote_hlc: String,
    /// Reason code, e.g. `unique_constraint` or `financial_aggregate`.
    pub reason: String,
}

/// Last-writer-wins by HLC for non-financial fields.
pub fn lww_winner<'a>(local: &'a Hlc, remote: &'a Hlc) -> &'a Hlc {
    if remote > local { remote } else { local }
}

/// Content hash of a row payload, used for proposal staleness and blob identity.
pub fn content_hash(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode(digest)
}

/// Stable idempotency key from actor, command, and payload.
pub fn idempotency_key(actor_id: &str, command: &str, payload: &str) -> String {
    content_hash(format!("{actor_id}\n{command}\n{payload}").as_bytes())
}

/// Compare two HLC encodings. Unparsable values sort before valid clocks.
pub fn hlc_cmp(left: &str, right: &str) -> std::cmp::Ordering {
    match (Hlc::parse(left), Hlc::parse(right)) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        (Ok(_), Err(_)) => std::cmp::Ordering::Greater,
        (Err(_), Ok(_)) => std::cmp::Ordering::Less,
        (Err(_), Err(_)) => left.cmp(right),
    }
}

/// True when `candidate` wins against `current` using HLC then device id.
pub fn hlc_device_wins(candidate_hlc: &str, candidate_device: &str, current_hlc: &str, current_device: &str) -> bool {
    match hlc_cmp(candidate_hlc, current_hlc) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => candidate_device > current_device,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ca_core_domain::DeviceId;
    use ca_storage_core::Hlc;

    #[test]
    fn lww_picks_later_hlc() {
        let d = DeviceId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789ab").unwrap();
        let a = Hlc::new(10, 0, d).unwrap();
        let b = Hlc::new(11, 0, d).unwrap();
        assert_eq!(lww_winner(&a, &b).physical_ms(), 11);
    }

    #[test]
    fn content_hash_is_stable() {
        assert_eq!(content_hash(b"abc"), content_hash(b"abc"));
        assert_ne!(content_hash(b"abc"), content_hash(b"abd"));
    }
}
