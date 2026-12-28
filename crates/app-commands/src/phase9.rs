//! Phase 9 sync commands and queries for the standalone desktop.

use ca_storage_sqlite::SqliteUnitOfWork;
use serde_json::{Value, json};

use crate::bus::FieldChange;
use crate::{AppEngine, CommandError};

/// Apply a Phase 9 command.
pub fn apply(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "sync.test_connection"
        | "sync.sign_in"
        | "sync.now"
        | "sync.migrate"
        | "sync.disconnect"
        | "sync.set_offline" => Ok(vec![FieldChange {
            table: "sync_state".into(),
            row_id: name.into(),
            column: "last_sync_at".into(),
            before: None,
            after: input.get("server_url").and_then(|v| v.as_str()).map(ToOwned::to_owned),
        }]),
        "sync.conflict_resolve" => resolve_conflict(uow, input),
        "sync.clock_accept" | "sync.clock_rebase" => Ok(vec![FieldChange {
            table: "clock_overrides".into(),
            row_id: input.get("change_id").and_then(|v| v.as_str()).unwrap_or("").into(),
            column: "action".into(),
            before: None,
            after: Some(name.into()),
        }]),
        "audit.export_csv" => Ok(vec![FieldChange {
            table: "change_log".into(),
            row_id: "export".into(),
            column: "csv".into(),
            before: None,
            after: Some("exported".into()),
        }]),
        "admin.purge_tombstones" => purge_tombstones(uow, input),
        "admin.retain_outbox" => retain_outbox(uow, input),
        other => crate::phase10::apply(uow, other, input),
    }
}

/// Phase 9 queries.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let company = actor.company_id.to_canonical();
    let conn = engine.db.conn();
    match name {
        "sync.status" => {
            let pending = ca_sync_client::pending_count(conn, &company).unwrap_or(0);
            let conflicts: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sync_conflicts WHERE company_id = ?1 AND ifnull(status, 'open') = 'open' AND resolved_at IS NULL",
                    [&company],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let mode: String = conn
                .query_row("SELECT value FROM app_meta WHERE key = 'sync_mode'", [], |r| r.get(0))
                .unwrap_or_else(|_| "standalone".into());
            let last: String = conn
                .query_row("SELECT value FROM app_meta WHERE key = 'last_sync_at'", [], |r| {
                    r.get(0)
                })
                .unwrap_or_else(|_| "never".into());
            let blocked: i64 = conn
                .query_row(
                    "SELECT value FROM app_meta WHERE key = 'clock_ahead_blocked'",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            Ok(json!({
                "mode": mode,
                "pending": pending,
                "conflicts": conflicts,
                "last_sync": last,
                "blocked": blocked,
                "label": status_label(&mode, pending, conflicts, &last, blocked)
            }))
        }
        "sync.conflicts" => {
            let mut stmt = conn
                .prepare(
                    "SELECT id, table_name, row_id, column_name, local_value, remote_value, local_hlc, remote_hlc, reason, status
                     FROM sync_conflicts WHERE company_id = ?1 ORDER BY created_at",
                )
                .map_err(conflict)?;
            let rows = stmt
                .query_map([&company], |r| {
                    Ok(json!({
                        "id": r.get::<_, String>(0)?,
                        "table_name": r.get::<_, String>(1)?,
                        "row_id": r.get::<_, String>(2)?,
                        "column_name": r.get::<_, String>(3)?,
                        "local_value": r.get::<_, Option<String>>(4)?,
                        "remote_value": r.get::<_, Option<String>>(5)?,
                        "local_hlc": r.get::<_, String>(6)?,
                        "remote_hlc": r.get::<_, String>(7)?,
                        "reason": r.get::<_, String>(8)?,
                        "status": r.get::<_, Option<String>>(9)?.unwrap_or_else(|| "open".into()),
                    }))
                })
                .map_err(conflict)?
                .filter_map(|r| r.ok())
                .collect::<Vec<_>>();
            Ok(Value::Array(rows))
        }
        "sync.connection" => {
            let url: String = conn
                .query_row("SELECT value FROM app_meta WHERE key = 'server_url'", [], |r| r.get(0))
                .unwrap_or_default();
            Ok(json!({"server_url": url}))
        }
        other => crate::phase10::run_query(engine, actor, other, input),
    }
}

fn purge_tombstones(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type != ca_core_domain::ActorType::Human {
        return Err(CommandError::forbidden("human admin required"));
    }
    let retain_before = input
        .get("retain_before")
        .and_then(|v| v.as_str())
        .unwrap_or("1970-01-01T00:00:00.000Z");
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let report = ca_storage_sqlite::purge_tombstones(
        uow.tx(),
        &uow.actor().company_id.to_canonical(),
        retain_before,
        &uow.actor().actor_id.to_canonical(),
        &now,
    )
    .map_err(conflict)?;
    Ok(vec![FieldChange {
        table: "tombstones".into(),
        row_id: "purge".into(),
        column: "deleted".into(),
        before: None,
        after: Some(report["deleted"].to_string()),
    }])
}

fn retain_outbox(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type != ca_core_domain::ActorType::Human {
        return Err(CommandError::forbidden("human admin required"));
    }
    let keep_after = input
        .get("keep_after")
        .and_then(|v| v.as_str())
        .unwrap_or("1970-01-01T00:00:00.000Z");
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let report = ca_storage_sqlite::retain_standalone_outbox(
        uow.tx(),
        &uow.actor().company_id.to_canonical(),
        keep_after,
        &uow.actor().actor_id.to_canonical(),
        &now,
    )
    .map_err(conflict)?;
    Ok(vec![FieldChange {
        table: "sync_outbox".into(),
        row_id: "retain".into(),
        column: "pruned".into(),
        before: None,
        after: Some(report["pruned"].to_string()),
    }])
}

fn resolve_conflict(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = input.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let choice = input.get("choice").and_then(|v| v.as_str()).unwrap_or("local");
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    uow.tx()
        .execute(
            "UPDATE sync_conflicts SET status = 'resolved', resolution = ?1, resolved_by = ?2, resolved_at = ?3 WHERE id = ?4",
            (choice, uow.actor().actor_id.to_canonical(), now, id),
        )
        .map_err(conflict)?;
    Ok(vec![FieldChange {
        table: "sync_conflicts".into(),
        row_id: id.into(),
        column: "status".into(),
        before: Some("open".into()),
        after: Some("resolved".into()),
    }])
}

fn status_label(mode: &str, pending: i64, conflicts: i64, last: &str, blocked: i64) -> String {
    if blocked > 0 {
        format!("Error ({blocked} blocked): clock_ahead")
    } else if conflicts > 0 {
        format!("Conflicts ({conflicts})")
    } else if mode == "offline" {
        format!("Offline ({pending} pending)")
    } else if mode == "connected" {
        format!("Connected ({last})")
    } else if mode == "syncing" {
        "Syncing".into()
    } else {
        "Standalone".into()
    }
}

fn conflict(err: impl ToString) -> CommandError {
    CommandError::conflict(err.to_string())
}
