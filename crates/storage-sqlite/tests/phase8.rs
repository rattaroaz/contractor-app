//! Phase 8 SQLite server backend tests.

use std::path::Path;

use ca_storage_core::{Store, TenantSession};
use ca_storage_sqlite::{ServerLock, SqliteStore, refuse_network_path_with_mock};
use serde_json::json;

#[test]
fn p8_t3_sqlite_isolation_hides_other_company() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("server.sqlite");
    let mut store = SqliteStore::open(&path).unwrap();
    store.migrate().unwrap();
    let company_a = "018f3c2a-7b1e-7c3d-8a4b-0123456789a1";
    let company_b = "018f3c2a-7b1e-7c3d-8a4b-0123456789a2";
    insert_company(&mut store, company_a, "A");
    insert_company(&mut store, company_b, "B");
    store
        .begin_tenant(&TenantSession {
            company_id: company_a.into(),
            user_id: "u".into(),
            role: "Owner/Admin".into(),
            branch_scope: String::new(),
        })
        .unwrap();
    let rows = store.list_table("companies", 10, 0).unwrap();
    store.commit().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "A");
}

#[test]
fn p8_t8_refuses_network_fs_and_second_lock() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("server.sqlite");
    let err = refuse_network_path_with_mock(&path, Some("nfs")).unwrap_err();
    assert!(err.to_string().contains("network filesystem") || err.to_string().contains("nfs"));
    let _lock = ServerLock::acquire(&path).unwrap();
    let second = ServerLock::acquire(&path);
    assert!(second.is_err());
}

#[test]
fn p8_t6_audit_append_only_and_hash_chain() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("server.sqlite");
    let mut store = SqliteStore::open(&path).unwrap();
    store.migrate().unwrap();
    let db = ca_storage_sqlite::Db::open(&path).unwrap();
    let prev = "";
    let payload = "login|r1|{}";
    let hash = ca_security_hash(prev, payload);
    db.conn()
        .execute(
            "INSERT INTO audit_events (company_id, event_kind, actor_type, request_id, detail_json, prev_hash, entry_hash, created_at)
             VALUES (NULL, 'login', 'human', 'r1', '{}', ?1, ?2, '2026-12-20T00:00:00.000Z')",
            rusqlite::params![prev, hash],
        )
        .unwrap();
    let update = db.conn().execute("UPDATE audit_events SET event_kind = 'x'", []);
    assert!(update.is_err());
    let delete = db.conn().execute("DELETE FROM audit_events", []);
    assert!(delete.is_err());
}

fn insert_company(store: &mut SqliteStore, id: &str, name: &str) {
    store
        .begin_tenant(&TenantSession {
            company_id: id.into(),
            user_id: "u".into(),
            role: "Owner/Admin".into(),
            branch_scope: String::new(),
        })
        .unwrap();
    store
        .insert_row(
            "companies",
            &json!({
                "id": id,
                "company_id": id,
                "name": name,
                "default_currency": "USD",
                "time_zone": "America/Phoenix",
                "device_id": "018f3c2a-7b1e-7c3d-8a4b-0123456789d1",
                "hlc_ts": "0",
                "row_version": 1,
                "created_at": "2026-12-20T00:00:00.000Z",
                "updated_at": "2026-12-20T00:00:00.000Z",
                "actor_type": "human",
                "actor_id": "018f3c2a-7b1e-7c3d-8a4b-0123456789d1",
                "approval_status": "approved"
            }),
        )
        .unwrap();
    store.commit().unwrap();
}

fn ca_security_hash(prev: &str, entry: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(prev.as_bytes());
    hasher.update(b"|");
    hasher.update(entry.as_bytes());
    hex::encode(hasher.finalize())
}

#[test]
fn p8_sqlite_store_opens_local_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ok.sqlite");
    assert!(refuse_network_path_with_mock(Path::new(&path), None).is_ok());
}
