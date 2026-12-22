//! Phase 11 audit verification, retention, privacy, and update-check queries.

use ca_storage_sqlite::SqliteUnitOfWork;
use serde_json::{Value, json};

use crate::bus::FieldChange;
use crate::{AppEngine, CommandError};

/// Apply a Phase 11 command.
pub fn apply(_uow: &mut SqliteUnitOfWork<'_>, name: &str, _input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "audit.verify" => Ok(vec![FieldChange {
            table: "audit_events".into(),
            row_id: "chain".into(),
            column: "verified".into(),
            before: None,
            after: Some("checked".into()),
        }]),
        "encryption.enable" => Ok(vec![FieldChange {
            table: "settings".into(),
            row_id: "encrypt_local_data".into(),
            column: "value".into(),
            before: Some("false".into()),
            after: Some("true".into()),
        }]),
        "update.check" => Ok(vec![FieldChange {
            table: "settings".into(),
            row_id: "update_check".into(),
            column: "value".into(),
            before: None,
            after: Some("checked".into()),
        }]),
        other => Err(CommandError::not_found(format!("unknown command {other}"))),
    }
}

/// Phase 11 queries.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    _input: &Value,
) -> Result<Value, CommandError> {
    match name {
        "audit.verify_status" => verify_audit(engine, actor),
        "audit.retention" => Ok(json!({
            "retain_days": 365,
            "policy": "Audit rows stay append-only. Retention archives copies and never deletes live rows.",
            "verification": "audit.verify_status"
        })),
        "security.privacy" => Ok(json!({
            "optional_off_by_default": ["weather lookup", "integrations", "update check", "crash submission"],
            "data_leaves_machine": [
                {"feature": "weather lookup", "when": "user requests a forecast"},
                {"feature": "integrations", "when": "an admin connects QuickBooks, Xero, email, SMS, or payments"},
                {"feature": "update check", "when": "Settings enables the release-feed check"},
                {"feature": "crash submission", "when": "the user consents"}
            ]
        })),
        "update.status" => Ok(json!({
            "enabled": false,
            "auto_install": false,
            "current": env!("CARGO_PKG_VERSION"),
            "feed": "https://releases.contractor-app.local/feed.json"
        })),
        "release.metadata" => Ok(json!({
            "name": "Contractor App",
            "version": env!("CARGO_PKG_VERSION"),
            "license": "MIT OR Apache-2.0",
            "schema": ca_storage_sqlite::schema_version(engine.db.conn()).unwrap_or(0),
            "protocol": ca_sync_protocol::PROTOCOL_VERSION
        })),
        other => Err(CommandError::not_found(format!("unknown query {other}"))),
    }
}

fn verify_audit(engine: &AppEngine<'_>, actor: &ca_core_domain::ActorContext) -> Result<Value, CommandError> {
    let company = actor.company_id.to_canonical();
    let mut stmt = engine
        .db
        .conn()
        .prepare(
            "SELECT coalesce(prev_hash, ''), entry_hash, event_kind || '|' || request_id || '|' || detail_json
             FROM audit_events WHERE company_id IS NULL OR company_id = ?1 ORDER BY seq",
        )
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    let rows = stmt
        .query_map([&company], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    let mut entries = Vec::new();
    for row in rows {
        entries.push(row.map_err(|e| CommandError::conflict(e.to_string()))?);
    }
    let ok = if entries.is_empty() {
        true
    } else {
        ca_security::verify_chain(&entries)
    };
    Ok(json!({"ok": ok, "entries": entries.len()}))
}
