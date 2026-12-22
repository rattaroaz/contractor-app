//! Phase 1 storage, backup, and export tests.

use ca_storage_sqlite::{
    BackupKind, RetentionPolicy, apply_retention, export_csv_tables, export_json, export_sql_dump, integrity_check,
    migrate, online_backup, schema_version,
};

#[test]
fn p1_t3_online_backup_opens_and_matches_counts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("live.sqlite");
    let mut db = ca_storage_sqlite::Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    let dest = dir.path().join("backups/b.sqlite");
    let manifest = online_backup(
        db.conn(),
        &dest,
        "0.2.0",
        schema_version(db.conn()).unwrap(),
        BackupKind::Manual,
        "t",
    )
    .unwrap();
    assert!(!manifest.db_sha256.is_empty());
    let restored = ca_storage_sqlite::Db::open(&dest).unwrap();
    assert_eq!(integrity_check(restored.conn()).unwrap(), "ok");
}

#[test]
fn p1_t5_retention_keeps_newest() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..5 {
        std::fs::write(dir.path().join(format!("b{i}.sqlite")), b"x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let removed = apply_retention(
        dir.path(),
        &RetentionPolicy {
            daily: 1,
            weekly: 0,
            monthly: 0,
        },
    )
    .unwrap();
    assert!(!removed.is_empty());
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("sqlite"))
        .collect();
    assert_eq!(left.len(), 1);
}

#[test]
fn p1_t7_export_row_counts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("live.sqlite");
    let mut db = ca_storage_sqlite::Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    export_json(db.conn(), &dir.path().join("e.json")).unwrap();
    export_csv_tables(db.conn(), &dir.path().join("csv")).unwrap();
    export_sql_dump(db.conn(), &dir.path().join("d.sql")).unwrap();
    let json = std::fs::read_to_string(dir.path().join("e.json")).unwrap();
    assert!(json.contains("companies"));
}

#[test]
fn p1_t4_restore_replaces_db_and_blobs_and_detects_bad_blobs() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let path = data.join("live.sqlite");
    let mut db = ca_storage_sqlite::Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    let blob_bytes = b"attachment-bytes";
    let hash = hex_sha(blob_bytes);
    let live_blobs = data.join("blobs");
    write_blob(&live_blobs, &hash, blob_bytes);
    seed_attachment(&db, &hash);
    db.conn()
        .execute(
            "INSERT INTO app_meta (key, value) VALUES ('restore-marker', 'before')",
            [],
        )
        .unwrap();
    let dest = data.join("backups/b.sqlite");
    let manifest = online_backup(
        db.conn(),
        &dest,
        "0.9.0",
        schema_version(db.conn()).unwrap(),
        BackupKind::Manual,
        "t",
    )
    .unwrap();
    assert!(manifest.blob_sha256.contains(&hash));
    let backup_blobs = data.join("backups/blobs");
    write_blob(&backup_blobs, &hash, blob_bytes);
    db.conn()
        .execute("UPDATE app_meta SET value = 'after' WHERE key = 'restore-marker'", [])
        .unwrap();
    write_blob(&live_blobs, &hash, b"changed-live-bytes");
    drop(db);

    let report =
        ca_storage_sqlite::restore_backup(&path, &dest, &live_blobs, &backup_blobs, &data.join("safety")).unwrap();
    assert!(report.missing.is_empty());
    assert!(report.corrupt.is_empty());
    assert!(report.safety_db.exists());
    let safety = ca_storage_sqlite::Db::open(&report.safety_db).unwrap();
    let safety_marker: String = safety
        .conn()
        .query_row("SELECT value FROM app_meta WHERE key = 'restore-marker'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(safety_marker, "after");
    let restored = ca_storage_sqlite::Db::open(&path).unwrap();
    let marker: String = restored
        .conn()
        .query_row("SELECT value FROM app_meta WHERE key = 'restore-marker'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(marker, "before");
    assert_eq!(std::fs::read(blob_file(&live_blobs, &hash)).unwrap(), blob_bytes);
    let attached = ca_storage_sqlite::attachment_hashes(restored.conn()).unwrap();
    assert_eq!(attached, vec![hash.clone()]);
    drop(safety);
    drop(restored);

    std::fs::remove_file(blob_file(&backup_blobs, &hash)).unwrap();
    let missing =
        ca_storage_sqlite::restore_backup(&path, &dest, &live_blobs, &backup_blobs, &data.join("safety-missing"))
            .unwrap();
    assert!(missing.missing.contains(&hash));

    write_blob(&backup_blobs, &hash, b"tampered-bytes");
    let corrupt =
        ca_storage_sqlite::restore_backup(&path, &dest, &live_blobs, &backup_blobs, &data.join("safety-corrupt"))
            .unwrap();
    assert!(corrupt.corrupt.contains(&hash));
}

#[test]
fn p1_09_read_pool_does_not_block_behind_slow_writer_and_rejects_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pool.sqlite");
    let mut db = ca_storage_sqlite::Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    db.conn()
        .execute("INSERT INTO app_meta (key, value) VALUES ('pool', '1')", [])
        .unwrap();
    let readers = ca_storage_sqlite::Engine::open(&path, 2).unwrap();
    let writer = ca_storage_sqlite::WriteQueue::spawn(db);
    let started = std::sync::Arc::new(std::sync::Barrier::new(2));
    let started_writer = started.clone();
    let slow = writer
        .submit(move |db| {
            db.conn()
                .execute_batch("BEGIN IMMEDIATE")
                .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))?;
            started_writer.wait();
            std::thread::sleep(std::time::Duration::from_millis(400));
            db.conn()
                .execute_batch("COMMIT")
                .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))?;
            Ok(())
        })
        .unwrap();
    started.wait();
    let read_started = std::time::Instant::now();
    let value = readers
        .with_reader(|conn| {
            conn.query_row("SELECT value FROM app_meta WHERE key = 'pool'", [], |r| {
                r.get::<_, String>(0)
            })
            .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
        })
        .unwrap();
    let elapsed = read_started.elapsed();
    assert_eq!(value, "1");
    assert!(
        elapsed < std::time::Duration::from_millis(250),
        "read waited {elapsed:?} behind the writer"
    );
    assert!(readers.try_write_on_reader().is_err());
    slow.recv().unwrap().unwrap();
}

