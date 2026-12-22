//! Deterministic field-level merge rules.

use serde_json::Value;

use crate::change::{Change, ChangeOp};
use crate::hlc_device_wins;

/// Derived financial caches that are recomputed, never merged by field LWW.
pub const DERIVED_FINANCIAL_FIELDS: &[&str] = &["amount_paid_minor", "balance_minor", "contract_value_minor"];

/// Append-only tables that merge by union on id.
pub const APPEND_ONLY_TABLES: &[&str] = &[
    "payments_received",
    "payment_allocations",
    "job_cost_postings",
    "change_log",
    "signature_events",
    "agent_proposal_events",
    "domain_events",
];

/// Financial aggregates that use aggregate-level optimistic concurrency.
pub const FINANCIAL_AGGREGATES: &[&str] = &["estimates", "invoices", "change_orders", "pay_runs"];

/// Per-field version stamp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldVersion {
    /// HLC of the winning write.
    pub hlc: String,
    /// Device that wrote the winning value.
    pub device_id: String,
}

/// Result of applying one change to a replica row.
#[derive(Clone, Debug, PartialEq)]
pub enum MergeOutcome {
    /// Change applied or merged.
    Applied,
    /// Change ignored because a later write already won or the id already exists.
    Ignored,
    /// Human review is required.
    Conflict {
        /// Reason code.
        reason: String,
        /// Column, or `*`.
        column: String,
    },
}

/// True for derived financial cache columns.
pub fn is_derived_financial(column: &str) -> bool {
    DERIVED_FINANCIAL_FIELDS.contains(&column)
}

/// True for append-only tables.
pub fn is_append_only(table: &str) -> bool {
    APPEND_ONLY_TABLES.contains(&table)
}

/// True for financial aggregate roots.
pub fn is_financial_aggregate(table: &str) -> bool {
    FINANCIAL_AGGREGATES.contains(&table)
}

/// True when a change must never be silently resolved.
pub fn requires_review(table: &str, fields: &crate::FieldMap, current: Option<&crate::FieldMap>) -> Option<String> {
    if table == "signature_events" || table == "signatures" {
        if let Some(existing) = current
            && existing != fields
        {
            return Some("signature_record".into());
        }
        return None;
    }
    let row = current?;
    if table == "invoices" && is_posted_invoice(row) && mutates_business_fields(fields) {
        return Some("posted_invoice".into());
    }
    if table == "contracts" && is_signed_contract(row) && mutates_business_fields(fields) {
        return Some("signed_contract".into());
    }
    if table == "estimates" && is_approved(row) && mutates_business_fields(fields) {
        return Some("approved_estimate".into());
    }
    if table == "pay_runs" && is_approved(row) && mutates_business_fields(fields) {
        return Some("approved_pay_run".into());
    }
    None
}

fn mutates_business_fields(fields: &crate::FieldMap) -> bool {
    fields.keys().any(|key| {
        !matches!(
            key.as_str(),
            "hlc_ts" | "device_id" | "row_version" | "updated_at" | "updated_by"
        )
    })
}

fn is_posted_invoice(row: &crate::FieldMap) -> bool {
    row.get("posted").and_then(Value::as_i64) == Some(1)
        || matches!(
            row.get("status").and_then(Value::as_str),
            Some("sent" | "partially_paid" | "paid" | "posted")
        )
}

fn is_signed_contract(row: &crate::FieldMap) -> bool {
    matches!(row.get("status").and_then(Value::as_str), Some("signed" | "executed"))
        || row.get("signed_at").is_some_and(|v| !v.is_null())
}

fn is_approved(row: &crate::FieldMap) -> bool {
    row.get("approval_status").and_then(Value::as_str) == Some("approved")
        || matches!(row.get("status").and_then(Value::as_str), Some("approved" | "paid"))
}

/// True when the candidate field write wins.
pub fn field_wins(candidate: &FieldVersion, current: &FieldVersion) -> bool {
    hlc_device_wins(&candidate.hlc, &candidate.device_id, &current.hlc, &current.device_id)
}

