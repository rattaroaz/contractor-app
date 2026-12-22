//! Phase 2 CRM, jobs, search, import, and MCP-facing command tests.

use ca_app_commands::{AppEngine, CommandBus, QueryBus, approve_proposal};
use ca_core_domain::{ActorContext, ActorId, ActorLimits, ActorType, ScopeSet};
use ca_storage_sqlite::migrate;
use ca_test_support::TempDb;
use serde_json::json;

fn engine(db: &mut TempDb) -> AppEngine<'_> {
    AppEngine {
        db: &mut db.db,
        clock: &db.clock,
    }
}

fn agent_ids(company_id: ca_core_domain::CompanyId, device_id: ca_core_domain::DeviceId) -> ActorContext {
    ActorContext {
        actor_type: ActorType::Agent,
        actor_id: ActorId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789b9").unwrap(),
        company_id,
        device_id,
        scopes: ScopeSet {
            allow: vec!["*".into()],
            deny: vec![],
        },
        limits: ActorLimits::default(),
        dry_run: false,
        idempotency_key: None,
        request_id: "phase2".into(),
    }
}

fn seed_agent(db: &TempDb) {
    db.db
        .conn()
        .execute(
            "INSERT OR IGNORE INTO agent_principals (
                id, company_id, name, kind, status, created_by_user_id, default_approval_mode,
                device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, 'agent', 'local_mcp', 'active', ?3, 'policy', ?4, '0', 1, 't', 't', 'human', ?3, 'approved')",
            rusqlite::params![
                "018f3c2a-7b1e-7c3d-8a4b-0123456789b9",
                db.company_id.to_canonical(),
                db.user_id.to_canonical(),
                db.device_id.to_canonical()
            ],
        )
        .unwrap();
}

#[test]
fn p2_t2_duplicates_and_merge_repoint() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "crm.propose_account",
            &json!({"name": "Alpha", "phone": "602-555-0100", "email": "a@example.com"}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "crm.propose_account",
            &json!({"name": "Alpha Copy", "phone": "(602) 555-0100", "email": "A@example.com"}),
        )
        .unwrap();
    let dups = QueryBus::execute(
        &eng,
        &human,
        "crm.check_duplicates",
        &json!({"phone": "6025550100", "email": "a@example.com"}),
    )
    .unwrap();
    assert!(dups["matches"].as_array().unwrap().len() >= 2);
    let accounts = QueryBus::execute(&eng, &human, "crm.list_accounts", &json!({})).unwrap();
    let surviving = accounts[0]["id"].as_str().unwrap().to_string();
    let duplicate = accounts[1]["id"].as_str().unwrap().to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "crm.propose_contact",
            &json!({"first_name": "Pat", "last_name": "Lee", "account_id": duplicate}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "crm.merge",
            &json!({"surviving_id": surviving, "duplicate_id": duplicate}),
        )
        .unwrap();
    let contacts = QueryBus::execute(&eng, &human, "crm.list_contacts", &json!({})).unwrap();
    assert_eq!(contacts[0]["account_id"], surviving);
    let live = QueryBus::execute(&eng, &human, "crm.list_accounts", &json!({})).unwrap();
    assert_eq!(live.as_array().unwrap().len(), 1);
}

#[test]
fn p2_t3_writes_create_outbox_and_change_log() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "crm.propose_account", &json!({"name": "Log Co"}))
        .unwrap();
    let logs: i64 = eng
        .db
        .conn()
        .query_row(
            "SELECT count(*) FROM change_log WHERE table_name = 'accounts'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let outbox: i64 = eng
        .db
        .conn()
        .query_row(
            "SELECT count(*) FROM sync_outbox WHERE table_name = 'accounts'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(logs > 0);
    assert!(outbox > 0);
}

#[test]
fn p2_t4_company_scoping() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "crm.propose_account", &json!({"name": "Scoped"}))
        .unwrap();
    let other = "018f3c2a-7b1e-7c3d-8a4b-0123456789aa";
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "company.create_additional",
            &json!({"id": other, "name": "Other Co", "time_zone": "America/Phoenix"}),
        )
        .unwrap();
    let mut other_actor = human.clone();
    other_actor.company_id = ca_core_domain::CompanyId::parse(other).unwrap();
    let listed = QueryBus::execute(&eng, &other_actor, "crm.list_accounts", &json!({})).unwrap();
    assert!(listed.as_array().unwrap().is_empty());
    let search = QueryBus::execute(&eng, &other_actor, "search.global", &json!({"q": "Scoped"})).unwrap();
    assert!(search.as_array().unwrap().is_empty());
}

