//! Server push, pull, device registration, clock recovery, and migration endpoints.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use ca_storage_core::HLC_DRIFT_LIMIT_MS;
use ca_sync_protocol::{
    Change, ChangeOp, NegotiateRequest, NegotiateResponse, PROTOCOL_VERSION, PullResponse, PulledChange, PushRequest,
    PushResponse, PushResult,
};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

use crate::error::ApiError;
use crate::http::{request_id, require_user};
use crate::state::{AppState, Backend};

const MAX_BATCH: usize = 500;

/// Negotiate protocol version and register the device.
pub async fn negotiate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<NegotiateRequest>,
) -> Result<Json<NegotiateResponse>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    if body.protocol_version != PROTOCOL_VERSION {
        return Ok(Json(NegotiateResponse {
            protocol_version: PROTOCOL_VERSION,
            server_version: env!("CARGO_PKG_VERSION").into(),
            update_required: true,
        }));
    }
    with_sqlite(&state, &request_id, |db| {
        let now = now();
        db.conn()
            .execute(
                "INSERT INTO devices (id, label, platform, created_at, last_seen_at) VALUES (?1, ?2, 'desktop', ?3, ?3)
                 ON CONFLICT(id) DO UPDATE SET last_seen_at = excluded.last_seen_at, label = excluded.label",
                params![body.device_id, body.device_name, now],
            )
            .map_err(|e| e.to_string())?;
        db.conn()
            .execute(
                "INSERT INTO device_cursors (device_id, company_id, acked_server_seq, updated_at)
                 VALUES (?1, ?2, 0, ?3)
                 ON CONFLICT(device_id) DO UPDATE SET updated_at = excluded.updated_at",
                params![body.device_id, user.1, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    })?;
    Ok(Json(NegotiateResponse {
        protocol_version: PROTOCOL_VERSION,
        server_version: env!("CARGO_PKG_VERSION").into(),
        update_required: false,
    }))
}

/// Apply a push batch idempotently.
pub async fn push(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<PushRequest>,
) -> Result<Json<PushResponse>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    if body.protocol_version != PROTOCOL_VERSION {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "update_required",
            "update required",
            request_id,
        ));
    }
    if body.changes.len() > MAX_BATCH {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "payload_too_large",
            "batch exceeds 500 changes",
            request_id,
        ));
    }
    if body.company_id != user.1 {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "company mismatch",
            request_id,
        ));
    }
    let response = match backend_kind(&state) {
        BackendKind::Sqlite => sqlite_push(&state, &user, &body, &request_id)?,
        BackendKind::Postgres => pg_push(&state, &user, &body, &request_id).await?,
    };
    let _ = state
        .events
        .send(json!({"type":"changes","server_seq": response.server_seq}).to_string());
    tracing::info!(count = body.changes.len(), device = %body.device_id, "sync push");
    Ok(Json(response))
}

#[derive(Deserialize)]
pub struct PullQuery {
    cursor: Option<i64>,
    limit: Option<i64>,
    device_id: Option<String>,
}

/// Pull changes after a cursor.
pub async fn pull(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<PullQuery>,
) -> Result<Json<PullResponse>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    let cursor = query.cursor.unwrap_or(0);
    let limit = query.limit.unwrap_or(200).clamp(1, 500);
    let device_id = query.device_id.unwrap_or_default();
    let page = match backend_kind(&state) {
        BackendKind::Sqlite => sqlite_pull(&state, &user, cursor, limit, &device_id, &request_id)?,
        BackendKind::Postgres => pg_pull(&state, &user, cursor, limit, &device_id, &request_id).await?,
    };
    tracing::info!(cursor, count = page.changes.len(), "sync pull");
    Ok(Json(page))
}

#[derive(Deserialize)]
pub struct ClockBody {
    change_id: String,
    device_id: String,
    action: String,
}

