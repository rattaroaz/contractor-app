use ca_storage_core::StorageError;
use rusqlite::{Connection, OptionalExtension, params};

use crate::uow::SqliteUnitOfWork;

/// Loaded proposal.
#[derive(Clone, Debug)]
pub struct ProposalRecord {
    /// Status.
    pub status: String,
    /// Command name.
    pub command_name: String,
    /// Command input JSON.
    pub command_input_json: String,
    /// Base versions JSON.
    pub base_versions_json: String,
}

/// Insert a pending proposal and its submitted event. Does not touch the target row.
#[allow(clippy::too_many_arguments)]
pub fn insert_proposal(
    uow: &SqliteUnitOfWork<'_>,
    id: &str,
    company_id: &str,
    agent_id: &str,
    command_name: &str,
    command_input_json: &str,
    preview_json: &str,
    target_table: Option<&str>,
    target_id: Option<&str>,
    base_versions_json: &str,
    amount_minor: Option<i64>,
    risk_class: &str,
    device_id: &str,
    hlc_ts: &str,
    now: &str,
    expires_at: &str,
    provenance_json: &str,
    untrusted_content: bool,
    reversible: bool,
) -> Result<(), StorageError> {
    let status: Option<String> = uow
        .tx()
        .query_row(
            "SELECT status FROM agent_principals
             WHERE id = ?1 AND company_id = ?2 AND deleted_at IS NULL",
            params![agent_id, company_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    match status.as_deref() {
        Some("active") => {}
        Some(_) => {
            return Err(StorageError::Invalid("agent principal is disabled or revoked".into()));
        }
        None => {
            return Err(StorageError::Invalid("unknown agent principal".into()));
        }
    }
    uow.tx()
        .execute(
            "INSERT INTO agent_proposals (
                id, company_id, agent_id, command_name, command_input_json, preview_json,
                target_table, target_id, base_versions_json, amount_minor, currency, risk_class,
                status, submitted_at, expires_at, device_id, hlc_ts, row_version, created_at, updated_at,
                actor_type, actor_id, approval_status, provenance_json, untrusted_content, reversible
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'USD', ?11, 'pending_approval', ?12, ?15, ?13, ?14, 1, ?12, ?12, 'agent', ?3, 'pending_approval', ?16, ?17, ?18)",
            params![
                id,
                company_id,
                agent_id,
                command_name,
                command_input_json,
                preview_json,
                target_table,
                target_id,
                base_versions_json,
                amount_minor,
                risk_class,
                now,
                device_id,
                hlc_ts,
                expires_at,
                provenance_json,
                if untrusted_content { 1 } else { 0 },
                if reversible { 1 } else { 0 },
            ],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let event_id = new_event_id(now);
    uow.tx()
        .execute(
            "INSERT INTO agent_proposal_events (id, proposal_id, event, actor_type, actor_id, at, detail_json)
             VALUES (?1, ?2, 'submitted', 'agent', ?3, ?4, '{}')",
            params![event_id, id, agent_id, now],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Load a proposal for one company.
pub fn load_proposal(conn: &Connection, company_id: &str, id: &str) -> Result<Option<ProposalRecord>, StorageError> {
    conn.query_row(
        "SELECT status, command_name, command_input_json, base_versions_json
         FROM agent_proposals WHERE id = ?1 AND company_id = ?2",
        params![id, company_id],
        |r| {
            Ok(ProposalRecord {
                status: r.get(0)?,
                command_name: r.get(1)?,
                command_input_json: r.get(2)?,
                base_versions_json: r.get(3)?,
            })
        },
    )
    .optional()
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Update a pending proposal and append an event. Returns the number of rows changed.
#[allow(clippy::too_many_arguments)]
pub fn mark_proposal(
    uow: &SqliteUnitOfWork<'_>,
    id: &str,
    company_id: &str,
    status: &str,
    actor_type: &str,
    actor_id: &str,
    note: Option<&str>,
    now: &str,
) -> Result<usize, StorageError> {
    let approval = match status {
        "applied" => "approved",
        "rejected" => "rejected",
        _ => "pending_approval",
    };
    let changed = uow
        .tx()
        .execute(
            "UPDATE agent_proposals SET status = ?1, approval_status = ?2, decided_by_user_id = ?3,
                decided_at = ?4, decision_note = ?5,
                applied_at = CASE WHEN ?1 = 'applied' THEN ?4 ELSE applied_at END,
                updated_at = ?4, row_version = row_version + 1
             WHERE id = ?6 AND company_id = ?7 AND status = 'pending_approval'",
            params![status, approval, actor_id, now, note, id, company_id],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    if changed != 1 {
        return Err(StorageError::Conflict(
            "proposal status update did not change exactly one pending row".into(),
        ));
    }
    let event = match status {
        "applied" => "applied",
        "rejected" => "rejected",
        _ => "failed",
    };
    let detail = if status == "superseded" {
        r#"{"status":"superseded"}"#
    } else {
        "{}"
    };
    let event_id = new_event_id(now);
    uow.tx()
        .execute(
            "INSERT INTO agent_proposal_events (id, proposal_id, event, actor_type, actor_id, at, detail_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![event_id, id, event, actor_type, actor_id, now, detail],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(changed)
}

/// Logical snapshot used to prove dry-run left the database unchanged.
pub fn logical_snapshot(conn: &Connection) -> Result<String, StorageError> {
    let mut parts = Vec::new();
    for sql in [
        "SELECT count(*) FROM companies",
        "SELECT count(*) FROM change_log",
        "SELECT count(*) FROM sync_outbox",
        "SELECT count(*) FROM domain_events",
        "SELECT count(*) FROM agent_proposals",
        "SELECT coalesce(sum(total_minor),0) FROM estimates",
        "SELECT coalesce(sum(total_minor),0) FROM invoices",
        "SELECT coalesce(group_concat(name || ':' || time_zone || ':' || approval_status || ':' || ifnull(deleted_at,'')), '') FROM companies",
        "SELECT coalesce(group_concat(id || ':' || total_minor || ':' || approval_status), '') FROM estimates",
        "SELECT coalesce(group_concat(id || ':' || total_minor || ':' || approval_status), '') FROM invoices",
    ] {
        let value: String = conn
            .query_row(sql, [], |r| {
                let v: rusqlite::types::Value = r.get(0)?;
                Ok(match v {
                    rusqlite::types::Value::Integer(i) => i.to_string(),
                    rusqlite::types::Value::Text(t) => t,
                    other => format!("{other:?}"),
                })
            })
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        parts.push(value);
    }
    Ok(parts.join("|"))
}

/// Look up a stored idempotency result.
pub fn lookup_idempotency(
    conn: &Connection,
    company_id: &str,
    actor_id: &str,
    key: &str,
) -> Result<Option<(String, String)>, StorageError> {
    conn.query_row(
        "SELECT request_hash, result_json FROM idempotency_keys WHERE company_id = ?1 AND actor_id = ?2 AND key = ?3",
        params![company_id, actor_id, key],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Store an idempotency result on the given connection or transaction.
pub fn store_idempotency(
    conn: &Connection,
    company_id: &str,
    actor_id: &str,
    key: &str,
    request_hash: &str,
    result_json: &str,
    created_at: &str,
) -> Result<(), StorageError> {
    conn.execute(
        "INSERT INTO idempotency_keys (company_id, actor_id, key, request_hash, result_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![company_id, actor_id, key, request_hash, result_json, created_at],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Count tool calls in the trailing one-minute window.
pub fn count_recent_calls(conn: &Connection, agent_id: &str, since: &str) -> Result<i64, StorageError> {
    conn.query_row(
        "SELECT count(*) FROM agent_tool_calls WHERE agent_id = ?1 AND called_at >= ?2",
        params![agent_id, since],
        |r| r.get(0),
    )
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Count tool calls since a timestamp.
pub fn count_calls_since(conn: &Connection, agent_id: &str, since: &str) -> Result<i64, StorageError> {
    count_recent_calls(conn, agent_id, since)
}

/// Sum staged proposal amounts since a timestamp.
pub fn sum_proposal_amounts_since(
    conn: &Connection,
    company_id: &str,
    agent_id: &str,
    since: &str,
) -> Result<i64, StorageError> {
    conn.query_row(
        "SELECT coalesce(sum(amount_minor), 0) FROM agent_proposals
         WHERE company_id = ?1 AND agent_id = ?2 AND submitted_at >= ?3",
        params![company_id, agent_id, since],
        |r| r.get(0),
    )
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Count proposals staged since a timestamp.
pub fn count_proposals_since(
    conn: &Connection,
    company_id: &str,
    agent_id: &str,
    since: &str,
) -> Result<i64, StorageError> {
    conn.query_row(
        "SELECT count(*) FROM agent_proposals
         WHERE company_id = ?1 AND agent_id = ?2 AND submitted_at >= ?3",
        params![company_id, agent_id, since],
        |r| r.get(0),
    )
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Append one agent tool-call audit row.
#[allow(clippy::too_many_arguments)]
pub fn insert_tool_call(
    conn: &Connection,
    id: &str,
    company_id: &str,
    agent_id: &str,
    tool_name: &str,
    args_hash: &str,
    dry_run: bool,
    outcome: &str,
    error_code: Option<&str>,
    proposal_id: Option<&str>,
    request_id: &str,
    called_at: &str,
) -> Result<(), StorageError> {
    insert_tool_call_timed(
        conn,
        id,
        company_id,
        agent_id,
        tool_name,
        args_hash,
        dry_run,
        outcome,
        error_code,
        proposal_id,
        request_id,
        called_at,
        0,
    )
}

/// Append one agent tool-call audit row with a measured duration.
#[allow(clippy::too_many_arguments)]
pub fn insert_tool_call_timed(
    conn: &Connection,
    id: &str,
    company_id: &str,
    agent_id: &str,
    tool_name: &str,
    args_hash: &str,
    dry_run: bool,
    outcome: &str,
    error_code: Option<&str>,
    proposal_id: Option<&str>,
    request_id: &str,
    called_at: &str,
    duration_ms: i64,
) -> Result<(), StorageError> {
    insert_tool_call_on_timed(
        conn,
        id,
        company_id,
        agent_id,
        "in_process",
        tool_name,
        args_hash,
        dry_run,
        outcome,
        error_code,
        proposal_id,
        request_id,
        called_at,
        duration_ms,
    )
}

/// Append one agent tool-call audit row for a named transport.
#[allow(clippy::too_many_arguments)]
pub fn insert_tool_call_on(
    conn: &Connection,
    id: &str,
    company_id: &str,
    agent_id: &str,
    transport: &str,
    tool_name: &str,
    args_hash: &str,
    dry_run: bool,
    outcome: &str,
    error_code: Option<&str>,
    proposal_id: Option<&str>,
    request_id: &str,
    called_at: &str,
) -> Result<(), StorageError> {
    insert_tool_call_on_timed(
        conn,
        id,
        company_id,
        agent_id,
        transport,
        tool_name,
        args_hash,
        dry_run,
        outcome,
        error_code,
        proposal_id,
        request_id,
        called_at,
        0,
    )
}

/// Append one agent tool-call audit row for a named transport with duration.
#[allow(clippy::too_many_arguments)]
pub fn insert_tool_call_on_timed(
    conn: &Connection,
    id: &str,
    company_id: &str,
    agent_id: &str,
    transport: &str,
    tool_name: &str,
    args_hash: &str,
    dry_run: bool,
    outcome: &str,
    error_code: Option<&str>,
    proposal_id: Option<&str>,
    request_id: &str,
    called_at: &str,
    duration_ms: i64,
) -> Result<(), StorageError> {
    conn.execute(
        "INSERT INTO agent_tool_calls (
            id, company_id, agent_id, transport, tool_name, args_hash, dry_run, outcome,
            error_code, proposal_id, duration_ms, request_id, called_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?13, ?11, ?12)",
        params![
            id,
            company_id,
            agent_id,
            transport,
            tool_name,
            args_hash,
            if dry_run { 1 } else { 0 },
            outcome,
            error_code,
            proposal_id,
            request_id,
            called_at,
            duration_ms,
        ],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Domain events after a cursor.
/// True when a matching domain event already exists.
pub fn event_exists(
    conn: &Connection,
    company_id: &str,
    event_type: &str,
    subject_id: &str,
    payload_like: &str,
) -> Result<bool, StorageError> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM domain_events WHERE company_id = ?1 AND event_type = ?2 AND subject_id = ?3 AND payload_json LIKE ?4 LIMIT 1",
            params![company_id, event_type, subject_id, payload_like],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(found.is_some())
}

/// List domain events after a sequence.
pub fn list_events(
    conn: &Connection,
    company_id: &str,
    after_seq: i64,
) -> Result<Vec<serde_json::Value>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT seq, id, event_type, subject_table, subject_id, payload_json
             FROM domain_events WHERE company_id = ?1 AND seq > ?2 ORDER BY seq",
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let rows = stmt
        .query_map(params![company_id, after_seq], |r| {
            Ok(serde_json::json!({
                "seq": r.get::<_, i64>(0)?,
                "id": r.get::<_, String>(1)?,
                "event_type": r.get::<_, String>(2)?,
                "subject_table": r.get::<_, String>(3)?,
                "subject_id": r.get::<_, String>(4)?,
                "payload_json": r.get::<_, String>(5)?,
            }))
        })
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| StorageError::Engine(e.to_string()))?);
    }
    Ok(out)
}

/// Live company JSON for queries, scoped to the actor company.
pub fn get_live_company(
    conn: &Connection,
    company_id: &str,
    id: &str,
) -> Result<Option<serde_json::Value>, StorageError> {
    conn.query_row(
        "SELECT id, name, time_zone, approval_status FROM companies
         WHERE id = ?1 AND company_id = ?2 AND deleted_at IS NULL",
        params![id, company_id],
        |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "time_zone": r.get::<_, String>(2)?,
                "approval_status": r.get::<_, String>(3)?,
            }))
        },
    )
    .optional()
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Current total of a live financial row in one company.
pub fn financial_total(conn: &Connection, company_id: &str, table: &str, id: &str) -> Result<i64, StorageError> {
    if table != "estimates" && table != "invoices" {
        return Err(StorageError::Invalid(format!("unsupported table {table}")));
    }
    let sql = format!("SELECT total_minor FROM {table} WHERE id = ?1 AND company_id = ?2 AND deleted_at IS NULL");
    conn.query_row(&sql, params![id, company_id], |r| r.get(0))
        .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Current HLC of a row in one company.
pub fn row_hlc(conn: &Connection, company_id: &str, table: &str, id: &str) -> Result<String, StorageError> {
    let allowed = [
        "companies",
        "estimates",
        "invoices",
        "branches",
        "local_users",
        "schedule_tasks",
        "change_orders",
        "work_orders",
        "sub_pay_runs",
        "subcontractors",
        "jobs",
    ];
    if !allowed.contains(&table) {
        return Err(StorageError::Invalid(format!("unsupported table {table}")));
    }
    let sql = format!("SELECT hlc_ts FROM {table} WHERE id = ?1 AND company_id = ?2");
    conn.query_row(&sql, params![id, company_id], |r| r.get(0))
        .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Resolve a presented token hash to an active agent principal.
/// Expired credentials (`expires_at` <= `now`) are rejected.
pub fn resolve_agent(conn: &Connection, token_hash: &str, now: &str) -> Result<Option<(String, String)>, StorageError> {
    conn.query_row(
        "SELECT p.id, p.company_id
         FROM agent_credentials c
         JOIN agent_principals p ON p.id = c.agent_id
         WHERE c.token_hash = ?1 AND c.revoked_at IS NULL
           AND (c.expires_at IS NULL OR c.expires_at > ?2)
           AND p.status = 'active' AND p.deleted_at IS NULL",
        params![token_hash, now],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Installation device id from `app_meta`.
pub fn install_device_id(conn: &Connection) -> Result<String, StorageError> {
    conn.query_row("SELECT value FROM app_meta WHERE key = 'device_id'", [], |r| r.get(0))
        .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Load allow and deny scopes for an agent.
pub fn load_agent_scopes(
    conn: &Connection,
    agent_id: &str,
    company_id: &str,
) -> Result<(Vec<String>, Vec<String>), StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT scope_key, effect FROM agent_scopes
             WHERE agent_id = ?1 AND company_id = ?2 AND deleted_at IS NULL",
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let rows = stmt
        .query_map(params![agent_id, company_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut allow = Vec::new();
    let mut deny = Vec::new();
    for row in rows {
        let (key, effect) = row.map_err(|e| StorageError::Engine(e.to_string()))?;
        if effect == "deny" {
            deny.push(key);
        } else {
            allow.push(key);
        }
    }
    Ok((allow, deny))
}

/// Stored agent limits: per-proposal amount, daily amount, calls per minute, calls per day, proposals per day.
pub type StoredLimits = (Option<i64>, Option<i64>, i64, i64, i64);

/// Load stored limits for an agent.
pub fn load_agent_limits(
    conn: &Connection,
    agent_id: &str,
    company_id: &str,
) -> Result<Option<StoredLimits>, StorageError> {
    conn.query_row(
        "SELECT max_amount_per_proposal_minor, max_amount_per_day_minor,
                max_calls_per_minute, max_calls_per_day, max_proposals_per_day
         FROM agent_limits
         WHERE agent_id = ?1 AND company_id = ?2 AND deleted_at IS NULL",
        params![agent_id, company_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )
    .optional()
    .map_err(|e| StorageError::Engine(e.to_string()))
}

fn new_event_id(now: &str) -> String {
    let mut ids = ca_core_domain::SystemIdGen;
    let ms = now
        .get(0..19)
        .and_then(|_| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    ca_core_domain::IdGen::next_v7(&mut ids, ms).to_canonical()
}