#[test]
fn p2_t5_stage_history_and_convert() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "crm.propose_lead", &json!({"title": "Roof"}))
        .unwrap();
    let leads = QueryBus::execute(&eng, &human, "crm.list_leads", &json!({})).unwrap();
    let lead_id = leads[0]["id"].as_str().unwrap().to_string();
    let stages = QueryBus::execute(&eng, &human, "crm.list_stages", &json!({})).unwrap();
    let won = stages
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["stage_kind"] == "won")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "crm.propose_stage_change",
            &json!({"id": lead_id, "stage_id": won}),
        )
        .unwrap();
    let history: i64 = eng
        .db
        .conn()
        .query_row(
            "SELECT count(*) FROM lead_stage_history WHERE lead_id = ?1",
            [&lead_id],
            |r| r.get(0),
        )
        .unwrap();
    assert!(history >= 2);
    CommandBus::new()
        .execute(&mut eng, &human, "lead.convert_to_job", &json!({"id": lead_id}))
        .unwrap();
    let jobs = QueryBus::execute(&eng, &human, "jobs.list", &json!({})).unwrap();
    assert_eq!(jobs.as_array().unwrap().len(), 1);
    let linked: String = eng
        .db
        .conn()
        .query_row("SELECT won_job_id FROM leads WHERE id = ?1", [&lead_id], |r| r.get(0))
        .unwrap();
    assert_eq!(linked, jobs[0]["id"].as_str().unwrap());
}

#[test]
fn p2_t6_fts_consistency() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "crm.propose_account",
            &json!({"name": "Searchable Patio"}),
        )
        .unwrap();
    let hits = QueryBus::execute(&eng, &human, "search.global", &json!({"q": "Searchable"})).unwrap();
    assert!(!hits.as_array().unwrap().is_empty());
    let accounts = QueryBus::execute(&eng, &human, "crm.list_accounts", &json!({})).unwrap();
    let id = accounts[0]["id"].as_str().unwrap().to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "crm.update_account",
            &json!({"id": id, "name": "Renamed Patio"}),
        )
        .unwrap();
    let hits = QueryBus::execute(&eng, &human, "search.global", &json!({"q": "Renamed"})).unwrap();
    assert!(!hits.as_array().unwrap().is_empty());
    CommandBus::new()
        .execute(&mut eng, &human, "crm.delete_account", &json!({"id": id}))
        .unwrap();
    let hits = QueryBus::execute(&eng, &human, "search.global", &json!({"q": "Renamed"})).unwrap();
    assert!(hits.as_array().unwrap().is_empty());
    CommandBus::new()
        .execute(&mut eng, &human, "crm.restore_account", &json!({"id": id}))
        .unwrap();
    let hits = QueryBus::execute(&eng, &human, "search.global", &json!({"q": "Renamed"})).unwrap();
    assert!(!hits.as_array().unwrap().is_empty());
}

#[test]
fn p2_t8_stale_check_is_idempotent() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "crm.propose_lead", &json!({"title": "Stale lead"}))
        .unwrap();
    eng.db
        .conn()
        .execute("UPDATE leads SET last_activity_at = '2020-01-01T00:00:00.000Z'", [])
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "crm.stale_check", &json!({}))
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "crm.stale_check", &json!({}))
        .unwrap();
    let tasks: i64 = eng
        .db
        .conn()
        .query_row(
            "SELECT count(*) FROM tasks WHERE stale_lead_id IS NOT NULL AND status = 'open'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tasks, 1);
    let events: i64 = eng
        .db
        .conn()
        .query_row(
            "SELECT count(*) FROM domain_events WHERE event_type = 'lead.stale'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(events, 1);
}

#[test]
fn p2_t9_csv_import_bad_rows_do_not_corrupt() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let mut eng = engine(&mut db);
    let err = CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "import.commit",
            &json!({"kind": "clients", "rows": [{"name": "Good"}, {"phone": "no-name"}]}),
        )
        .unwrap_err();
    assert!(err.message.contains("bad rows"));
    let accounts = QueryBus::execute(&eng, &human, "crm.list_accounts", &json!({})).unwrap();
    assert!(accounts.as_array().unwrap().is_empty());
}

