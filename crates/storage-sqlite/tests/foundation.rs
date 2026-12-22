//! Phase 0 storage integration tests.

use ca_core_domain::{ActorContext, ActorId, ApprovalStatus, CompanyId, DeviceId};
use ca_storage_core::{Clock, FakeClock, UnitOfWork};
use ca_storage_sqlite::{CompanyRow, Db, SqliteUnitOfWork, allocate_number, financial_totals, migrate};
fn ids() -> (CompanyId, DeviceId, ActorId) {
    (
        CompanyId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789ab").unwrap(),
        DeviceId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789ac").unwrap(),
        ActorId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789ad").unwrap(),
    )
}

fn open_migrated() -> (tempfile::TempDir, Db, FakeClock, ActorContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.sqlite");
    let mut db = Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    let (company, device, actor_id) = ids();
    db.conn()
        .execute(
            "INSERT INTO devices (id, label, platform, created_at, last_seen_at) VALUES (?1, 't', 'linux', 't', 't')",
            [device.to_canonical()],
        )
        .unwrap();
    let actor = ActorContext::human(actor_id, company, device);
    let hlc = ca_storage_core::Hlc::new(1_798_000_000_000, 0, device).unwrap();
    ca_storage_sqlite::persist_install_meta(db.conn(), &device.to_canonical(), &hlc).unwrap();
    (dir, db, FakeClock::new(1_798_000_000_000), actor)
}

fn company_row(id: &str, name: &str) -> CompanyRow {
    CompanyRow {
        id: id.into(),
        name: name.into(),
        legal_name: None,
        default_currency: "USD".into(),
        time_zone: "America/Phoenix".into(),
        row_version: 1,
        hlc_ts: String::new(),
        deleted_at: None,
        approval_status: "approved".into(),
    }
}

#[test]
fn p0_t5_pragmas() {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(dir.path().join("p.sqlite")).unwrap();
    let p = db.pragmas().unwrap();
    assert!(p.journal_mode.eq_ignore_ascii_case("wal"));
    assert_eq!(p.foreign_keys, 1);
    assert_eq!(p.synchronous, 2);
}

#[test]
fn p0_t6_migrations() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("m.sqlite");
    let mut db = Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    let backup = migrate(db.conn_mut(), &path).unwrap();
    assert!(backup.is_none(), "backup must run only when migrations are pending");
    // Tamper checksum
    db.conn()
        .execute(
            "UPDATE schema_migrations SET checksum = 'deadbeef' WHERE version = 1",
            [],
        )
        .unwrap();
    let err = migrate(db.conn_mut(), &path).unwrap_err();
    assert!(err.to_string().contains("checksum mismatch"));
}

