//! Phase 8 role, user, and audit queries.

use ca_storage_core::StorageError;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::SqliteUnitOfWork;

/// List roles for a company.
pub fn list_roles(conn: &Connection, company_id: &str) -> Result<Vec<Value>, StorageError> {
    query_json(
        conn,
        "SELECT id, name, is_system FROM roles WHERE company_id = ?1 AND deleted_at IS NULL ORDER BY name, id",
        company_id,
    )
}

/// List role permissions.
pub fn list_role_permissions(conn: &Connection, company_id: &str) -> Result<Vec<Value>, StorageError> {
    query_json(
        conn,
        "SELECT r.name AS role_name, p.permission_key FROM role_permissions p JOIN roles r ON r.id = p.role_id WHERE r.company_id = ?1 ORDER BY r.name, p.permission_key",
        company_id,
    )
}

/// List users in a company.
pub fn list_users(conn: &Connection, company_id: &str) -> Result<Vec<Value>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT u.id, u.email_normalized, u.display_name, u.is_active, u.mfa_enabled, r.name
             FROM users u
             JOIN user_company_memberships m ON m.user_id = u.id
             JOIN roles r ON r.id = m.role_id
             WHERE m.company_id = ?1
             ORDER BY u.email_normalized, u.id",
        )
        .map_err(map_sql)?;
    let rows = stmt
        .query_map([company_id], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "email": r.get::<_, String>(1)?,
                "display_name": r.get::<_, String>(2)?,
                "is_active": r.get::<_, i64>(3)? == 1,
                "mfa_enabled": r.get::<_, i64>(4)? == 1,
                "role": r.get::<_, String>(5)?,
            }))
        })
        .map_err(map_sql)?;
    collect(rows)
}

/// List audit events.
pub fn list_audit(conn: &Connection, company_id: &str) -> Result<Vec<Value>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT seq, event_kind, actor_id, subject_table, subject_id, created_at, detail_json
             FROM audit_events WHERE company_id IS NULL OR company_id = ?1 ORDER BY seq",
        )
        .map_err(map_sql)?;
    let rows = stmt
        .query_map([company_id], |r| {
            Ok(json!({
                "seq": r.get::<_, i64>(0)?,
                "event_kind": r.get::<_, String>(1)?,
                "actor_id": r.get::<_, Option<String>>(2)?,
                "subject_table": r.get::<_, Option<String>>(3)?,
                "subject_id": r.get::<_, Option<String>>(4)?,
                "created_at": r.get::<_, String>(5)?,
                "detail_json": r.get::<_, String>(6)?,
            }))
        })
        .map_err(map_sql)?;
    collect(rows)
}

/// List change_log rows.
pub fn list_change_log(conn: &Connection, company_id: &str) -> Result<Vec<Value>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT seq, table_name, row_id, column_name, old_value, new_value, changed_at, actor_id
             FROM change_log WHERE company_id = ?1 ORDER BY seq",
        )
        .map_err(map_sql)?;
    let rows = stmt
        .query_map([company_id], |r| {
            Ok(json!({
                "seq": r.get::<_, i64>(0)?,
                "table_name": r.get::<_, String>(1)?,
                "row_id": r.get::<_, String>(2)?,
                "column_name": r.get::<_, String>(3)?,
                "old_value": r.get::<_, Option<String>>(4)?,
                "new_value": r.get::<_, Option<String>>(5)?,
                "changed_at": r.get::<_, String>(6)?,
                "actor_id": r.get::<_, String>(7)?,
            }))
        })
        .map_err(map_sql)?;
    collect(rows)
}