#[test]
fn p2_t11_t12_t14_agent_queries_dry_run_and_staging() {
    let mut db = TempDb::seeded();
    seed_agent(&db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "crm.propose_account", &json!({"name": "Visible"}))
        .unwrap();
    let account_id = QueryBus::execute(&eng, &human, "crm.list_accounts", &json!({})).unwrap()[0]["id"].clone();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "crm.propose_site",
            &json!({"account_id": account_id, "name": "Site", "gate_code": "9999"}),
        )
        .unwrap();
    let agent = agent_ids(human.company_id, human.device_id);
    let accounts = QueryBus::execute(&eng, &agent, "crm.list_accounts", &json!({})).unwrap();
    assert_eq!(accounts[0]["name"]["text"], "Visible");
    let sites = QueryBus::execute(&eng, &agent, "crm.list_sites", &json!({})).unwrap();
    assert!(sites[0].get("gate_code").is_none());
    let mut dry = agent.clone();
    dry.dry_run = true;
    let preview = CommandBus::new()
        .execute(&mut eng, &dry, "crm.propose_account", &json!({"name": "Dry"}))
        .unwrap();
    assert!(preview.preview.is_some());
    let listed = QueryBus::execute(&eng, &human, "crm.list_accounts", &json!({})).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1);
    let staged = CommandBus::new()
        .execute(&mut eng, &agent, "crm.propose_lead", &json!({"title": "Agent lead"}))
        .unwrap();
    assert!(staged.proposal.is_some());
    let leads = QueryBus::execute(&eng, &human, "crm.list_leads", &json!({})).unwrap();
    assert!(leads.as_array().unwrap().is_empty());
    CommandBus::new()
        .execute(&mut eng, &human, "crm.propose_account", &json!({"name": "Other"}))
        .unwrap();
    let listed = QueryBus::execute(&eng, &human, "crm.list_accounts", &json!({})).unwrap();
    let merge = CommandBus::new().execute(
        &mut eng,
        &agent,
        "crm.merge",
        &json!({"surviving_id": listed[0]["id"], "duplicate_id": listed[1]["id"]}),
    );
    assert!(merge.unwrap().proposal.is_some());
}

#[test]
fn p2_t13_stale_follow_up_proposal_approval() {
    let mut db = TempDb::seeded();
    seed_agent(&db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "crm.propose_lead",
            &json!({"title": "Needs follow up"}),
        )
        .unwrap();
    eng.db
        .conn()
        .execute("UPDATE leads SET last_activity_at = '2020-01-01T00:00:00.000Z'", [])
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "crm.stale_check", &json!({}))
        .unwrap();
    let agent = agent_ids(human.company_id, human.device_id);
    let lead_id = QueryBus::execute(&eng, &human, "crm.list_leads", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let staged = CommandBus::new()
        .execute(
            &mut eng,
            &agent,
            "crm.draft_follow_up",
            &json!({"lead_id": lead_id, "channel": "email", "body": "Checking in", "subject": "Follow up"}),
        )
        .unwrap();
    let proposal_id = staged.proposal.unwrap()["proposal_id"].as_str().unwrap().to_string();
    approve_proposal(&mut eng, &human, &proposal_id).unwrap();
    let comms = QueryBus::execute(&eng, &human, "crm.timeline", &json!({"lead_id": lead_id})).unwrap();
    assert!(!comms.as_array().unwrap().is_empty());
}

#[test]
fn p2_t15_jobs_estimates_history_import() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "crm.propose_account",
            &json!({"name": "Import Client"}),
        )
        .unwrap();
    let dry = {
        let mut actor = human.clone();
        actor.dry_run = true;
        CommandBus::new()
            .execute(
                &mut eng,
                &actor,
                "import.commit",
                &json!({"kind": "jobs", "rows": [{"name": "Imported Job", "account_name": "Import Client", "job_number": "SAMPLE-9"}]}),
            )
            .unwrap()
    };
    assert!(dry.preview.is_some());
    let jobs = QueryBus::execute(&eng, &human, "jobs.list", &json!({})).unwrap();
    assert!(jobs.as_array().unwrap().is_empty());
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "import.commit",
            &json!({"kind": "jobs", "rows": [{"name": "Imported Job", "account_name": "Import Client", "job_number": "SAMPLE-9"}]}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "import.commit",
            &json!({"kind": "estimates", "rows": [{"estimate_number": "E-100", "title": "Imported", "total_minor": 12500, "lines": [{"description": "Labor", "quantity": "2", "unit": "hr", "unit_price_minor": 6250, "line_total_minor": 12500}]}]}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "import.commit",
            &json!({"kind": "history", "rows": [{"channel": "note", "body": "Imported note", "direction": "internal"}]}),
        )
        .unwrap();
    let jobs = QueryBus::execute(&eng, &human, "jobs.list", &json!({})).unwrap();
    assert_eq!(jobs[0]["job_number"], "SAMPLE-9");
    let again = CommandBus::new().execute(
        &mut eng,
        &human,
        "import.commit",
        &json!({"kind": "estimates", "rows": [{"estimate_number": "E-100", "title": "Imported", "total_minor": 12500}]}),
    );
    assert!(again.is_err());
}

