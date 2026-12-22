//! Review-queue reads and expiry.

use ca_storage_core::StorageError;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

/// Mark pending proposals whose `expires_at` is due.
pub fn expire_due_proposals(conn: &Connection, now: &str) -> Result<usize, StorageError> {
    conn.execute(
        "UPDATE agent_proposals SET status = 'expired', updated_at = ?1
         WHERE status = 'pending_approval' AND expires_at IS NOT NULL AND expires_at <= ?1",
        [now],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// List proposals for a company, optionally filtered by agent and status.
pub fn list_proposals(
    conn: &Connection,
    company_id: &str,
    agent_id: Option<&str>,
    status: Option<&str>,
) -> Result<Vec<Value>, StorageError> {
    let mut sql = String::from(
        "SELECT id, agent_id, command_name, target_table, target_id, amount_minor, risk_class, status,
                submitted_at, expires_at, decided_by_user_id, decided_at, untrusted_content, reversible,
                provenance_json, preview_json, command_input_json
         FROM agent_proposals WHERE company_id = ?1",
    );
    if agent_id.is_some() {
        sql.push_str(" AND agent_id = ?2");
    }
    if status.is_some() {
        sql.push_str(if agent_id.is_some() {
            " AND status = ?3"
        } else {
            " AND status = ?2"
        });
    }
    sql.push_str(" ORDER BY submitted_at DESC");
    let mut stmt = conn.prepare(&sql).map_err(|e| StorageError::Engine(e.to_string()))?;
    let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<Value> {
        Ok(json!({
            "id": r.get::<_, String>(0)?,
            "agent_id": r.get::<_, String>(1)?,
            "command_name": r.get::<_, String>(2)?,
            "target_table": r.get::<_, Option<String>>(3)?,
            "target_id": r.get::<_, Option<String>>(4)?,
            "amount_minor": r.get::<_, Option<i64>>(5)?,
            "risk_class": r.get::<_, String>(6)?,
            "status": r.get::<_, String>(7)?,
            "submitted_at": r.get::<_, String>(8)?,
            "expires_at": r.get::<_, Option<String>>(9)?,
            "decided_by_user_id": r.get::<_, Option<String>>(10)?,
            "decided_at": r.get::<_, Option<String>>(11)?,
            "untrusted_content": r.get::<_, i64>(12)? == 1,
            "reversible": r.get::<_, i64>(13)? == 1,
            "provenance_json": r.get::<_, String>(14)?,
            "preview_json": r.get::<_, String>(15)?,
            "command_input_json": r.get::<_, String>(16)?,
        }))
    };
    let rows = match (agent_id, status) {
        (Some(agent), Some(status)) => stmt.query_map(params![company_id, agent, status], map_row),
        (Some(agent), None) => stmt.query_map(params![company_id, agent], map_row),
        (None, Some(status)) => stmt.query_map(params![company_id, status], map_row),
        (None, None) => stmt.query_map(params![company_id], map_row),
    }
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| StorageError::Engine(e.to_string()))?);
    }
    Ok(out)
}

/// Risk class for a proposal.
pub fn proposal_risk(conn: &Connection, proposal_id: &str) -> Result<Option<String>, StorageError> {
    conn.query_row(
        "SELECT risk_class FROM agent_proposals WHERE id = ?1",
        [proposal_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Proposal events, oldest first.
pub fn list_proposal_events(conn: &Connection, proposal_id: &str) -> Result<Vec<Value>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT event, actor_type, actor_id, at, detail_json FROM agent_proposal_events
             WHERE proposal_id = ?1 ORDER BY at",
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let rows = stmt
        .query_map([proposal_id], |r| {
            Ok(json!({
                "event": r.get::<_, String>(0)?,
                "actor_type": r.get::<_, String>(1)?,
                "actor_id": r.get::<_, String>(2)?,
                "at": r.get::<_, String>(3)?,
                "detail_json": r.get::<_, String>(4)?,
            }))
        })
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| StorageError::Engine(e.to_string()))?);
    }
    Ok(out)
}

/// Change-log rows written by an approved proposal.
pub fn change_log_for_proposal(conn: &Connection, proposal_id: &str) -> Result<Vec<Value>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT seq, table_name, row_id, column_name, old_value, new_value, changed_at
             FROM change_log WHERE proposal_id = ?1 ORDER BY seq",
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let rows = stmt
        .query_map([proposal_id], |r| {
            Ok(json!({
                "seq": r.get::<_, i64>(0)?,
                "table_name": r.get::<_, String>(1)?,
                "row_id": r.get::<_, String>(2)?,
                "column_name": r.get::<_, String>(3)?,
                "old_value": r.get::<_, Option<String>>(4)?,
                "new_value": r.get::<_, Option<String>>(5)?,
                "changed_at": r.get::<_, String>(6)?,
            }))
        })
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| StorageError::Engine(e.to_string()))?);
    }
    Ok(out)
}