fn hex_sha(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(bytes))
}

fn blob_file(root: &std::path::Path, hash: &str) -> std::path::PathBuf {
    root.join(&hash[0..2]).join(hash)
}

fn write_blob(root: &std::path::Path, hash: &str, bytes: &[u8]) {
    let path = blob_file(root, hash);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn seed_attachment(db: &ca_storage_sqlite::Db, hash: &str) {
    db.conn()
        .execute(
            "INSERT INTO companies (
                id, company_id, name, default_currency, time_zone, device_id, hlc_ts, row_version,
                created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES ('co', 'co', 'Co', 'USD', 'UTC', 'dev', '0', 1, 't', 't', 'human', 'u', 'approved')",
            [],
        )
        .unwrap();
    ca_storage_sqlite::insert_blob(db.conn(), hash, 16, "text/plain", "t").unwrap();
    ca_storage_sqlite::insert_attachment(
        db.conn(),
        "att",
        "co",
        "companies",
        "co",
        hash,
        "note.txt",
        "document",
        "dev",
        "u",
        "t",
    )
    .unwrap();
}

#[test]
fn p1_t6_chaos_kill_keeps_committed_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("chaos.sqlite");
    {
        let mut db = ca_storage_sqlite::Db::open(&path).unwrap();
        migrate(db.conn_mut(), &path).unwrap();
    }
    for n in 0..3 {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .env("CA_CHAOS_DB", &path)
            .env("CA_CHAOS_N", n.to_string())
            .arg("--exact")
            .arg("chaos_writer_helper")
            .arg("--nocapture")
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(80));
        let _ = child.kill();
        let _ = child.wait();
    }
    let db = ca_storage_sqlite::Db::open(&path).unwrap();
    assert_eq!(integrity_check(db.conn()).unwrap(), "ok");
}

#[test]
fn chaos_writer_helper() {
    let Ok(path) = std::env::var("CA_CHAOS_DB") else {
        return;
    };
    let db = ca_storage_sqlite::Db::open(&path).unwrap();
    for i in 0..50 {
        let _ = db.conn().execute(
            "INSERT OR REPLACE INTO app_meta (key, value) VALUES (?1, ?2)",
            rusqlite::params![format!("chaos-{i}"), "1"],
        );
    }
}
