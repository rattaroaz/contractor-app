//! Phase 11 schema refusal and pre-migration backup.

use ca_storage_sqlite::{migrate, refuse_newer_schema, schema_version};

#[test]
fn p11_09_pre_migrate_backup_and_newer_schema_refuse() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.sqlite");
    let mut db = ca_storage_sqlite::Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    assert_eq!(schema_version(db.conn()).unwrap(), 30);
    db.conn()
        .execute(
            "INSERT INTO schema_migrations (version, name, checksum, applied_at) VALUES (42, 'later.sql', 'x', 't')",
            [],
        )
        .unwrap();
    let err = refuse_newer_schema(db.conn()).unwrap_err().to_string();
    assert!(err.contains("schema 42"), "{err}");
    let err = migrate(db.conn_mut(), &path).unwrap_err().to_string();
    assert!(err.contains("Upgrade Contractor App"), "{err}");
}
