use ca_core_domain::{ActorId, ActorType, ApprovalStatus, CompanyId, DeviceId, EntityId};
use serde::{Deserialize, Serialize};

/// Standard sync columns present on every synced business row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncMeta {
    /// Row id.
    pub id: EntityId,
    /// Owning company.
    pub company_id: CompanyId,
    /// Device that last wrote the row.
    pub device_id: DeviceId,
    /// HLC of the last write.
    pub hlc_ts: String,
    /// Optimistic concurrency counter.
    pub row_version: i64,
    /// Created at UTC RFC 3339.
    pub created_at: String,
    /// Updated at UTC RFC 3339.
    pub updated_at: String,
    /// Soft-delete marker.
    pub deleted_at: Option<String>,
    /// Creating user.
    pub created_by: Option<String>,
    /// Updating user.
    pub updated_by: Option<String>,
    /// Last actor kind.
    pub actor_type: ActorType,
    /// Last actor id.
    pub actor_id: ActorId,
    /// Approval status.
    pub approval_status: ApprovalStatus,
    /// Proposal that created or last changed the row.
    pub proposal_id: Option<String>,
}

/// Field-level change log record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeRecord {
    /// Table name.
    pub table_name: String,
    /// Row id.
    pub row_id: String,
    /// Column name.
    pub column_name: String,
    /// Previous value.
    pub old_value: Option<String>,
    /// New value.
    pub new_value: Option<String>,
    /// HLC.
    pub hlc_ts: String,
    /// Device.
    pub device_id: String,
    /// User.
    pub user_id: Option<String>,
}

/// Outbox operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxOp {
    /// Insert.
    Insert,
    /// Update.
    Update,
    /// Soft delete.
    SoftDelete,
    /// Restore.
    Restore,
}

impl OutboxOp {
    /// Storage text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Insert => "insert",
            Self::Update => "update",
            Self::SoftDelete => "soft_delete",
            Self::Restore => "restore",
        }
    }
}

/// One outbox entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxEntry {
    /// Sequence.
    pub seq: i64,
    /// Table.
    pub table_name: String,
    /// Row id.
    pub row_id: String,
    /// Operation.
    pub op: OutboxOp,
    /// Changed columns JSON.
    pub payload_json: String,
    /// HLC.
    pub hlc_ts: String,
    /// Device.
    pub device_id: String,
}
