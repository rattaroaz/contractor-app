//! Field-level change unit exchanged by push and pull.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Map of column name to JSON value.
pub type FieldMap = BTreeMap<String, Value>;

/// Operation carried by a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeOp {
    /// Insert a new row.
    Insert,
    /// Update selected fields.
    Update,
    /// Soft-delete a row.
    SoftDelete,
    /// Restore a soft-deleted row.
    Restore,
}

impl ChangeOp {
    /// Storage text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Insert => "insert",
            Self::Update => "update",
            Self::SoftDelete => "soft_delete",
            Self::Restore => "restore",
        }
    }

    /// Parse storage text.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "insert" => Some(Self::Insert),
            "update" => Some(Self::Update),
            "soft_delete" => Some(Self::SoftDelete),
            "restore" => Some(Self::Restore),
            _ => None,
        }
    }
}

/// One field-level change. `change_id` is the idempotency key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// Stable UUID for this change.
    pub change_id: String,
    /// Table name.
    pub table: String,
    /// Row id.
    pub row_id: String,
    /// Operation.
    pub op: ChangeOp,
    /// Changed columns.
    pub fields: FieldMap,
    /// Optional aggregate row version observed by the writer.
    pub base_row_version: Option<i64>,
    /// HLC of the write.
    pub hlc: String,
    /// Writing device.
    pub device_id: String,
    /// Company.
    pub company_id: String,
    /// Acting user, when known.
    pub actor_user_id: Option<String>,
}

impl Change {
    /// Build a change with an explicit id.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        change_id: impl Into<String>,
        table: impl Into<String>,
        row_id: impl Into<String>,
        op: ChangeOp,
        fields: FieldMap,
        hlc: impl Into<String>,
        device_id: impl Into<String>,
        company_id: impl Into<String>,
    ) -> Self {
        Self {
            change_id: change_id.into(),
            table: table.into(),
            row_id: row_id.into(),
            op,
            fields,
            base_row_version: None,
            hlc: hlc.into(),
            device_id: device_id.into(),
            company_id: company_id.into(),
            actor_user_id: None,
        }
    }
}