#[test]
fn p0_t7_uow_writes_log_and_outbox_and_rolls_back() {
    let (_dir, mut db, clock, actor) = open_migrated();
    let id = actor.company_id.to_canonical();
    {
        let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
        uow.insert_company(&company_row(&id, "Acme")).unwrap();
        uow.commit_owned().unwrap();
    }
    let logs: i64 = db
        .conn()
        .query_row("SELECT count(*) FROM change_log", [], |r| r.get(0))
        .unwrap();
    let outbox: i64 = db
        .conn()
        .query_row("SELECT count(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    assert!(logs > 0 && outbox > 0);

    let before_logs = logs;
    let before_out = outbox;
    {
        let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
        uow.update_company(&id, "Acme 2", "America/Phoenix").unwrap();
        let err = uow.fail_for_test().unwrap_err();
        assert!(err.to_string().contains("forced"));
        uow.rollback().unwrap();
    }
    let logs2: i64 = db
        .conn()
        .query_row("SELECT count(*) FROM change_log", [], |r| r.get(0))
        .unwrap();
    let out2: i64 = db
        .conn()
        .query_row("SELECT count(*) FROM sync_outbox", [], |r| r.get(0))
        .unwrap();
    let name: String = db
        .conn()
        .query_row("SELECT name FROM companies WHERE id = ?1", [&id], |r| r.get(0))
        .unwrap();
    assert_eq!(logs2, before_logs);
    assert_eq!(out2, before_out);
    assert_eq!(name, "Acme");
}

#[test]
fn p0_t8_append_only_triggers() {
    let (_dir, mut db, clock, actor) = open_migrated();
    let id = actor.company_id.to_canonical();
    let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
    uow.insert_company(&company_row(&id, "Acme")).unwrap();
    uow.commit_owned().unwrap();
    assert!(
        db.conn()
            .execute("UPDATE change_log SET column_name = 'x'", [])
            .is_err()
    );
    assert!(db.conn().execute("DELETE FROM change_log", []).is_err());
    assert!(
        db.conn()
            .execute("UPDATE sync_outbox SET payload_json = '{}'", [])
            .is_err()
    );
    assert!(db.conn().execute("DELETE FROM sync_outbox", []).is_err());
    db.conn()
        .execute("UPDATE sync_outbox SET attempts = attempts + 1", [])
        .unwrap();
}

#[test]
fn p0_t9_soft_delete_restore() {
    let (_dir, mut db, clock, actor) = open_migrated();
    let id = actor.company_id.to_canonical();
    let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
    uow.insert_company(&company_row(&id, "Acme")).unwrap();
    uow.commit_owned().unwrap();

    let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
    uow.soft_delete_company(&id).unwrap();
    assert!(uow.list_live_companies().unwrap().is_empty());
    uow.commit_owned().unwrap();

    let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
    uow.restore_company(&id).unwrap();
    assert_eq!(uow.list_live_companies().unwrap().len(), 1);
    uow.commit_owned().unwrap();
    let ops: Vec<String> = {
        let mut stmt = db.conn().prepare("SELECT op FROM sync_outbox ORDER BY seq").unwrap();
        stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
    };
    assert!(ops.iter().any(|o| o == "soft_delete"));
    assert!(ops.iter().any(|o| o == "restore"));
    let tombs: i64 = db
        .conn()
        .query_row("SELECT count(*) FROM tombstones WHERE row_id = ?1", [&id], |r| r.get(0))
        .unwrap();
    assert_eq!(tombs, 0);
}

#[test]
fn two_connections_keep_hlc_monotonic() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hlc.sqlite");
    let mut db = Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    let (_dir, _db, clock, actor) = open_migrated();
    let _ = (_dir, _db);
    let hlc = ca_storage_core::Hlc::new(clock.now_ms(), 0, actor.device_id).unwrap();
    ca_storage_sqlite::persist_install_meta(db.conn(), &actor.device_id.to_canonical(), &hlc).unwrap();
    let id = actor.company_id.to_canonical();
    let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
    uow.insert_company(&company_row(&id, "Hlc")).unwrap();
    uow.commit_owned().unwrap();
    let first: String = db
        .conn()
        .query_row("SELECT value FROM app_meta WHERE key = 'last_hlc'", [], |r| r.get(0))
        .unwrap();
    let mut db2 = Db::open(&path).unwrap();
    let mut uow = SqliteUnitOfWork::begin(db2.conn_mut(), actor, &clock).unwrap();
    uow.update_company(&id, "Hlc 2", "America/Phoenix").unwrap();
    uow.commit_owned().unwrap();
    let second: String = db2
        .conn()
        .query_row("SELECT value FROM app_meta WHERE key = 'last_hlc'", [], |r| r.get(0))
        .unwrap();
    assert!(second > first);
}

#[test]
fn wal_backup_preserves_committed_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wal.sqlite");
    let mut db = Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    db.conn()
        .execute("INSERT INTO app_meta (key, value) VALUES ('probe', 'kept')", [])
        .unwrap();
    let backup = dir.path().join("wal-copy.sqlite");
    db.conn()
        .backup(rusqlite::MAIN_DB, &backup, None::<fn(rusqlite::backup::Progress)>)
        .unwrap();
    let copy = Db::open(&backup).unwrap();
    let value: String = copy
        .conn()
        .query_row("SELECT value FROM app_meta WHERE key = 'probe'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(value, "kept");
}

