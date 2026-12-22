//! Phase 10 PostgreSQL schema tests.

use ca_storage_core::Store;
use ca_storage_pg::PgStore;

fn pg_url() -> Option<String> {
    std::env::var("CA_PG_APP_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var("CA_PG_URL").ok().filter(|v| !v.is_empty()))
}

#[test]
fn p10_pg_schema_31() {
    let Some(url) = std::env::var("CA_PG_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(pg_url)
    else {
        eprintln!("skipping PostgreSQL tests: CA_PG_URL is not set");
        return;
    };
    let mut store = PgStore::connect(&url).unwrap();
    store.migrate().unwrap();
    let health = store.health().unwrap();
    assert!(health.schema_version >= 31);
}