/// Attachment blob hashes for the live company.
pub fn attachment_hashes(conn: &Connection) -> Result<Vec<String>, StorageError> {
    let mut stmt = conn
        .prepare("SELECT DISTINCT blob_sha256 FROM attachments WHERE deleted_at IS NULL ORDER BY blob_sha256")
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| StorageError::Engine(e.to_string()))?);
    }
    Ok(out)
}

/// Record blob metadata.
pub fn insert_blob(
    conn: &Connection,
    sha256: &str,
    size: i64,
    mime: &str,
    created_at: &str,
) -> Result<(), StorageError> {
    conn.execute(
        "INSERT OR IGNORE INTO blobs (sha256, size, mime, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![sha256, size, mime, created_at],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Record an attachment.
#[allow(clippy::too_many_arguments)]
pub fn insert_attachment(
    conn: &Connection,
    id: &str,
    company_id: &str,
    owner_table: &str,
    owner_id: &str,
    blob_sha256: &str,
    file_name: &str,
    kind: &str,
    device_id: &str,
    actor_id: &str,
    now: &str,
) -> Result<(), StorageError> {
    conn.execute(
        "INSERT INTO attachments (
            id, company_id, owner_table, owner_id, blob_sha256, file_name, kind,
            device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '0', 1, ?9, ?9, 'human', ?10, 'approved')",
        params![
            id,
            company_id,
            owner_table,
            owner_id,
            blob_sha256,
            file_name,
            kind,
            device_id,
            now,
            actor_id
        ],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// List agent principals.
pub fn list_agents(conn: &Connection, company_id: &str) -> Result<Vec<Value>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, name, description, kind, status FROM agent_principals
             WHERE company_id = ?1 AND deleted_at IS NULL ORDER BY name",
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let rows = stmt
        .query_map([company_id], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "description": r.get::<_, Option<String>>(2)?,
                "kind": r.get::<_, String>(3)?,
                "status": r.get::<_, String>(4)?,
            }))
        })
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| StorageError::Engine(e.to_string()))?);
    }
    Ok(out)
}

/// Agent tool-call activity.
pub fn list_activity(conn: &Connection, company_id: &str, agent_id: Option<&str>) -> Result<Vec<Value>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, agent_id, transport, tool_name, dry_run, outcome, error_code, proposal_id, called_at
             FROM agent_tool_calls WHERE company_id = ?1 AND (?2 IS NULL OR agent_id = ?2)
             ORDER BY called_at DESC",
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let rows = stmt
        .query_map(params![company_id, agent_id], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "agent_id": r.get::<_, String>(1)?,
                "transport": r.get::<_, String>(2)?,
                "tool_name": r.get::<_, String>(3)?,
                "dry_run": r.get::<_, i64>(4)? == 1,
                "outcome": r.get::<_, String>(5)?,
                "error_code": r.get::<_, Option<String>>(6)?,
                "proposal_id": r.get::<_, Option<String>>(7)?,
                "called_at": r.get::<_, String>(8)?,
            }))
        })
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| StorageError::Engine(e.to_string()))?);
    }
    Ok(out)
}

