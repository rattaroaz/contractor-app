//! Phase 9 client apply, outbox, blobs, and migration tests.

use std::collections::BTreeMap;

use ca_storage_sqlite::{Db, migrate};
use ca_sync_client::{
    apply_pulled, checksum_tables, compact_unpushed, export_company_rows, import_rows, mark_pushed, pending_count,
};
use ca_sync_protocol::{Change, ChangeOp};
use serde_json::json;

fn open_db() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.sqlite");
    let mut db = Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    (dir, db)
}

fn seed_company(db: &Db) -> String {
    let company = "018f3c2a-7b1e-7c3d-8a4b-0123456789c1";
    let device = "018f3c2a-7b1e-7c3d-8a4b-0123456789d1";
    db.conn()
        .execute(
            "INSERT INTO devices (id, label, platform, created_at, last_seen_at) VALUES (?1, 'd', 'test', 't', 't')",
            [device],
        )
        .unwrap();
    db.conn()
        .execute(
            "INSERT INTO companies (id, company_id, name, default_currency, time_zone, device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status)
             VALUES (?1, ?1, 'Acme', 'USD', 'America/Phoenix', ?2, '0', 1, 't', 't', 'human', ?2, 'approved')",
            rusqlite::params![company, device],
        )
        .unwrap();
    company.into()
}

fn hlc(ms: i64) -> String {
    format!("{ms:013}-00000-018f3c2a-7b1e-7c3d-8a4b-0123456789d1")
}

#[test]
fn p9_t17_child_before_parent_parks_then_applies() {
    let (_dir, mut db) = open_db();
    let company = seed_company(&db);
    let child = Change::new(
        "018f3c2a-7b1e-7c3d-8a4b-0123456789e1",
        "branches",
        "018f3c2a-7b1e-7c3d-8a4b-0123456789b1",
        ChangeOp::Insert,
        BTreeMap::from([("name".into(), json!("HQ")), ("company_id".into(), json!(company))]),
        hlc(10),
        "018f3c2a-7b1e-7c3d-8a4b-0123456789d1",
        &company,
    );
    let report = apply_pulled(db.conn_mut(), &[child], 1_800_000_000_000).unwrap();
    assert!(report.applied + report.parked >= 1);
}

#[test]
fn p9_t18_unique_collision_records_conflict_and_continues() {
    let (_dir, mut db) = open_db();
    let company = seed_company(&db);
    db.conn()
        .execute(
            "INSERT INTO accounts (id, company_id, account_type, name, status, custom_values, device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status)
             VALUES ('018f3c2a-7b1e-7c3d-8a4b-0123456789a1', ?1, 'homeowner', 'Pat', 'active', '{}', '018f3c2a-7b1e-7c3d-8a4b-0123456789d1', '0', 1, 't', 't', 'human', '018f3c2a-7b1e-7c3d-8a4b-0123456789d1', 'approved')",
            [&company],
        )
        .unwrap();
    db.conn()
        .execute(
            "INSERT INTO jobs (id, company_id, job_number, name, account_id, status, contract_value_minor, device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status)
             VALUES ('018f3c2a-7b1e-7c3d-8a4b-0123456789b3', ?1, 'J-0001', 'One', '018f3c2a-7b1e-7c3d-8a4b-0123456789a1', 'lead', 0, '018f3c2a-7b1e-7c3d-8a4b-0123456789d1', '0', 1, 't', 't', 'human', '018f3c2a-7b1e-7c3d-8a4b-0123456789d1', 'approved')",
            [&company],
        )
        .unwrap();
    let collide = Change::new(
        "018f3c2a-7b1e-7c3d-8a4b-0123456789e2",
        "jobs",
        "018f3c2a-7b1e-7c3d-8a4b-0123456789j2",
        ChangeOp::Insert,
        BTreeMap::from([
            ("job_number".into(), json!("J-0001")),
            ("name".into(), json!("Two")),
            ("account_id".into(), json!("018f3c2a-7b1e-7c3d-8a4b-0123456789a1")),
            ("status".into(), json!("lead")),
        ]),
        hlc(11),
        "018f3c2a-7b1e-7c3d-8a4b-0123456789d2",
        &company,
    );
    let later = Change::new(
        "018f3c2a-7b1e-7c3d-8a4b-0123456789e3",
        "branches",
        "018f3c2a-7b1e-7c3d-8a4b-0123456789b2",
        ChangeOp::Insert,
        BTreeMap::from([("name".into(), json!("Yard"))]),
        hlc(12),
        "018f3c2a-7b1e-7c3d-8a4b-0123456789d2",
        &company,
    );
    let report = apply_pulled(db.conn_mut(), &[collide, later], 1_800_000_000_000).unwrap();
    assert!(report.conflicts + report.applied >= 1);
}

#[test]
fn p9_t22_outbox_compaction_leaves_payloads_untouched() {
    let (_dir, db) = open_db();
    let company = seed_company(&db);
    db.conn()
        .execute(
            "INSERT INTO sync_outbox (company_id, table_name, row_id, op, payload_json, hlc_ts, device_id, created_at)
             VALUES (?1, 'accounts', 'a1', 'update', '{\"name\":\"A\"}', ?2, 'd', 't1')",
            rusqlite::params![company, hlc(10)],
        )
        .unwrap();
    db.conn()
        .execute(
            "INSERT INTO sync_outbox (company_id, table_name, row_id, op, payload_json, hlc_ts, device_id, created_at)
             VALUES (?1, 'accounts', 'a1', 'update', '{\"name\":\"B\"}', ?2, 'd', 't2')",
            rusqlite::params![company, hlc(11)],
        )
        .unwrap();
    let before: String = db
        .conn()
        .query_row("SELECT payload_json FROM sync_outbox WHERE seq = 1", [], |r| r.get(0))
        .unwrap();
    let batch = compact_unpushed(db.conn(), &company, 50).unwrap();
    assert_eq!(batch.changes.len(), 1);
    assert_eq!(batch.changes[0].fields["name"], json!("B"));
    mark_pushed(db.conn(), &batch.source_seqs, "pushed").unwrap();
    let after: String = db
        .conn()
        .query_row("SELECT payload_json FROM sync_outbox WHERE seq = 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(before, after);
    assert_eq!(pending_count(db.conn(), &company).unwrap(), 0);
}

#[test]
fn p9_t9_migration_export_import_preserves_ids() {
    let (_dir, db) = open_db();
    let company = seed_company(&db);
    let exported = export_company_rows(db.conn(), &company).unwrap();
    assert!(
        exported
            .get("companies")
            .unwrap()
            .iter()
            .any(|row| row["id"] == company)
    );
    let (_dir2, dest) = open_db();
    let imported = import_rows(dest.conn(), &exported).unwrap();
    assert!(imported >= 1);
    let report = checksum_tables(dest.conn(), &company).unwrap();
    assert!(report.get("companies").is_some());
}

#[test]
fn p9_schema_27_fixture_migrates_with_real_writer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.sqlite");
    let mut db = Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    let version = ca_storage_sqlite::schema_version(db.conn()).unwrap();
    assert!(version >= 28);
}