/// Admin accept or rebase for clock_ahead rejections.
pub async fn clock_recover(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<ClockBody>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    if body.action != "accept" && body.action != "rebase" {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "clock",
            "action must be accept or rebase",
            request_id,
        ));
    }
    with_sqlite(&state, &request_id, |db| {
        db.conn()
            .execute(
                "INSERT INTO clock_overrides (id, company_id, device_id, change_id, action, actor_user_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    uuid::Uuid::now_v7().to_string(),
                    user.1,
                    body.device_id,
                    body.change_id,
                    body.action,
                    user.0,
                    now()
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    })?;
    Ok(Json(json!({"ok": true, "action": body.action})))
}

/// Server metrics snapshot.
pub async fn metrics(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    let rows = with_sqlite(&state, &request_id, |db| {
        let mut stmt = db
            .conn()
            .prepare("SELECT device_id, pushes, pulls, conflicts, rejected, last_server_seq FROM sync_metrics WHERE company_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([&user.1], |r| {
                Ok(json!({
                    "device_id": r.get::<_, String>(0)?,
                    "pushes": r.get::<_, i64>(1)?,
                    "pulls": r.get::<_, i64>(2)?,
                    "conflicts": r.get::<_, i64>(3)?,
                    "rejected": r.get::<_, i64>(4)?,
                    "last_server_seq": r.get::<_, i64>(5)?,
                }))
            })
            .map_err(|e| e.to_string())?
            .filter_map(|r| r.ok())
            .collect::<Vec<_>>();
        Ok(rows)
    })?;
    Ok(Json(json!({"devices": rows})))
}

#[derive(Deserialize)]
pub struct MigrateBody {
    tables: BTreeMap<String, Vec<Value>>,
    resume_from: Option<String>,
}

/// Initial upload from a standalone desktop.
pub async fn migrate_upload(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<MigrateBody>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    let imported = with_sqlite(&state, &request_id, |db| {
        ca_sync_client::import_rows(db.conn(), &body.tables).map_err(|e| e.to_string())
    })?;
    let _ = body.resume_from;
    Ok(Json(json!({"imported": imported, "company_id": user.1})))
}

/// Compare checksums after migration.
pub async fn migrate_verify(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    let report = with_sqlite(&state, &request_id, |db| {
        ca_sync_client::checksum_tables(db.conn(), &user.1).map_err(|e| e.to_string())
    })?;
    Ok(Json(report))
}

enum BackendKind {
    Sqlite,
    Postgres,
}

fn backend_kind(state: &AppState) -> BackendKind {
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Sqlite { .. } => BackendKind::Sqlite,
        Backend::Postgres { .. } => BackendKind::Postgres,
    }
}

fn sqlite_push(
    state: &AppState,
    user: &(String, String, String),
    body: &PushRequest,
    request_id: &str,
) -> Result<PushResponse, ApiError> {
    with_sqlite(state, request_id, |db| {
        let conn = db.conn();
        conn.execute_batch("BEGIN IMMEDIATE; PRAGMA defer_foreign_keys = ON;")
            .map_err(|e| e.to_string())?;
        let mut results = Vec::new();
        let mut last_seq = 0i64;
        let now_ms = chrono::Utc::now().timestamp_millis();
        for change in &body.changes {
            match apply_sqlite_change(conn, user, change, now_ms) {
                Ok(result) => {
                    if let Some(seq) = result.server_seq {
                        last_seq = seq;
                    }
                    results.push(result);
                }
                Err(err) => {
                    let _ = conn.execute_batch("ROLLBACK;");
                    return Err(err);
                }
            }
        }
        bump_metrics(conn, &user.1, &body.device_id, results.len() as i64, 0, last_seq)?;
        conn.execute_batch("COMMIT;").map_err(|e| e.to_string())?;
        Ok(PushResponse {
            results,
            server_seq: last_seq,
        })
    })
}