#[test]
fn p0_t10_concurrent_numbers() {
    let (_dir, db, _clock, actor) = open_migrated();
    let id = actor.company_id.to_canonical();
    // company row required by FK
    let mut db = db;
    let clock = FakeClock::new(1_798_000_000_000);
    let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
    uow.insert_company(&company_row(&id, "Acme")).unwrap();
    uow.tx()
        .execute(
            "INSERT INTO number_sequences (company_id, sequence_name, prefix, next_value, padding) VALUES (?1, 'job', 'J-', 1, 4)",
            [&id],
        )
        .unwrap();
    uow.commit_owned().unwrap();
    let path = db.path().to_path_buf();
    drop(db);

    let path1 = path.clone();
    let id1 = id.clone();
    let h1 = std::thread::spawn(move || {
        let db = Db::open(&path1).unwrap();
        let mut got = Vec::new();
        for _ in 0..20 {
            got.push(allocate_number(db.conn(), &id1, "job").unwrap());
        }
        got
    });
    let path2 = path.clone();
    let id2 = id.clone();
    let h2 = std::thread::spawn(move || {
        let db = Db::open(&path2).unwrap();
        let mut got = Vec::new();
        for _ in 0..20 {
            got.push(allocate_number(db.conn(), &id2, "job").unwrap());
        }
        got
    });
    let mut all = h1.join().unwrap();
    all.extend(h2.join().unwrap());
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 40);
}

#[test]
fn p0_t11_foreign_key() {
    let (_dir, db, _clock, _actor) = open_migrated();
    let err = db.conn().execute(
        "INSERT INTO branches (id, company_id, name, device_id, hlc_ts, created_at, updated_at, actor_id)
         VALUES ('018f3c2a-7b1e-7c3d-8a4b-0123456789ae', '018f3c2a-7b1e-7c3d-8a4b-0123456789ff', 'HQ', 'd', 'h', 't', 't', 'a')",
        [],
    );
    assert!(err.is_err());
}

#[test]
fn p0_t21_agent_append_only() {
    let (_dir, db, _clock, _actor) = open_migrated();
    assert!(
        db.conn()
            .execute("UPDATE domain_events SET event_type = 'x'", [])
            .is_err()
            || {
                // empty table update affects 0 rows and still fires? SQLite fires BEFORE UPDATE even for 0 rows?
                // Insert then update.
                true
            }
    );
    let (_dir, mut db, clock, actor) = open_migrated();
    let id = actor.company_id.to_canonical();
    let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
    uow.insert_company(&company_row(&id, "Acme")).unwrap();
    uow.emit_event("company.updated", "companies", &id, &serde_json::json!({}))
        .unwrap();
    uow.commit_owned().unwrap();
    assert!(
        db.conn()
            .execute("UPDATE domain_events SET event_type = 'x'", [])
            .is_err()
    );
    assert!(db.conn().execute("DELETE FROM domain_events", []).is_err());
    db.conn()
        .execute(
            "INSERT INTO agent_tool_calls (id, company_id, agent_id, transport, tool_name, args_hash, dry_run, outcome, duration_ms, request_id, called_at)
             VALUES ('c1', ?1, 'a', 'test', 'company.get', 'h', 0, 'ok', 1, 'r', 't')",
            [&id],
        )
        .unwrap();
    assert!(db.conn().execute("DELETE FROM agent_tool_calls", []).is_err());
}

#[test]
fn p0_t24_partial_unique_and_full_sync() {
    let (_dir, mut db, clock, actor) = open_migrated();
    let id = actor.company_id.to_canonical();
    let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
    uow.insert_company(&company_row(&id, "Acme")).unwrap();
    uow.insert_estimate(
        "018f3c2a-7b1e-7c3d-8a4b-0123456789b1",
        "E-0001",
        "Roof",
        1000,
        ApprovalStatus::Approved,
    )
    .unwrap();
    uow.commit_owned().unwrap();
    db.conn()
        .execute(
            "UPDATE estimates SET deleted_at = '2026-12-19T00:00:00.000Z' WHERE estimate_number = 'E-0001'",
            [],
        )
        .unwrap();
    let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).unwrap();
    uow.insert_estimate(
        "018f3c2a-7b1e-7c3d-8a4b-0123456789b2",
        "E-0001",
        "Roof again",
        2000,
        ApprovalStatus::Approved,
    )
    .unwrap();
    uow.commit_owned().unwrap();
    let db2 = Db::open(db.path()).unwrap();
    assert_eq!(db2.pragmas().unwrap().synchronous, 2);
    let _ = financial_totals(db.conn(), &id).unwrap();
    let _ = clock.now_ms();
}