/// Apply one change onto an optional current row and its field versions.
pub fn apply_change(
    current: Option<&crate::FieldMap>,
    versions: &std::collections::BTreeMap<String, FieldVersion>,
    change: &Change,
) -> (
    crate::FieldMap,
    std::collections::BTreeMap<String, FieldVersion>,
    MergeOutcome,
) {
    if is_append_only(&change.table) {
        if current.is_some() {
            return (
                current.cloned().unwrap_or_default(),
                versions.clone(),
                MergeOutcome::Ignored,
            );
        }
        let mut row = change.fields.clone();
        row.entry("id".into()).or_insert(Value::String(change.row_id.clone()));
        let mut next_versions = versions.clone();
        for column in row.keys() {
            next_versions.insert(
                column.clone(),
                FieldVersion {
                    hlc: change.hlc.clone(),
                    device_id: change.device_id.clone(),
                },
            );
        }
        return (row, next_versions, MergeOutcome::Applied);
    }

    if let Some(reason) = requires_review(&change.table, &change.fields, current)
        && current.is_some()
        && change.op != ChangeOp::Insert
    {
        return (
            current.cloned().unwrap_or_default(),
            versions.clone(),
            MergeOutcome::Conflict {
                reason,
                column: "*".into(),
            },
        );
    }

    if is_financial_aggregate(&change.table)
        && let (Some(row), Some(base)) = (current, change.base_row_version)
        && row.get("row_version").and_then(Value::as_i64).unwrap_or(1) != base
        && change.op == ChangeOp::Update
    {
        return (
            row.clone(),
            versions.clone(),
            MergeOutcome::Conflict {
                reason: "financial_aggregate".into(),
                column: "*".into(),
            },
        );
    }

    let mut row = current.cloned().unwrap_or_default();
    let mut next_versions = versions.clone();
    let mut applied = false;

    match change.op {
        ChangeOp::Insert | ChangeOp::Update | ChangeOp::Restore => {
            if change.op == ChangeOp::Restore {
                let candidate = FieldVersion {
                    hlc: change.hlc.clone(),
                    device_id: change.device_id.clone(),
                };
                let wins = next_versions
                    .get("deleted_at")
                    .map(|current_version| field_wins(&candidate, current_version))
                    .unwrap_or(true);
                if wins {
                    row.insert("deleted_at".into(), Value::Null);
                    next_versions.insert("deleted_at".into(), candidate);
                    applied = true;
                }
            }
            for (column, value) in &change.fields {
                if is_derived_financial(column) {
                    continue;
                }
                let candidate = FieldVersion {
                    hlc: change.hlc.clone(),
                    device_id: change.device_id.clone(),
                };
                let wins = next_versions
                    .get(column)
                    .map(|current_version| field_wins(&candidate, current_version))
                    .unwrap_or(true);
                if wins {
                    row.insert(column.clone(), value.clone());
                    next_versions.insert(column.clone(), candidate);
                    applied = true;
                }
            }
            row.entry("id".into()).or_insert(Value::String(change.row_id.clone()));
        }
        ChangeOp::SoftDelete => {
            let candidate = FieldVersion {
                hlc: change.hlc.clone(),
                device_id: change.device_id.clone(),
            };
            let wins = next_versions
                .get("deleted_at")
                .map(|current_version| field_wins(&candidate, current_version))
                .unwrap_or(true);
            if wins {
                let stamp = change
                    .fields
                    .get("deleted_at")
                    .cloned()
                    .unwrap_or(Value::String(change.hlc.clone()));
                row.insert("deleted_at".into(), stamp);
                next_versions.insert("deleted_at".into(), candidate);
                applied = true;
            }
        }
    }

    if applied {
        (row, next_versions, MergeOutcome::Applied)
    } else if current.is_some() {
        (row, next_versions, MergeOutcome::Ignored)
    } else {
        (row, next_versions, MergeOutcome::Applied)
    }
}