fn apply_sqlite_change(
    conn: &rusqlite::Connection,
    user: &(String, String, String),
    change: &Change,
    now_ms: i64,
) -> Result<PushResult, String> {
    if let Some(seq) = existing_seq(conn, &change.change_id)? {
        return Ok(PushResult {
            change_id: change.change_id.clone(),
            status: "accepted".into(),
            reason: Some("idempotent".into()),
            authoritative: None,
            server_seq: Some(seq),
        });
    }
    if clock_ahead(&change.hlc, now_ms) && !clock_accepted(conn, &change.change_id)? {
        bump_reject(conn, &user.1, &change.device_id)?;
        return Ok(PushResult {
            change_id: change.change_id.clone(),
            status: "rejected".into(),
            reason: Some("clock_ahead".into()),
            authoritative: None,
            server_seq: None,
        });
    }
    if hidden_financial_write(user, change) {
        return Ok(PushResult {
            change_id: change.change_id.clone(),
            status: "rejected".into(),
            reason: Some("forbidden".into()),
            authoritative: None,
            server_seq: None,
        });
    }
    let mut replica = ca_sync_protocol::Replica::new();
    if let Some(row) = load_row(conn, &change.table, &change.row_id)? {
        let mut fields = std::collections::BTreeMap::new();
        if let Some(map) = row.as_object() {
            for (k, v) in map {
                fields.insert(k.clone(), v.clone());
            }
        }
        let seed = Change::new(
            format!("seed-{}", change.row_id),
            &change.table,
            &change.row_id,
            ChangeOp::Insert,
            fields,
            row.get("hlc_ts").and_then(Value::as_str).unwrap_or("0"),
            row.get("device_id").and_then(Value::as_str).unwrap_or(""),
            &change.company_id,
        );
        replica.apply(&seed);
    }
    let outcome = replica.apply(change);
    match outcome {
        ca_sync_protocol::MergeOutcome::Conflict { reason, column } => {
            write_conflict(conn, change, &reason, &column)?;
            Ok(PushResult {
                change_id: change.change_id.clone(),
                status: "conflict".into(),
                reason: Some(reason),
                authoritative: load_row(conn, &change.table, &change.row_id)?,
                server_seq: None,
            })
        }
        _ => {
            if let Err(err) = persist_row(conn, change) {
                if err.contains("UNIQUE") {
                    write_conflict(conn, change, "unique_collision", "*")?;
                    return Ok(PushResult {
                        change_id: change.change_id.clone(),
                        status: "conflict".into(),
                        reason: Some("unique_collision".into()),
                        authoritative: None,
                        server_seq: None,
                    });
                }
                return Err(err);
            }
            let seq = insert_server_change(conn, change)?;
            Ok(PushResult {
                change_id: change.change_id.clone(),
                status: "accepted".into(),
                reason: None,
                authoritative: load_row(conn, &change.table, &change.row_id)?,
                server_seq: Some(seq),
            })
        }
    }
}

fn persist_row(conn: &rusqlite::Connection, change: &Change) -> Result<(), String> {
    let exists = load_row(conn, &change.table, &change.row_id)?.is_some();
    if !exists {
        let mut tables = std::collections::BTreeMap::new();
        let mut row = serde_json::Map::new();
        row.insert("id".into(), json!(change.row_id));
        if change.table != "companies" {
            row.insert("company_id".into(), json!(change.company_id));
        }
        for (k, v) in &change.fields {
            row.insert(k.clone(), v.clone());
        }
        tables.insert(change.table.clone(), vec![Value::Object(row)]);
        ca_sync_client::import_rows(conn, &tables)?;
        return Ok(());
    }
    for (column, value) in &change.fields {
        if ca_sync_protocol::is_derived_financial(column) {
            continue;
        }
        let sql = format!(
            "UPDATE {} SET {} = ?1, hlc_ts = ?2, device_id = ?3 WHERE id = ?4",
            change.table, column
        );
        let text = match value {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            other => Some(other.to_string()),
        };
        conn.execute(&sql, params![text, change.hlc, change.device_id, change.row_id])
            .map_err(|e| e.to_string())?;
    }
    if change.op == ChangeOp::SoftDelete {
        conn.execute(
            &format!("UPDATE {} SET deleted_at = ?1 WHERE id = ?2", change.table),
            params![now(), change.row_id],
        )
        .map_err(|e| e.to_string())?;
    }
    if change.op == ChangeOp::Restore {
        conn.execute(
            &format!("UPDATE {} SET deleted_at = NULL WHERE id = ?1", change.table),
            [&change.row_id],
        )
        .map_err(|e| e.to_string())?;
    }
    ca_sync_client::recompute_invoice_totals(conn)?;
    Ok(())
}

