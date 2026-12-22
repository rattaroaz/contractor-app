//! Apply pulled changes to a local SQLite replica without writing the outbox.

use ca_storage_core::HLC_DRIFT_LIMIT_MS;
use ca_sync_protocol::{Change, ChangeOp, MergeOutcome, Replica};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

/// Result of applying a pulled batch.
#[derive(Clone, Debug, Default)]
pub struct ApplyReport {
    /// Applied changes.
    pub applied: usize,
    /// Parked orphans.
    pub parked: usize,
    /// Conflicts recorded.
    pub conflicts: usize,
    /// Clock-ahead rejections.
    pub clock_ahead: usize,
}

/// Apply pulled changes in one transaction with deferred foreign keys.
pub fn apply_pulled(conn: &mut Connection, changes: &[Change], now_ms: i64) -> Result<ApplyReport, String> {
    conn.execute_batch("PRAGMA defer_foreign_keys = ON;")
        .map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut report = ApplyReport::default();
    let mut replica = Replica::new();
    for change in changes {
        if clock_ahead(&change.hlc, now_ms) {
            report.clock_ahead += 1;
            continue;
        }
        match apply_one(&tx, change, &mut replica) {
            Ok(ApplyOne::Applied) => report.applied += 1,
            Ok(ApplyOne::Parked) => report.parked += 1,
            Ok(ApplyOne::Conflict) => report.conflicts += 1,
            Ok(ApplyOne::Ignored) => {}
            Err(err) if err.contains("UNIQUE") || err.contains("unique") => {
                write_conflict(&tx, change, "unique_collision", "*", None, None)?;
                report.conflicts += 1;
            }
            Err(err) if err.contains("FOREIGN KEY") => {
                park(&tx, change, "missing_parent")?;
                report.parked += 1;
            }
            Err(err) => return Err(err),
        }
    }
    retry_parked(&tx, &mut report)?;
    recompute_invoice_totals_tx(&tx)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(report)
}

enum ApplyOne {
    Applied,
    Parked,
    Conflict,
    Ignored,
}

fn apply_one(conn: &Connection, change: &Change, replica: &mut Replica) -> Result<ApplyOne, String> {
    if table_missing(conn, &change.table)? {
        return Ok(ApplyOne::Ignored);
    }
    let current = load_row(conn, &change.table, &change.row_id)?;
    if current.is_none() && change.op != ChangeOp::Insert && change.op != ChangeOp::Update {
        park(conn, change, "missing_row")?;
        return Ok(ApplyOne::Parked);
    }
    if current.is_none() {
        insert_row(conn, change)?;
        write_versions(conn, change)?;
        append_remote_log(conn, change)?;
        replica.apply(change);
        return Ok(ApplyOne::Applied);
    }
    let outcome = replica.apply(change);
    match outcome {
        MergeOutcome::Conflict { reason, column } => {
            write_conflict(
                conn,
                change,
                &reason,
                &column,
                current
                    .as_ref()
                    .and_then(|row| row.get(&column))
                    .map(ToString::to_string),
                change.fields.get(&column).map(ToString::to_string),
            )?;
            Ok(ApplyOne::Conflict)
        }
        MergeOutcome::Ignored => Ok(ApplyOne::Ignored),
        MergeOutcome::Applied => {
            update_row(conn, change)?;
            write_versions(conn, change)?;
            append_remote_log(conn, change)?;
            Ok(ApplyOne::Applied)
        }
    }
}

fn insert_row(conn: &Connection, change: &Change) -> Result<(), String> {
    let mut columns = vec!["id".to_string()];
    let mut values: Vec<Value> = vec![Value::String(change.row_id.clone())];
    if change.table != "companies" && change.table != "devices" {
        columns.push("company_id".into());
        values.push(Value::String(change.company_id.clone()));
    }
    for (column, value) in &change.fields {
        if column == "id" || columns.iter().any(|c| c == column) {
            continue;
        }
        columns.push(column.clone());
        values.push(value.clone());
    }
    ensure_sync_columns(conn, &change.table, &mut columns, &mut values, change)?;
    let placeholders = (1..=columns.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        sanitize(&change.table)?,
        columns.join(", "),
        placeholders
    );
    let params: Vec<Box<dyn rusqlite::types::ToSql>> = values.iter().map(sql_value).collect();
    let refs: Vec<&dyn rusqlite::types::ToSql> = params.iter().map(|v| v.as_ref()).collect();
    conn.execute(&sql, refs.as_slice()).map_err(|e| e.to_string())?;
    Ok(())
}

