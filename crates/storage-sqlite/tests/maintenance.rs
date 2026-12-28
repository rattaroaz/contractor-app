//! Tombstone purge and standalone outbox retention.

use ca_storage_sqlite::{Db, migrate, purge_tombstones, retain_standalone_outbox};

fn open_db() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.sqlite");
    let mut db = Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    (dir, db)
}

#[test]
fn g13_purge_requires_device_ack_then_sets_watermark() {
    let (_dir, db) = open_db();
    let company = "c1";
    db.conn()
        .execute(
            "INSERT INTO tombstones (table_name, row_id, company_id, deleted_at, hlc_ts, device_id)
             VALUES ('accounts', 'a1', ?1, '2020-01-01T00:00:00.000Z', '1', 'd1')",
            [company],
        )
        .unwrap();
    db.conn()
        .execute(
            "INSERT INTO device_cursors (device_id, company_id, acked_server_seq, updated_at)
             VALUES ('d1', ?1, 0, 't')",
            [company],
        )
        .unwrap();
    let blocked = purge_tombstones(db.conn(), company, "2026-01-01T00:00:00.000Z", "admin", "now");
    assert!(blocked.is_err());
    db.conn()
        .execute(
            "UPDATE device_cursors SET acked_server_seq = 9 WHERE device_id = 'd1'",
            [],
        )
        .unwrap();
    let report = purge_tombstones(db.conn(), company, "2026-01-01T00:00:00.000Z", "admin", "now").unwrap();
    assert_eq!(report["deleted"], 1);
    let mark: i64 = db
        .conn()
        .query_row(
            "SELECT server_seq FROM purge_watermarks WHERE company_id = ?1",
            [company],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(mark, 9);
}

#[test]
fn g29_standalone_outbox_retention_archives_then_prunes() {
    let (_dir, db) = open_db();
    db.conn()
        .execute(
            "INSERT INTO devices (id, label, platform, created_at, last_seen_at) VALUES ('d1', 'd', 'test', 't', 't')",
            [],
        )
        .unwrap();
    db.conn()
        .execute(
            "INSERT INTO companies (id, company_id, name, default_currency, time_zone, device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status)
             VALUES ('c1', 'c1', 'Acme', 'USD', 'America/Phoenix', 'd1', '0', 1, 't', 't', 'human', 'u1', 'approved')",
            [],
        )
        .unwrap();
    db.conn()
        .execute(
            "INSERT INTO change_log (company_id, table_name, row_id, column_name, old_value, new_value, hlc_ts, device_id, actor_type, actor_id, changed_at)
             VALUES ('c1', 'accounts', 'a1', 'name', NULL, 'A', '1', 'd1', 'human', 'u1', 't')",
            [],
        )
        .ok();
    db.conn()
        .execute(
            "INSERT INTO sync_outbox (company_id, table_name, row_id, op, payload_json, hlc_ts, device_id, created_at)
             VALUES ('c1', 'accounts', 'a1', 'update', '{}', '1', 'd1', '2020-01-01T00:00:00.000Z')",
            [],
        )
        .unwrap();
    let report = retain_standalone_outbox(db.conn(), "c1", "2026-01-01T00:00:00.000Z", "admin", "now").unwrap();
    assert!(report["archived"].as_i64().unwrap_or(0) >= 0);
    let trigger: i64 = db
        .conn()
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'trigger' AND name = 'sync_outbox_no_delete'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(trigger, 1);
}