fn sqlite_pull(
    state: &AppState,
    user: &(String, String, String),
    cursor: i64,
    limit: i64,
    device_id: &str,
    request_id: &str,
) -> Result<PullResponse, ApiError> {
    with_sqlite(state, request_id, |db| {
        let conn = db.conn();
        if behind_watermark(conn, &user.1, cursor)? {
            return Ok(PullResponse {
                changes: Vec::new(),
                next_cursor: cursor,
                has_more: false,
                resync_required: true,
            });
        }
        let mut stmt = conn
            .prepare(
                "SELECT server_seq, change_id, table_name, row_id, op, fields_json, hlc_ts, device_id, actor_user_id, company_id
                 FROM server_changes WHERE company_id = ?1 AND server_seq > ?2 ORDER BY server_seq LIMIT ?3",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![user.1, cursor, limit + 1], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, Option<String>>(8)?,
                    r.get::<_, String>(9)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut changes = Vec::new();
        for row in rows {
            let (seq, change_id, table, row_id, op, fields, hlc, device, actor, company) =
                row.map_err(|e| e.to_string())?;
            let mut field_map: ca_sync_protocol::FieldMap = serde_json::from_str(&fields).unwrap_or_default();
            omit_hidden_fields(user, &table, &mut field_map);
            changes.push(PulledChange {
                server_seq: seq,
                change: Change {
                    change_id,
                    table,
                    row_id,
                    op: ChangeOp::parse(&op).unwrap_or(ChangeOp::Update),
                    fields: field_map,
                    base_row_version: None,
                    hlc,
                    device_id: device,
                    company_id: company,
                    actor_user_id: actor,
                },
            });
        }
        let has_more = changes.len() as i64 > limit;
        if has_more {
            changes.pop();
        }
        let next = changes.last().map(|c| c.server_seq).unwrap_or(cursor);
        if !device_id.is_empty() {
            conn.execute(
                "INSERT INTO device_cursors (device_id, company_id, acked_server_seq, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(device_id) DO UPDATE SET acked_server_seq = excluded.acked_server_seq, updated_at = excluded.updated_at",
                params![device_id, user.1, next, now()],
            )
            .ok();
        }
        bump_metrics(conn, &user.1, device_id, 0, 1, next)?;
        Ok(PullResponse {
            changes,
            next_cursor: next,
            has_more,
            resync_required: false,
        })
    })
}

async fn pg_push(
    state: &AppState,
    user: &(String, String, String),
    body: &PushRequest,
    request_id: &str,
) -> Result<PushResponse, ApiError> {
    let pool = pg_pool(state, request_id)?;
    let mut results = Vec::new();
    let mut last = 0i64;
    for change in &body.changes {
        let existing: Option<i64> =
            sqlx::query_scalar("SELECT server_seq FROM server_changes WHERE change_id = $1::uuid")
                .bind(&change.change_id)
                .fetch_optional(&pool)
                .await
                .unwrap_or(None);
        if let Some(seq) = existing {
            results.push(PushResult {
                change_id: change.change_id.clone(),
                status: "accepted".into(),
                reason: Some("idempotent".into()),
                authoritative: None,
                server_seq: Some(seq),
            });
            last = seq;
            continue;
        }
        sqlx::query(
            "INSERT INTO server_changes (company_id, change_id, table_name, row_id, op, fields_json, hlc_ts, device_id, actor_user_id, received_at)
             VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9, now())",
        )
        .bind(&change.company_id)
        .bind(&change.change_id)
        .bind(&change.table)
        .bind(&change.row_id)
        .bind(change.op.as_str())
        .bind(serde_json::to_value(&change.fields).unwrap_or(json!({})))
        .bind(&change.hlc)
        .bind(&change.device_id)
        .bind(&change.actor_user_id)
        .execute(&pool)
        .await
        .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "sync", e.to_string(), request_id))?;
        let seq: i64 = sqlx::query_scalar("SELECT server_seq FROM server_changes WHERE change_id = $1::uuid")
            .bind(&change.change_id)
            .fetch_one(&pool)
            .await
            .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "sync", e.to_string(), request_id))?;
        last = seq;
        results.push(PushResult {
            change_id: change.change_id.clone(),
            status: "accepted".into(),
            reason: None,
            authoritative: None,
            server_seq: Some(seq),
        });
    }
    let _ = user;
    Ok(PushResponse {
        results,
        server_seq: last,
    })
}