/// Seed system roles when none exist.
pub fn seed_roles(
    uow: &SqliteUnitOfWork<'_>,
    role_names: &[&str],
    permissions: impl Fn(&str) -> Vec<String>,
) -> Result<(), StorageError> {
    let company = uow.actor().company_id.to_canonical();
    let count: i64 = uow
        .tx()
        .query_row("SELECT count(*) FROM roles WHERE company_id = ?1", [&company], |r| {
            r.get(0)
        })
        .map_err(map_sql)?;
    if count > 0 {
        return Ok(());
    }
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let device = uow.actor().device_id.to_canonical();
    let actor = uow.actor().actor_id.to_canonical();
    for role_name in role_names {
        let role_id = uuid_v7();
        uow.tx()
            .execute(
                "INSERT INTO roles (id, company_id, name, is_system, device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status)
                 VALUES (?1, ?2, ?3, 1, ?4, '0', 1, ?5, ?5, 'system', ?6, 'approved')",
                params![role_id, company, role_name, device, now, actor],
            )
            .map_err(map_sql)?;
        for key in permissions(role_name) {
            uow.tx()
                .execute(
                    "INSERT INTO role_permissions (role_id, permission_key) VALUES (?1, ?2)",
                    params![role_id, key],
                )
                .map_err(map_sql)?;
        }
        if matches!(*role_name, "Field Lead" | "Crew") {
            uow.tx()
                .execute(
                    "INSERT INTO field_permissions (role_id, entity_api_name, field_api_name, access) VALUES (?1, 'jobs', 'margin_pct', 'hidden')",
                    params![role_id],
                )
                .map_err(map_sql)?;
            uow.tx()
                .execute(
                    "INSERT INTO field_permissions (role_id, entity_api_name, field_api_name, access) VALUES (?1, 'employees', 'base_rate_minor', 'hidden')",
                    params![role_id],
                )
                .map_err(map_sql)?;
            uow.tx()
                .execute(
                    "INSERT INTO record_scopes (role_id, entity_api_name, scope_kind) VALUES (?1, 'jobs', 'assigned_jobs')",
                    params![role_id],
                )
                .map_err(map_sql)?;
        }
    }
    Ok(())
}

/// Add a permission key to a role.
pub fn add_permission(uow: &SqliteUnitOfWork<'_>, role_id: &str, key: &str) -> Result<(), StorageError> {
    uow.tx()
        .execute(
            "INSERT OR IGNORE INTO role_permissions (role_id, permission_key) VALUES (?1, ?2)",
            params![role_id, key],
        )
        .map_err(map_sql)?;
    Ok(())
}

/// Invite a local server-style user.
pub fn invite_user(
    uow: &SqliteUnitOfWork<'_>,
    email: &str,
    display_name: &str,
    role_name: &str,
    password_hash: &str,
) -> Result<String, StorageError> {
    let company = uow.actor().company_id.to_canonical();
    let role_id: String = uow
        .tx()
        .query_row(
            "SELECT id FROM roles WHERE company_id = ?1 AND name = ?2 AND deleted_at IS NULL",
            params![company, role_name],
            |r| r.get(0),
        )
        .map_err(|_| StorageError::NotFound)?;
    let user_id = uuid_v7();
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    uow.tx()
        .execute(
            "INSERT INTO users (id, email_normalized, display_name, password_hash, is_active, mfa_enabled, created_at, password_changed_at)
             VALUES (?1, ?2, ?3, ?4, 1, 0, ?5, ?5)",
            params![user_id, email, display_name, password_hash, now],
        )
        .map_err(map_sql)?;
    uow.tx()
        .execute(
            "INSERT INTO user_company_memberships (user_id, company_id, role_id, branch_scope) VALUES (?1, ?2, ?3, '')",
            params![user_id, company, role_id],
        )
        .map_err(map_sql)?;
    Ok(user_id)
}

fn query_json(conn: &Connection, sql: &str, company_id: &str) -> Result<Vec<Value>, StorageError> {
    let mut stmt = conn.prepare(sql).map_err(map_sql)?;
    let cols = stmt.column_count();
    let rows = stmt
        .query_map([company_id], |r| {
            let mut map = serde_json::Map::new();
            for idx in 0..cols {
                let name = r.as_ref().column_name(idx).unwrap_or("col").to_string();
                let value = match r.get_ref(idx)? {
                    rusqlite::types::ValueRef::Null => Value::Null,
                    rusqlite::types::ValueRef::Integer(v) => json!(v),
                    rusqlite::types::ValueRef::Real(v) => json!(v),
                    rusqlite::types::ValueRef::Text(v) => Value::String(String::from_utf8_lossy(v).into_owned()),
                    rusqlite::types::ValueRef::Blob(_) => Value::Null,
                };
                map.insert(name, value);
            }
            Ok(Value::Object(map))
        })
        .map_err(map_sql)?;
    collect(rows)
}

fn collect(
    rows: rusqlite::MappedRows<'_, impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<Value>>,
) -> Result<Vec<Value>, StorageError> {
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(map_sql)?);
    }
    Ok(out)
}

fn uuid_v7() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let now = chrono::Utc::now().timestamp_millis() as u64;
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    format!(
        "{:08x}-{:04x}-7{:03x}-8{:03x}-{:012x}",
        (now >> 16) as u32,
        (now & 0xffff) as u16,
        (seq & 0xfff) as u16,
        ((seq >> 12) & 0xfff) as u16,
        seq
    )
}

fn map_sql(err: rusqlite::Error) -> StorageError {
    StorageError::Engine(err.to_string())
}
