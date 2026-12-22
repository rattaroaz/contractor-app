//! Foundation writes used by Phase 1 commands.

use ca_storage_core::StorageError;
use rusqlite::{Connection, OptionalExtension, params};

use crate::SqliteUnitOfWork;

/// Insert a branch row.
pub fn insert_branch(uow: &mut SqliteUnitOfWork<'_>, id: &str, name: &str) -> Result<(), StorageError> {
    let hlc = uow.tick()?;
    let now = uow.now_rfc3339();
    let actor = uow.actor().clone();
    uow.tx()
        .execute(
            "INSERT INTO branches (
                id, company_id, name, device_id, hlc_ts, row_version, created_at, updated_at,
                actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6, ?7, ?8, 'approved')",
            params![
                id,
                actor.company_id.to_canonical(),
                name,
                actor.device_id.to_canonical(),
                hlc.encode(),
                now,
                actor.actor_type.as_str(),
                actor.actor_id.to_canonical(),
            ],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Rename a branch.
pub fn update_branch(uow: &mut SqliteUnitOfWork<'_>, id: &str, name: &str) -> Result<(), StorageError> {
    let hlc = uow.tick()?;
    let now = uow.now_rfc3339();
    let actor = uow.actor().clone();
    uow.tx()
        .execute(
            "UPDATE branches SET name = ?1, hlc_ts = ?2, row_version = row_version + 1, updated_at = ?3,
                actor_id = ?4, actor_type = ?5
             WHERE id = ?6 AND company_id = ?7 AND deleted_at IS NULL",
            params![
                name,
                hlc.encode(),
                now,
                actor.actor_id.to_canonical(),
                actor.actor_type.as_str(),
                id,
                actor.company_id.to_canonical(),
            ],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Insert a local user.
pub fn insert_local_user(
    uow: &mut SqliteUnitOfWork<'_>,
    id: &str,
    display_name: &str,
    role: &str,
) -> Result<(), StorageError> {
    let hlc = uow.tick()?;
    let now = uow.now_rfc3339();
    let actor = uow.actor().clone();
    uow.tx()
        .execute(
            "INSERT INTO local_users (
                id, company_id, display_name, role, device_id, hlc_ts, row_version,
                created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7, ?8, ?9, 'approved')",
            params![
                id,
                actor.company_id.to_canonical(),
                display_name,
                role,
                actor.device_id.to_canonical(),
                hlc.encode(),
                now,
                actor.actor_type.as_str(),
                actor.actor_id.to_canonical(),
            ],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Rename a local user.
pub fn update_local_user(uow: &mut SqliteUnitOfWork<'_>, id: &str, display_name: &str) -> Result<(), StorageError> {
    let hlc = uow.tick()?;
    let now = uow.now_rfc3339();
    let actor = uow.actor().clone();
    uow.tx()
        .execute(
            "UPDATE local_users SET display_name = ?1, hlc_ts = ?2, row_version = row_version + 1,
                updated_at = ?3, actor_id = ?4
             WHERE id = ?5 AND company_id = ?6 AND deleted_at IS NULL",
            params![
                display_name,
                hlc.encode(),
                now,
                actor.actor_id.to_canonical(),
                id,
                actor.company_id.to_canonical(),
            ],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Default document number sequences.
pub fn seed_default_sequences(uow: &SqliteUnitOfWork<'_>, company_id: &str) -> Result<(), StorageError> {
    for (name, prefix) in [
        ("job", "J-"),
        ("estimate", "E-"),
        ("proposal", "P-"),
        ("invoice", "I-"),
        ("po", "PO-"),
        ("work_order", "WO-"),
        ("change_order", "CO-"),
        ("rfi", "RFI-"),
        ("submittal", "SUB-"),
        ("pay_run", "PR-"),
    ] {
        uow.tx()
            .execute(
                "INSERT OR IGNORE INTO number_sequences (company_id, sequence_name, prefix, next_value, padding)
                 VALUES (?1, ?2, ?3, 1, 4)",
                params![company_id, name, prefix],
            )
            .map_err(|e| StorageError::Engine(e.to_string()))?;
    }
    Ok(())
}

/// Upsert a settings key.
pub fn upsert_setting(conn: &Connection, key: &str, value: &str) -> Result<(), StorageError> {
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Read a settings key.
pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>, StorageError> {
    conn.query_row("SELECT value FROM app_meta WHERE key = ?1", [key], |r| r.get(0))
        .optional()
        .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Count live companies.
pub fn company_count(conn: &Connection) -> Result<i64, StorageError> {
    conn.query_row("SELECT count(*) FROM companies WHERE deleted_at IS NULL", [], |r| {
        r.get(0)
    })
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Insert the local device row if missing.
pub fn ensure_device(conn: &Connection, id: &str, platform: &str, now: &str) -> Result<(), StorageError> {
    conn.execute(
        "INSERT OR IGNORE INTO devices (id, label, platform, created_at, last_seen_at) VALUES (?1, 'desktop', ?2, ?3, ?3)",
        params![id, platform, now],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// First live company and local user, if first-run already completed.
pub fn first_company_and_user(conn: &Connection) -> Result<Option<(String, String)>, StorageError> {
    let company: Option<String> = conn
        .query_row("SELECT id FROM companies WHERE deleted_at IS NULL LIMIT 1", [], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let Some(company) = company else {
        return Ok(None);
    };
    let user: String = conn
        .query_row(
            "SELECT id FROM local_users WHERE company_id = ?1 AND deleted_at IS NULL LIMIT 1",
            [&company],
            |r| r.get(0),
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(Some((company, user)))
}

/// Live company display name.
pub fn company_name(conn: &Connection, company_id: &str) -> Result<Option<String>, StorageError> {
    conn.query_row(
        "SELECT name FROM companies WHERE id = ?1 AND deleted_at IS NULL",
        [company_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| StorageError::Engine(e.to_string()))
}