async fn pg_pull(
    state: &AppState,
    user: &(String, String, String),
    cursor: i64,
    limit: i64,
    device_id: &str,
    request_id: &str,
) -> Result<PullResponse, ApiError> {
    let pool = pg_pool(state, request_id)?;
    type PgChangeRow = (
        i64,
        String,
        String,
        String,
        String,
        Value,
        String,
        String,
        Option<String>,
    );
    let rows: Vec<PgChangeRow> = sqlx::query_as(
        "SELECT server_seq, change_id::text, table_name, row_id, op, fields_json, hlc_ts, device_id, actor_user_id
         FROM server_changes WHERE company_id = $1::uuid AND server_seq > $2 ORDER BY server_seq LIMIT $3",
    )
    .bind(&user.1)
    .bind(cursor)
    .bind(limit + 1)
    .fetch_all(&pool)
    .await
    .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "sync", e.to_string(), request_id))?;
    let mut changes = Vec::new();
    for (seq, change_id, table, row_id, op, fields, hlc, device, actor) in rows {
        let mut field_map: ca_sync_protocol::FieldMap = serde_json::from_value(fields).unwrap_or_default();
        omit_hidden_fields(user, &table, &mut field_map);
        changes.push(PulledChange {
            server_seq: seq,
            change: Change {
                change_id,
                table,
                row_id,
                op: ChangeOp::parse(&op).unwrap_or(ChangeOp::Update),
                fields: field_map,
                base_row_version: None,
                hlc,
                device_id: device,
                company_id: user.1.clone(),
                actor_user_id: actor,
            },
        });
    }
    let has_more = changes.len() as i64 > limit;
    if has_more {
        changes.pop();
    }
    let next = changes.last().map(|c| c.server_seq).unwrap_or(cursor);
    let _ = device_id;
    Ok(PullResponse {
        changes,
        next_cursor: next,
        has_more,
        resync_required: false,
    })
}

fn omit_hidden_fields(user: &(String, String, String), table: &str, fields: &mut ca_sync_protocol::FieldMap) {
    if user.2 == "Field Lead" || user.2 == "Crew" || user.2 == "field" {
        for key in ["margin_pct", "pay_rate_minor", "base_rate_minor", "unit_price_minor"] {
            fields.remove(key);
        }
        let _ = table;
    }
}

fn hidden_financial_write(user: &(String, String, String), change: &Change) -> bool {
    (user.2 == "Field Lead" || user.2 == "Crew" || user.2 == "field")
        && change.fields.keys().any(|key| {
            matches!(
                key.as_str(),
                "margin_pct" | "pay_rate_minor" | "base_rate_minor" | "unit_price_minor"
            )
        })
}

fn existing_seq(conn: &rusqlite::Connection, change_id: &str) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT server_seq FROM server_changes WHERE change_id = ?1",
        [change_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}

