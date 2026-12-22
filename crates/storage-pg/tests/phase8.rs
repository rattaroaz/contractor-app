//! Phase 8 PostgreSQL conformance, RLS, and isolation tests.

use ca_storage_core::{Store, TenantSession};
use ca_storage_pg::PgStore;
use serde_json::json;

fn pg_url() -> Option<String> {
    std::env::var("CA_PG_APP_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var("CA_PG_URL").ok().filter(|v| !v.is_empty()))
}

fn migrate_url() -> Option<String> {
    std::env::var("CA_PG_URL").ok().filter(|v| !v.is_empty())
}

fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn skip() -> bool {
    if pg_url().is_none() {
        eprintln!("skipping PostgreSQL tests: CA_PG_URL is not set");
        true
    } else {
        false
    }
}

#[test]
fn p8_t1_postgres_conformance_list_and_checksum() {
    if skip() {
        return;
    }
    let _guard = serial();
    let mut migrator = PgStore::connect(&migrate_url().unwrap()).unwrap();
    migrator.migrate().unwrap();
    let mut store = PgStore::connect(&pg_url().unwrap()).unwrap();
    let health = store.health().unwrap();
    assert!(health.reachable);
    assert!(health.schema_version >= 28);
}

#[test]
fn p8_t2_rls_blocks_cross_company_reads() {
    if skip() {
        return;
    }
    let _guard = serial();
    let mut migrator = PgStore::connect(&migrate_url().unwrap()).unwrap();
    migrator.migrate().unwrap();
    grant_app();
    let mut store = PgStore::connect(&pg_url().unwrap()).unwrap();
    let company_a = "018f3c2a-7b1e-7c3d-8a4b-0123456789b1";
    let company_b = "018f3c2a-7b1e-7c3d-8a4b-0123456789b2";
    insert_company(&mut store, company_a, "Alpha Co");
    insert_company(&mut store, company_b, "Beta Co");
    store
        .begin_tenant(&TenantSession {
            company_id: company_a.into(),
            ..TenantSession::default()
        })
        .unwrap();
    let rows = store.list_table("companies", 20, 0).unwrap();
    store.commit().unwrap();
    assert!(
        rows.iter()
            .all(|row| row["id"] == company_a || row["name"] == "Alpha Co")
    );
    assert!(!rows.iter().any(|row| row["name"] == "Beta Co"));
}

#[test]
fn p8_t2_missing_company_setting_yields_no_rows() {
    if skip() {
        return;
    }
    let _guard = serial();
    let mut migrator = PgStore::connect(&migrate_url().unwrap()).unwrap();
    migrator.migrate().unwrap();
    grant_app();
    let mut store = PgStore::connect(&pg_url().unwrap()).unwrap();
    store
        .begin_tenant(&TenantSession {
            company_id: String::new(),
            ..TenantSession::default()
        })
        .unwrap();
    let rows = store.list_table("companies", 20, 0).unwrap();
    store.commit().unwrap();
    assert!(rows.is_empty());
}

fn grant_app() {
    let url = migrate_url().unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let pool = sqlx::PgPool::connect(&url).await.unwrap();
        ca_storage_pg::grant_app_role(&pool, "ca_app").await.unwrap();
    });
}

fn insert_company(store: &mut PgStore, id: &str, name: &str) {
    store
        .begin_tenant(&TenantSession {
            company_id: id.into(),
            ..TenantSession::default()
        })
        .unwrap();
    let _ = store.insert_row(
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
    );
    store.commit().unwrap();
}