fn update_row(conn: &Connection, change: &Change) -> Result<(), String> {
    if change.op == ChangeOp::SoftDelete {
        conn.execute(
            &format!(
                "UPDATE {} SET deleted_at = ?1, hlc_ts = ?2, device_id = ?3, row_version = row_version + 1 WHERE id = ?4",
                sanitize(&change.table)?
            ),
            params![
                change.fields.get("deleted_at").and_then(Value::as_str).unwrap_or(&change.hlc),
                change.hlc,
                change.device_id,
                change.row_id
            ],
        )
        .map_err(|e| e.to_string())?;
        return Ok(());
    }
    if change.op == ChangeOp::Restore {
        conn.execute(
            &format!(
                "UPDATE {} SET deleted_at = NULL, hlc_ts = ?1, device_id = ?2, row_version = row_version + 1 WHERE id = ?3",
                sanitize(&change.table)?
            ),
            params![change.hlc, change.device_id, change.row_id],
        )
        .map_err(|e| e.to_string())?;
    }
    for (column, value) in &change.fields {
        if matches!(column.as_str(), "id" | "company_id") || ca_sync_protocol::is_derived_financial(column) {
            continue;
        }
        if !column_exists(conn, &change.table, column)? {
            continue;
        }
        let sql = format!(
            "UPDATE {} SET {} = ?1, hlc_ts = ?2, device_id = ?3, row_version = row_version + 1 WHERE id = ?4",
            sanitize(&change.table)?,
            sanitize(column)?
        );
        let boxed = sql_value(value);
        conn.execute(
            &sql,
            params![boxed.as_ref(), change.hlc, change.device_id, change.row_id],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn ensure_sync_columns(
    conn: &Connection,
    table: &str,
    columns: &mut Vec<String>,
    values: &mut Vec<Value>,
    change: &Change,
) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    for (column, value) in [
        ("device_id", Value::String(change.device_id.clone())),
        ("hlc_ts", Value::String(change.hlc.clone())),
        ("row_version", Value::from(1)),
        ("created_at", Value::String(now.clone())),
        ("updated_at", Value::String(now)),
        ("actor_type", Value::String("human".into())),
        ("actor_id", Value::String(change.device_id.clone())),
        ("approval_status", Value::String("approved".into())),
    ] {
        if column_exists(conn, table, column)? && !columns.iter().any(|c| c == column) {
            columns.push(column.into());
            values.push(value);
        }
    }
    Ok(())
}

fn write_versions(conn: &Connection, change: &Change) -> Result<(), String> {
    for column in change.fields.keys() {
        conn.execute(
            "INSERT INTO row_field_versions (company_id, table_name, row_id, column_name, hlc_ts, device_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(company_id, table_name, row_id, column_name)
             DO UPDATE SET hlc_ts = excluded.hlc_ts, device_id = excluded.device_id
             WHERE excluded.hlc_ts > row_field_versions.hlc_ts
                OR (excluded.hlc_ts = row_field_versions.hlc_ts AND excluded.device_id > row_field_versions.device_id)",
            params![
                change.company_id,
                change.table,
                change.row_id,
                column,
                change.hlc,
                change.device_id
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn append_remote_log(conn: &Connection, change: &Change) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    for (column, value) in &change.fields {
        conn.execute(
            "INSERT INTO change_log (company_id, table_name, row_id, column_name, old_value, new_value, hlc_ts, device_id, user_id, changed_at, actor_type, actor_id, origin)
             VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, ?7, ?8, ?9, 'human', ?10, 'remote')",
            params![
                change.company_id,
                change.table,
                change.row_id,
                column,
                value.to_string(),
                change.hlc,
                change.device_id,
                change.actor_user_id,
                now,
                change.actor_user_id.clone().unwrap_or_else(|| change.device_id.clone())
            ],
        )
        .ok();
    }
    Ok(())
}

fn write_conflict(
    conn: &Connection,
    change: &Change,
    reason: &str,
    column: &str,
    local: Option<String>,
    remote: Option<String>,
) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    conn.execute(
        "INSERT INTO sync_conflicts (id, company_id, table_name, row_id, column_name, local_value, remote_value, local_hlc, remote_hlc, reason, status, created_at, device_id, hlc_ts, actor_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'open', ?11, ?12, ?9, ?13)",
        params![
            uuid::Uuid::now_v7().to_string(),
            change.company_id,
            change.table,
            change.row_id,
            column,
            local,
            remote,
            "",
            change.hlc,
            reason,
            now,
            change.device_id,
            change.actor_user_id
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn park(conn: &Connection, change: &Change, reason: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    conn.execute(
        "INSERT INTO parked_deltas (id, company_id, change_id, table_name, row_id, payload_json, reason, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            uuid::Uuid::now_v7().to_string(),
            change.company_id,
            change.change_id,
            change.table,
            change.row_id,
            serde_json::to_string(&change.fields).unwrap_or_else(|_| "{}".into()),
            reason,
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn retry_parked(conn: &Connection, report: &mut ApplyReport) -> Result<(), String> {
    let mut stmt = conn
        .prepare("SELECT id, company_id, change_id, table_name, row_id, payload_json FROM parked_deltas")
        .map_err(|e| e.to_string())?;
    let rows: Vec<(String, String, String, String, String, String)> = stmt
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    drop(stmt);
    for (id, company, change_id, table, row_id, payload) in rows {
        let fields = serde_json::from_str(&payload).unwrap_or_default();
        let change = Change::new(
            change_id,
            table,
            row_id,
            ChangeOp::Insert,
            fields,
            "0000000000000-00000-018f3c2a-7b1e-7c3d-8a4b-0123456789ab",
            "018f3c2a-7b1e-7c3d-8a4b-0123456789ab",
            company,
        );
        let mut replica = Replica::new();
        if apply_one(conn, &change, &mut replica).is_ok() {
            conn.execute("DELETE FROM parked_deltas WHERE id = ?1", [&id])
                .map_err(|e| e.to_string())?;
            report.applied += 1;
            report.parked = report.parked.saturating_sub(1);
        }
    }
    Ok(())
}

/// Recompute invoice derived totals from payment allocations.
pub fn recompute_invoice_totals(conn: &Connection) -> Result<(), String> {
    recompute_invoice_totals_tx(conn)
}

fn recompute_invoice_totals_tx(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "UPDATE invoices SET
            amount_paid_minor = coalesce((SELECT sum(amount_minor) FROM payment_allocations WHERE invoice_id = invoices.id AND deleted_at IS NULL), 0),
            balance_minor = total_minor - coalesce((SELECT sum(amount_minor) FROM payment_allocations WHERE invoice_id = invoices.id AND deleted_at IS NULL), 0)
         WHERE deleted_at IS NULL;",
    )
    .ok();
    conn.execute_batch(
        "UPDATE jobs SET contract_value_minor = coalesce(original_contract_value_minor, contract_value_minor, 0)
            + coalesce((SELECT sum(amount_minor) FROM change_orders WHERE job_id = jobs.id AND deleted_at IS NULL AND approval_status = 'approved'), 0)
         WHERE deleted_at IS NULL;",
    )
    .ok();
    Ok(())
}

/// List synced table names that exist in this database.
pub fn snapshot_tables(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(|e| e.to_string())?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .filter(|name| {
            !matches!(
                name.as_str(),
                "schema_migrations"
                    | "sync_outbox"
                    | "app_meta"
                    | "server_changes"
                    | "row_field_versions"
                    | "integration_secrets"
                    | "portal_sessions"
            )
        })
        .collect();
    Ok(names)
}

fn load_row(conn: &Connection, table: &str, id: &str) -> Result<Option<BTreeMap<String, Value>>, String> {
    if !column_exists(conn, table, "id")? {
        return Ok(None);
    }
    let sql = format!("SELECT * FROM {} WHERE id = ?1", sanitize(table)?);
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
    let row = stmt
        .query_row([id], |r| {
            let mut map = BTreeMap::new();
            for (i, name) in names.iter().enumerate() {
                let value = match r.get_ref(i)? {
                    rusqlite::types::ValueRef::Null => Value::Null,
                    rusqlite::types::ValueRef::Integer(v) => Value::from(v),
                    rusqlite::types::ValueRef::Real(v) => Value::from(v),
                    rusqlite::types::ValueRef::Text(v) => Value::String(String::from_utf8_lossy(v).into_owned()),
                    rusqlite::types::ValueRef::Blob(v) => Value::String(hex::encode(v)),
                };
                map.insert(name.clone(), value);
            }
            Ok(map)
        })
        .optional()
        .map_err(|e| e.to_string())?;
    Ok(row)
}

fn table_missing(conn: &Connection, table: &str) -> Result<bool, String> {
    let count: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    Ok(count == 0)
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({})", sanitize(table)?))
        .map_err(|e| e.to_string())?;
    let names: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    Ok(names.iter().any(|name| name == column))
}

fn clock_ahead(hlc: &str, now_ms: i64) -> bool {
    ca_storage_core::Hlc::parse(hlc)
        .map(|parsed| parsed.physical_ms() > now_ms + HLC_DRIFT_LIMIT_MS)
        .unwrap_or(false)
}

fn sanitize(name: &str) -> Result<&str, String> {
    if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Ok(name)
    } else {
        Err(format!("invalid identifier {name}"))
    }
}

fn sql_value(value: &Value) -> Box<dyn rusqlite::types::ToSql> {
    match value {
        Value::Null => Box::new(rusqlite::types::Null),
        Value::Bool(flag) => Box::new(if *flag { 1 } else { 0 }),
        Value::Number(number) => {
            if let Some(int) = number.as_i64() {
                Box::new(int)
            } else {
                Box::new(number.as_f64().unwrap_or(0.0))
            }
        }
        Value::String(text) => Box::new(text.clone()),
        other => Box::new(other.to_string()),
    }
}

use std::collections::BTreeMap;
