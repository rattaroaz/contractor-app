//! Phase 9 PostgreSQL sync schema tests.

use ca_storage_core::Store;
use ca_storage_pg::PgStore;

fn pg_url() -> Option<String> {
    std::env::var("CA_PG_APP_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var("CA_PG_URL").ok().filter(|v| !v.is_empty()))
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
fn p9_pg_schema_29_and_server_changes() {
    if skip() {
        return;
    }
    let url = std::env::var("CA_PG_URL").unwrap_or_else(|_| pg_url().unwrap());
    let mut store = PgStore::connect(&url).unwrap();
    store.migrate().unwrap();
    let health = store.health().unwrap();
    assert!(health.schema_version >= 29);
}