#[test]
fn p2_t7_search_latency_sample() {
    let db = TempDb::seeded();
    let human = db.human();
    let company = human.company_id.to_canonical();
    db.db.conn().execute_batch("BEGIN").unwrap();
    db.db
        .conn()
        .execute(
            "INSERT INTO accounts (
                id, company_id, account_type, name, custom_values, device_id, hlc_ts, row_version,
                created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES ('acct-perf', ?1, 'business', 'Perf Co', '{}', ?2, '0', 1, '2026-12-19T00:00:00.000Z', '2026-12-19T00:00:00.000Z', 'human', ?3, 'approved')",
            rusqlite::params![company, db.device_id.to_canonical(), db.user_id.to_canonical()],
        )
        .unwrap();
    for i in 0..100_000 {
        db.db
            .conn()
            .execute(
                "INSERT INTO contacts (
                    id, company_id, first_name, last_name, phone_e164, email_normalized, custom_values,
                    device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
                ) VALUES (?1, ?2, 'Pat', ?3, ?4, ?5, '{}', ?6, '0', 1, '2026-12-19T00:00:00.000Z', '2026-12-19T00:00:00.000Z', 'human', ?7, 'approved')",
                rusqlite::params![
                    format!("c{i:08}"),
                    company,
                    format!("Lee{i}"),
                    format!("+1602555{i:05}"),
                    format!("pat{i}@example.com"),
                    db.device_id.to_canonical(),
                    db.user_id.to_canonical()
                ],
            )
            .unwrap();
    }
    for i in 0..50_000 {
        db.db
            .conn()
            .execute(
                "INSERT INTO sites (
                    id, company_id, account_id, name, address_normalized, custom_values, device_id, hlc_ts, row_version,
                    created_at, updated_at, actor_type, actor_id, approval_status
                ) VALUES (?1, ?2, 'acct-perf', ?3, ?4, '{}', ?5, '0', 1, '2026-12-19T00:00:00.000Z', '2026-12-19T00:00:00.000Z', 'human', ?6, 'approved')",
                rusqlite::params![
                    format!("s{i:08}"),
                    company,
                    format!("Site {i}"),
                    format!("{i} main st phoenix az"),
                    db.device_id.to_canonical(),
                    db.user_id.to_canonical()
                ],
            )
            .unwrap();
    }
    for i in 0..20_000 {
        db.db
            .conn()
            .execute(
                "INSERT INTO jobs (
                    id, company_id, job_number, name, account_id, job_type, status, contract_value_minor, currency,
                    custom_values, device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
                ) VALUES (?1, ?2, ?3, ?4, 'acct-perf', 'general', 'in_progress', 0, 'USD', '{}', ?5, '0', 1, '2026-12-19T00:00:00.000Z', '2026-12-19T00:00:00.000Z', 'human', ?6, 'approved')",
                rusqlite::params![
                    format!("j{i:08}"),
                    company,
                    format!("J-{i:05}"),
                    format!("Job {i}"),
                    db.device_id.to_canonical(),
                    db.user_id.to_canonical()
                ],
            )
            .unwrap();
    }
    db.db.conn().execute_batch("COMMIT").unwrap();
    let scope = ca_storage_sqlite::CompanyScope::new(company).unwrap();
    ca_storage_sqlite::rebuild_search_index(db.db.conn(), &scope).unwrap();
    let mut samples = Vec::new();
    for _ in 0..20 {
        let start = std::time::Instant::now();
        let _ = ca_storage_sqlite::search_index(db.db.conn(), &scope, "Lee12").unwrap();
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p95 = samples[(samples.len() as f64 * 0.95) as usize - 1];
    assert!(p95 < 50.0, "p95 {p95} ms");
    let _ = migrate;
}
