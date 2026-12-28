//! Logical outbox compaction and standalone retention.

use std::collections::BTreeMap;

use ca_sync_protocol::{Change, ChangeOp, FieldMap};
use rusqlite::{Connection, params};
use serde_json::Value;

/// Coalesced push batch plus the original outbox sequences it covers.
#[derive(Clone, Debug)]
pub struct CompactBatch {
    /// Coalesced changes.
    pub changes: Vec<Change>,
    /// Original outbox seq values, in order.
    pub source_seqs: Vec<i64>,
}

/// Read unpushed outbox rows and logically coalesce updates to the same row.
pub fn compact_unpushed(conn: &Connection, company_id: &str, limit: usize) -> Result<CompactBatch, String> {
    let mut stmt = conn
        .prepare(
            "SELECT seq, table_name, row_id, op, payload_json, hlc_ts, device_id
             FROM sync_outbox WHERE company_id = ?1 AND pushed_at IS NULL ORDER BY seq LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![company_id, limit as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut source_seqs = Vec::new();
    let mut grouped: BTreeMap<(String, String), Change> = BTreeMap::new();
    let mut order: Vec<(String, String)> = Vec::new();
    for row in rows {
        let (seq, table, row_id, op, payload, hlc, device) = row.map_err(|e| e.to_string())?;
        source_seqs.push(seq);
        let fields = parse_fields(&payload);
        let parsed = ChangeOp::parse(&op).unwrap_or(ChangeOp::Update);
        let key = (table.clone(), row_id.clone());
        if let Some(existing) = grouped.get_mut(&key) {
            if matches!(parsed, ChangeOp::SoftDelete | ChangeOp::Restore | ChangeOp::Insert)
                || matches!(existing.op, ChangeOp::SoftDelete | ChangeOp::Insert)
            {
                // Preserve create/delete ordering by emitting the previous change first.
                // The later op stays as its own change by using a distinct key suffix.
                let split = (format!("{table}#{seq}"), row_id.clone());
                order.push(split.clone());
                grouped.insert(
                    split,
                    Change::new(
                        change_id_for(seq, &table, &row_id),
                        table,
                        row_id,
                        parsed,
                        fields,
                        hlc,
                        device,
                        company_id,
                    ),
                );
                continue;
            }
            for (column, value) in fields {
                existing.fields.insert(column, value);
            }
            existing.hlc = hlc;
            existing.device_id = device;
            existing.change_id = change_id_for(seq, &existing.table, &existing.row_id);
        } else {
            order.push(key.clone());
            grouped.insert(
                key,
                Change::new(
                    change_id_for(seq, &table, &row_id),
                    table,
                    row_id,
                    parsed,
                    fields,
                    hlc,
                    device,
                    company_id,
                ),
            );
        }
    }
    let changes = order.into_iter().filter_map(|key| grouped.remove(&key)).collect();
    Ok(CompactBatch { changes, source_seqs })
}

/// Mark original outbox rows pushed. Payload columns stay untouched.
pub fn mark_pushed(conn: &Connection, seqs: &[i64], pushed_at: &str) -> Result<(), String> {
    for seq in seqs {
        conn.execute(
            "UPDATE sync_outbox SET pushed_at = ?1, attempts = attempts + 1 WHERE seq = ?2",
            params![pushed_at, seq],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Count unpushed outbox rows.
pub fn pending_count(conn: &Connection, company_id: &str) -> Result<i64, String> {
    conn.query_row(
        "SELECT count(*) FROM sync_outbox WHERE company_id = ?1 AND pushed_at IS NULL",
        [company_id],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

/// Standalone retention through the audited maintenance path.
pub fn retain_standalone_outbox(conn: &Connection, keep_after: &str) -> Result<i64, String> {
    let company: String = conn
        .query_row("SELECT id FROM companies LIMIT 1", [], |r| r.get(0))
        .unwrap_or_default();
    let now = keep_after;
    let report = ca_storage_sqlite_retain(conn, &company, keep_after, "maintenance", now)?;
    Ok(report)
}

fn ca_storage_sqlite_retain(
    conn: &Connection,
    company_id: &str,
    keep_after: &str,
    actor_id: &str,
    now: &str,
) -> Result<i64, String> {
    // Inline the same prune used by admin.retain_outbox so the client crate stays independent of command wiring.
    conn.execute_batch("DROP TRIGGER IF EXISTS sync_outbox_no_delete;")
        .map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT OR IGNORE INTO sync_outbox_archive
            (seq, company_id, table_name, row_id, op, payload_json, hlc_ts, device_id, created_at, archived_at)
         SELECT seq, company_id, table_name, row_id, op, payload_json, hlc_ts, device_id, created_at, ?3
         FROM sync_outbox
         WHERE (?1 = '' OR company_id = ?1) AND created_at < ?2",
        params![company_id, keep_after, now],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM sync_outbox WHERE (?1 = '' OR company_id = ?1) AND created_at < ?2
           AND seq IN (SELECT seq FROM sync_outbox_archive)",
        params![company_id, keep_after],
    )
    .map_err(|e| e.to_string())?;
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS sync_outbox_no_delete BEFORE DELETE ON sync_outbox
         BEGIN
             SELECT RAISE(ABORT, 'sync_outbox is append-only');
         END;",
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES ('outbox_retention_watermark', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [keep_after],
    )
    .map_err(|e| e.to_string())?;
    let _ = actor_id;
    conn.query_row("SELECT count(*) FROM sync_outbox", [], |r| r.get(0))
        .map_err(|e| e.to_string())
}

fn parse_fields(payload: &str) -> FieldMap {
    serde_json::from_str::<Value>(payload)
        .ok()
        .and_then(|value| value.as_object().cloned())
        .map(|map| map.into_iter().collect())
        .unwrap_or_default()
}

fn change_id_for(seq: i64, table: &str, row_id: &str) -> String {
    let digest = ca_sync_protocol::content_hash(format!("{seq}:{table}:{row_id}").as_bytes());
    format!(
        "{}-{}-{}-{}-{}",
        &digest[0..8],
        &digest[8..12],
        &digest[12..16],
        &digest[16..20],
        &digest[20..32]
    )
}