fn insert_server_change(conn: &rusqlite::Connection, change: &Change) -> Result<i64, String> {
    conn.execute(
        "INSERT INTO server_changes (company_id, change_id, table_name, row_id, op, fields_json, hlc_ts, device_id, actor_user_id, received_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            change.company_id,
            change.change_id,
            change.table,
            change.row_id,
            change.op.as_str(),
            serde_json::to_string(&change.fields).unwrap_or_else(|_| "{}".into()),
            change.hlc,
            change.device_id,
            change.actor_user_id,
            now()
        ],
    )
    .map_err(|e| e.to_string())?;
    conn.query_row(
        "SELECT server_seq FROM server_changes WHERE change_id = ?1",
        [&change.change_id],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

fn load_row(conn: &rusqlite::Connection, table: &str, id: &str) -> Result<Option<Value>, String> {
    let sql = format!("SELECT * FROM {table} WHERE id = ?1");
    let mut stmt = match conn.prepare(&sql) {
        Ok(stmt) => stmt,
        Err(_) => return Ok(None),
    };
    let names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
    stmt.query_row([id], |r| {
        let mut map = serde_json::Map::new();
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
        Ok(Value::Object(map))
    })
    .optional()
    .map_err(|e| e.to_string())
}

fn write_conflict(conn: &rusqlite::Connection, change: &Change, reason: &str, column: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO sync_conflicts (id, company_id, table_name, row_id, column_name, local_hlc, remote_hlc, reason, status, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, '', ?6, ?7, 'open', ?8)",
        params![
            uuid::Uuid::now_v7().to_string(),
            change.company_id,
            change.table,
            change.row_id,
            column,
            change.hlc,
            reason,
            now()
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn clock_ahead(hlc: &str, now_ms: i64) -> bool {
    ca_storage_core::Hlc::parse(hlc)
        .map(|parsed| parsed.physical_ms() > now_ms + HLC_DRIFT_LIMIT_MS)
        .unwrap_or(false)
}

fn clock_accepted(conn: &rusqlite::Connection, change_id: &str) -> Result<bool, String> {
    let count: i64 = conn
        .query_row(
            "SELECT count(*) FROM clock_overrides WHERE change_id = ?1 AND action = 'accept'",
            [change_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok(count > 0)
}

fn behind_watermark(conn: &rusqlite::Connection, company_id: &str, cursor: i64) -> Result<bool, String> {
    let mark: i64 = conn
        .query_row(
            "SELECT server_seq FROM purge_watermarks WHERE company_id = ?1",
            [company_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok(mark > 0 && cursor < mark)
}

fn bump_metrics(
    conn: &rusqlite::Connection,
    company: &str,
    device: &str,
    pushes: i64,
    pulls: i64,
    seq: i64,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO sync_metrics (company_id, device_id, pushes, pulls, conflicts, rejected, last_server_seq, updated_at)
         VALUES (?1, ?2, ?3, ?4, 0, 0, ?5, ?6)
         ON CONFLICT(company_id, device_id) DO UPDATE SET
            pushes = pushes + excluded.pushes,
            pulls = pulls + excluded.pulls,
            last_server_seq = excluded.last_server_seq,
            updated_at = excluded.updated_at",
        params![company, device, pushes, pulls, seq, now()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn bump_reject(conn: &rusqlite::Connection, company: &str, device: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO sync_metrics (company_id, device_id, pushes, pulls, conflicts, rejected, last_server_seq, updated_at)
         VALUES (?1, ?2, 0, 0, 0, 1, 0, ?3)
         ON CONFLICT(company_id, device_id) DO UPDATE SET rejected = rejected + 1, updated_at = excluded.updated_at",
        params![company, device, now()],
    )
    .ok();
    Ok(())
}

fn with_sqlite<T>(
    state: &AppState,
    request_id: &str,
    f: impl FnOnce(&ca_storage_sqlite::Db) -> Result<T, String>,
) -> Result<T, ApiError> {
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Sqlite { db, .. } => f(db).map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "sync", e, request_id)),
        Backend::Postgres { .. } => Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "sync",
            "sqlite helper used on postgres",
            request_id,
        )),
    }
}

fn pg_pool(state: &AppState, request_id: &str) -> Result<sqlx::PgPool, ApiError> {
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Postgres { store } => Ok(store.pool().clone()),
        Backend::Sqlite { .. } => Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "sync",
            "postgres helper used on sqlite",
            request_id,
        )),
    }
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

use std::collections::BTreeMap;
