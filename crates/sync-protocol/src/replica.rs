//! In-memory replica used by merge property tests and multi-device simulation.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::Change;
use crate::merge::{FieldVersion, MergeOutcome, apply_change, is_derived_financial};

/// Compact change used by the simulator.
#[derive(Clone, Debug)]
pub struct SimChange {
    /// Change body.
    pub change: Change,
}

#[derive(Clone, Debug, Default)]
struct RowState {
    fields: BTreeMap<String, Value>,
    versions: BTreeMap<String, FieldVersion>,
}

/// One device or server replica.
#[derive(Clone, Debug, Default)]
pub struct Replica {
    rows: BTreeMap<(String, String), RowState>,
    seen: BTreeSet<String>,
    /// Open review conflicts.
    pub conflicts: Vec<(String, String, String)>,
    payments: BTreeMap<String, i64>,
    allocations: BTreeMap<String, (String, i64)>,
    log: Vec<Change>,
}

impl Replica {
    /// Empty replica.
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply a change idempotently.
    pub fn apply(&mut self, change: &Change) -> MergeOutcome {
        if !self.seen.insert(change.change_id.clone()) {
            return MergeOutcome::Ignored;
        }
        let key = (change.table.clone(), change.row_id.clone());
        let current = self.rows.get(&key);
        let (row, versions, outcome) = apply_change(
            current.map(|state| &state.fields),
            current.map(|state| &state.versions).unwrap_or(&BTreeMap::new()),
            change,
        );
        match &outcome {
            MergeOutcome::Conflict { reason, .. } => {
                self.conflicts
                    .push((change.table.clone(), change.row_id.clone(), reason.clone()));
            }
            MergeOutcome::Applied => {
                if change.table == "payments_received" {
                    let amount = change.fields.get("amount_minor").and_then(Value::as_i64).unwrap_or(0);
                    self.payments.insert(change.row_id.clone(), amount);
                }
                if change.table == "payment_allocations" {
                    let invoice = change
                        .fields
                        .get("invoice_id")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let amount = change.fields.get("amount_minor").and_then(Value::as_i64).unwrap_or(0);
                    self.allocations.insert(change.row_id.clone(), (invoice, amount));
                }
                self.rows.insert(key, RowState { fields: row, versions });
                self.log.push(change.clone());
                self.recompute_derived();
            }
            MergeOutcome::Ignored => {}
        }
        outcome
    }

    /// Canonical checksum of live rows.
    pub fn checksum(&self) -> String {
        let mut hasher = sha2::Sha256::new();
        use sha2::Digest;
        for ((table, row_id), state) in &self.rows {
            hasher.update(table.as_bytes());
            hasher.update(row_id.as_bytes());
            hasher.update(
                ca_storage_core::canonical_row(&Value::Object(state.fields.clone().into_iter().collect())).as_bytes(),
            );
        }
        hex::encode(hasher.finalize())
    }

    /// Snapshot of a row.
    pub fn row(&self, table: &str, row_id: &str) -> Option<&BTreeMap<String, Value>> {
        self.rows
            .get(&(table.to_string(), row_id.to_string()))
            .map(|s| &s.fields)
    }

    /// Accepted changes in apply order.
    pub fn log(&self) -> &[Change] {
        &self.log
    }

    fn recompute_derived(&mut self) {
        let mut paid: BTreeMap<String, i64> = BTreeMap::new();
        for (invoice, amount) in self.allocations.values() {
            *paid.entry(invoice.clone()).or_insert(0) += *amount;
        }
        for ((table, row_id), state) in &mut self.rows {
            if table == "invoices" {
                let total = state.fields.get("total_minor").and_then(Value::as_i64).unwrap_or(0);
                let amount_paid = *paid.get(row_id).unwrap_or(&0);
                state
                    .fields
                    .insert("amount_paid_minor".into(), Value::from(amount_paid));
                state
                    .fields
                    .insert("balance_minor".into(), Value::from(total - amount_paid));
            }
            for field in state.fields.keys().cloned().collect::<Vec<_>>() {
                if is_derived_financial(&field) && table != "invoices" && field != "contract_value_minor" {
                    // Other derived caches stay as recomputed values already stored.
                }
            }
        }
        let _ = &self.payments;
    }
}