/// Insert an agent principal, credential, wildcard scope, and default limits.
#[allow(clippy::too_many_arguments)]
pub fn insert_agent(
    uow: &crate::SqliteUnitOfWork<'_>,
    agent_id: &str,
    name: &str,
    description: &str,
    token_hash: &str,
    credential_id: &str,
    scope_id: &str,
    limits_id: &str,
) -> Result<(), StorageError> {
    let actor = uow.actor().clone();
    let now = uow.now_rfc3339();
    let company = actor.company_id.to_canonical();
    uow.tx()
        .execute(
            "INSERT INTO agent_principals (
                id, company_id, name, description, kind, status, created_by_user_id, default_approval_mode,
                device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, ?3, ?4, 'local_mcp', 'active', ?5, 'policy', ?6, '0', 1, ?7, ?7, 'human', ?5, 'approved')",
            params![
                agent_id,
                company,
                name,
                description,
                actor.actor_id.to_canonical(),
                actor.device_id.to_canonical(),
                now
            ],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    uow.tx()
        .execute(
            "INSERT INTO agent_credentials (id, agent_id, token_hash, label, created_at)
             VALUES (?1, ?2, ?3, 'default', ?4)",
            params![credential_id, agent_id, token_hash, now],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    uow.tx()
        .execute(
            "INSERT INTO agent_scopes (
                id, agent_id, company_id, scope_key, effect, device_id, hlc_ts, row_version,
                created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, ?3, '*', 'allow', ?4, '0', 1, ?5, ?5, 'human', ?6, 'approved')",
            params![
                scope_id,
                agent_id,
                company,
                actor.device_id.to_canonical(),
                now,
                actor.actor_id.to_canonical()
            ],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    uow.tx()
        .execute(
            "INSERT INTO agent_limits (
                id, agent_id, company_id, max_amount_per_proposal_minor, max_amount_per_day_minor, currency,
                max_calls_per_minute, max_calls_per_day, max_proposals_per_day,
                device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, ?3, 100000, 500000, 'USD', 60, 1000, 100, ?4, '0', 1, ?5, ?5, 'human', ?6, 'approved')",
            params![
                limits_id,
                agent_id,
                company,
                actor.device_id.to_canonical(),
                now,
                actor.actor_id.to_canonical()
            ],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Set agent status.
pub fn set_agent_status(uow: &crate::SqliteUnitOfWork<'_>, agent_id: &str, status: &str) -> Result<(), StorageError> {
    uow.tx()
        .execute(
            "UPDATE agent_principals SET status = ?1, updated_at = ?2, row_version = row_version + 1
             WHERE id = ?3 AND company_id = ?4",
            params![
                status,
                uow.now_rfc3339(),
                agent_id,
                uow.actor().company_id.to_canonical()
            ],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    if status == "revoked" {
        uow.tx()
            .execute(
                "UPDATE agent_credentials SET revoked_at = ?1 WHERE agent_id = ?2 AND revoked_at IS NULL",
                params![uow.now_rfc3339(), agent_id],
            )
            .map_err(|e| StorageError::Engine(e.to_string()))?;
    }
    Ok(())
}

/// Replace the active token hash.
pub fn rotate_agent_token(
    uow: &crate::SqliteUnitOfWork<'_>,
    agent_id: &str,
    credential_id: &str,
    token_hash: &str,
) -> Result<(), StorageError> {
    let now = uow.now_rfc3339();
    uow.tx()
        .execute(
            "UPDATE agent_credentials SET revoked_at = ?1 WHERE agent_id = ?2 AND revoked_at IS NULL",
            params![now, agent_id],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    uow.tx()
        .execute(
            "INSERT INTO agent_credentials (id, agent_id, token_hash, label, created_at)
             VALUES (?1, ?2, ?3, 'rotated', ?4)",
            params![credential_id, agent_id, token_hash, now],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Replace allow scopes for an agent.
pub fn replace_scopes(uow: &crate::SqliteUnitOfWork<'_>, agent_id: &str, allow: &[String]) -> Result<(), StorageError> {
    let company = uow.actor().company_id.to_canonical();
    uow.tx()
        .execute(
            "UPDATE agent_scopes SET deleted_at = ?1 WHERE agent_id = ?2 AND company_id = ?3 AND deleted_at IS NULL",
            params![uow.now_rfc3339(), agent_id, company],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    for (i, scope) in allow.iter().enumerate() {
        let id = format!("{agent_id}-scope-{i}");
        uow.tx()
            .execute(
                "INSERT INTO agent_scopes (
                    id, agent_id, company_id, scope_key, effect, device_id, hlc_ts, row_version,
                    created_at, updated_at, actor_type, actor_id, approval_status
                ) VALUES (?1, ?2, ?3, ?4, 'allow', ?5, '0', 1, ?6, ?6, 'human', ?7, 'approved')",
                params![
                    id,
                    agent_id,
                    company,
                    scope,
                    uow.actor().device_id.to_canonical(),
                    uow.now_rfc3339(),
                    uow.actor().actor_id.to_canonical()
                ],
            )
            .map_err(|e| StorageError::Engine(e.to_string()))?;
    }
    Ok(())
}

/// Update numeric limits.
pub fn update_limits(
    uow: &crate::SqliteUnitOfWork<'_>,
    agent_id: &str,
    per_proposal: Option<i64>,
    per_day: Option<i64>,
    per_minute: i64,
    calls_day: i64,
    proposals_day: i64,
) -> Result<(), StorageError> {
    uow.tx()
        .execute(
            "UPDATE agent_limits SET max_amount_per_proposal_minor = ?1, max_amount_per_day_minor = ?2,
                max_calls_per_minute = ?3, max_calls_per_day = ?4, max_proposals_per_day = ?5,
                updated_at = ?6, row_version = row_version + 1
             WHERE agent_id = ?7 AND company_id = ?8 AND deleted_at IS NULL",
            params![
                per_proposal,
                per_day,
                per_minute,
                calls_day,
                proposals_day,
                uow.now_rfc3339(),
                agent_id,
                uow.actor().company_id.to_canonical()
            ],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}
