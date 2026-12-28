//! Admin-only tombstone purge and standalone outbox retention.

use rusqlite::{Connection, params};
use serde_json::{Value, json};

use ca_storage_core::StorageError;

/// Purge tombstones older than `retain_before` after every non-retired device has acknowledged past them.
pub fn purge_tombstones(
    conn: &Connection,
    company_id: &str,
    retain_before: &str,
    actor_id: &str,
    now: &str,
) -> Result<Value, StorageError> {
    let min_acked: i64 = conn
        .query_row(
            "SELECT coalesce(min(acked_server_seq), 0) FROM device_cursors
             WHERE company_id = ?1 AND retired_at IS NULL",
            [company_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let pending_devices: i64 = conn
        .query_row(
            "SELECT count(*) FROM device_cursors WHERE company_id = ?1 AND retired_at IS NULL",
            [company_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if pending_devices > 0 && min_acked == 0 {
        return Err(StorageError::Invalid(
            "every registered device must acknowledge a cursor before tombstones can be purged".into(),
        ));
    }
    let deleted = conn
        .execute(
            "DELETE FROM tombstones WHERE company_id = ?1 AND deleted_at < ?2",
            params![company_id, retain_before],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let watermark = if min_acked > 0 { min_acked } else { 1 };
    conn.execute(
        "INSERT INTO purge_watermarks (company_id, server_seq, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(company_id) DO UPDATE SET server_seq = excluded.server_seq, updated_at = excluded.updated_at",
        params![company_id, watermark, now],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    let detail = json!({
        "deleted": deleted,
        "retain_before": retain_before,
        "watermark": watermark,
        "min_acked": min_acked
    });
    log_maintenance(conn, company_id, "purge_tombstones", &detail, actor_id, now)?;
    Ok(detail)
}

/// Archive and prune standalone outbox rows older than `keep_after` after they exist in `change_log`.
pub fn retain_standalone_outbox(
    conn: &Connection,
    company_id: &str,
    keep_after: &str,
    actor_id: &str,
    now: &str,
) -> Result<Value, StorageError> {
    conn.execute_batch("DROP TRIGGER IF EXISTS sync_outbox_no_delete;")
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let archived = conn
        .execute(
            "INSERT OR IGNORE INTO sync_outbox_archive
                (seq, company_id, table_name, row_id, op, payload_json, hlc_ts, device_id, created_at, archived_at)
             SELECT seq, company_id, table_name, row_id, op, payload_json, hlc_ts, device_id, created_at, ?3
             FROM sync_outbox
             WHERE company_id = ?1 AND created_at < ?2
               AND EXISTS (
                    SELECT 1 FROM change_log
                    WHERE change_log.company_id = sync_outbox.company_id
                      AND change_log.table_name = sync_outbox.table_name
                      AND change_log.row_id = sync_outbox.row_id
               )",
            params![company_id, keep_after, now],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let pruned = conn
        .execute(
            "DELETE FROM sync_outbox
             WHERE company_id = ?1 AND created_at < ?2
               AND seq IN (SELECT seq FROM sync_outbox_archive)",
            params![company_id, keep_after],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS sync_outbox_no_delete BEFORE DELETE ON sync_outbox
         BEGIN
             SELECT RAISE(ABORT, 'sync_outbox is append-only');
         END;",
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES ('outbox_retention_watermark', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [keep_after],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    let remaining: i64 = conn
        .query_row(
            "SELECT count(*) FROM sync_outbox WHERE company_id = ?1",
            [company_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let detail = json!({
        "archived": archived,
        "pruned": pruned,
        "remaining": remaining,
        "keep_after": keep_after
    });
    log_maintenance(conn, company_id, "retain_outbox", &detail, actor_id, now)?;
    Ok(detail)
}

fn log_maintenance(
    conn: &Connection,
    company_id: &str,
    action: &str,
    detail: &Value,
    actor_id: &str,
    now: &str,
) -> Result<(), StorageError> {
    let id = format!("{action}-{now}-{actor_id}");
    conn.execute(
        "INSERT INTO maintenance_log (id, company_id, action, detail_json, actor_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, company_id, action, detail.to_string(), actor_id, now],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}
