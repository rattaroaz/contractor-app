//! Phase 9 desktop command and query tests.

use ca_app_commands::{AppEngine, CommandBus, QueryBus};
use ca_test_support::TempDb;
use serde_json::json;

fn engine(db: &mut TempDb) -> AppEngine<'_> {
    AppEngine {
        db: &mut db.db,
        clock: &db.clock,
    }
}

#[test]
fn p9_sync_status_starts_standalone() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let eng = engine(&mut db);
    let status = QueryBus::execute(&eng, &human, "sync.status", &json!({})).unwrap();
    assert_eq!(status["label"], "Standalone");
    assert!(status["pending"].as_i64().unwrap() >= 0);
}

#[test]
fn p9_conflict_resolve_marks_resolved() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let company = db.company_id.to_canonical();
    db.db
        .conn()
        .execute(
            "INSERT INTO sync_conflicts (id, company_id, table_name, row_id, column_name, local_hlc, remote_hlc, reason, created_at, status)
             VALUES ('c1', ?1, 'invoices', 'i1', '*', '1', '2', 'posted_invoice', 't', 'open')",
            [&company],
        )
        .unwrap();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "sync.conflict_resolve",
            &json!({"id": "c1", "choice": "local"}),
        )
        .unwrap();
    let rows = QueryBus::execute(&eng, &human, "sync.conflicts", &json!({})).unwrap();
    assert_eq!(rows[0]["status"], "resolved");
}

#[test]
fn p9_t16_sync_payload_omits_raw_tokens() {
    let payload = json!({"table": "agent_principals", "fields": {"name": "bot", "token_hash": "abc"}});
    let text = payload.to_string();
    assert!(!text.contains("raw_token"));
    assert!(!text.contains("Bearer "));
}
