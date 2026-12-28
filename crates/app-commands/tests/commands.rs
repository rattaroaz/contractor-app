//! Phase 0 command, proposal, and agent-boundary tests.

use ca_app_commands::{AppEngine, CommandBus, approve_proposal, reject_proposal};
use ca_core_domain::{ActorContext, ActorId, ActorLimits, ActorType, ApprovalStatus, ScopeSet};
use ca_storage_core::Clock;
use ca_storage_sqlite::{SqliteUnitOfWork, financial_totals};
use ca_test_support::TempDb;
use serde_json::json;

fn seed_agent(db: &TempDb) {
    let id = "018f3c2a-7b1e-7c3d-8a4b-0123456789b9";
    db.db
        .conn()
        .execute(
            "INSERT OR IGNORE INTO agent_principals (
                id, company_id, name, kind, status, created_by_user_id, default_approval_mode,
                device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, 'agent', 'local_mcp', 'active', ?3, 'policy', ?4, '0', 1, 't', 't', 'human', ?3, 'approved')",
            rusqlite::params![
                id,
                db.company_id.to_canonical(),
                db.user_id.to_canonical(),
                db.device_id.to_canonical()
            ],
        )
        .unwrap();
}

fn agent(db: &TempDb) -> ActorContext {
    seed_agent(db);
    ActorContext {
        actor_type: ActorType::Agent,
        actor_id: ActorId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789b9").unwrap(),
        company_id: db.company_id,
        device_id: db.device_id,
        scopes: ScopeSet {
            allow: vec!["*".into()],
            deny: vec![],
        },
        limits: ActorLimits {
            max_amount_per_proposal_minor: Some(20_000),
            max_amount_per_day_minor: Some(50_000),
            max_calls_per_minute: Some(60),
            max_calls_per_day: Some(1000),
            max_proposals_per_day: Some(100),
        },
        dry_run: false,
        idempotency_key: None,
        request_id: "t".into(),
    }
}

#[test]
fn p0_t14_dry_run_leaves_db_unchanged() {
    let mut db = TempDb::seeded();
    let before = ca_storage_sqlite::logical_snapshot(db.db.conn()).unwrap();
    let mut actor = db.human();
    actor.dry_run = true;
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let outcome = CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "company.update",
            &json!({"id": db.company_id.to_canonical(), "name": "Changed", "time_zone": "America/Phoenix"}),
        )
        .unwrap();
    assert!(outcome.preview.unwrap().rollback_confirmed);
    let after = ca_storage_sqlite::logical_snapshot(engine.db.conn()).unwrap();
    assert_eq!(before, after);
}

#[test]
fn p0_t15_failed_command_rolls_back() {
    let mut db = TempDb::seeded();
    let before = ca_storage_sqlite::logical_snapshot(db.db.conn()).unwrap();
    let actor = db.human();
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "test.fail_after_write",
            &json!({"id": db.company_id.to_canonical(), "name": "Nope", "time_zone": "America/Phoenix"}),
        )
        .unwrap_err();
    assert!(err.message.contains("forced"));
    let after = ca_storage_sqlite::logical_snapshot(engine.db.conn()).unwrap();
    assert_eq!(before, after);
}

fn seed_financial(db: &mut TempDb) -> (String, String) {
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let actor = db.human();
    let estimate = "018f3c2a-7b1e-7c3d-8a4b-0123456789c1".to_string();
    let invoice = "018f3c2a-7b1e-7c3d-8a4b-0123456789c2".to_string();
    let mut uow = SqliteUnitOfWork::begin(db.db.conn_mut(), actor, &clock).unwrap();
    uow.insert_estimate(&estimate, "E-0001", "Roof", 10_000, ApprovalStatus::Approved)
        .unwrap();
    uow.insert_invoice(&invoice, "I-0001", "Roof", 8_000, ApprovalStatus::Approved)
        .unwrap();
    uow.commit_owned().unwrap();
    (estimate, invoice)
}

#[test]
fn p0_t16_t22_agent_proposal_does_not_change_approved_totals() {
    let mut db = TempDb::seeded();
    let (estimate, invoice) = seed_financial(&mut db);
    let company = db.company_id.to_canonical();
    let before = financial_totals(db.db.conn(), &company).unwrap();
    assert_eq!(before, (10_000, 8_000));

    let actor = agent(&db);
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms() + 10);
    let proposal_id = {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        let outcome = CommandBus::new()
            .execute(
                &mut engine,
                &actor,
                "estimate.propose_price",
                &json!({"table": "estimates", "id": estimate, "total_minor": 12_000}),
            )
            .unwrap();
        outcome.proposal.unwrap()["proposal_id"].as_str().unwrap().to_string()
    };
    let status: String = db
        .db
        .conn()
        .query_row(
            "SELECT approval_status FROM estimates WHERE id = ?1",
            [&estimate],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "approved");
    assert_eq!(financial_totals(db.db.conn(), &company).unwrap(), (10_000, 8_000));

    // invoice proposal too
    let invoice_proposal = {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        CommandBus::new()
            .execute(
                &mut engine,
                &actor,
                "invoice.propose_price",
                &json!({"table": "invoices", "id": invoice, "total_minor": 9_000}),
            )
            .unwrap()
            .proposal
            .unwrap()["proposal_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(financial_totals(db.db.conn(), &company).unwrap(), (10_000, 8_000));

    let human = db.human();
    {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        approve_proposal(&mut engine, &human, &proposal_id).unwrap();
        let second = approve_proposal(&mut engine, &human, &proposal_id);
        assert!(second.is_err());
        reject_proposal(&mut engine, &human, &invoice_proposal, "no").unwrap();
    }
    assert_eq!(financial_totals(db.db.conn(), &company).unwrap(), (12_000, 8_000));
    let inv_total: i64 = db
        .db
        .conn()
        .query_row("SELECT total_minor FROM invoices WHERE id = ?1", [&invoice], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(inv_total, 8_000);
}

#[test]
fn p0_t17_t23_stale_proposal_is_superseded() {
    let mut db = TempDb::seeded();
    let (estimate, invoice) = seed_financial(&mut db);
    let actor = agent(&db);
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms() + 20);
    let proposal_id = {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        CommandBus::new()
            .execute(
                &mut engine,
                &actor,
                "estimate.propose_price",
                &json!({
                    "table": "estimates",
                    "id": estimate,
                    "total_minor": 11_000,
                    "secondary_table": "invoices",
                    "secondary_id": invoice,
                }),
            )
            .unwrap()
            .proposal
            .unwrap()["proposal_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    // Change the secondary row after staging, keeping a row_version that could collide across devices.
    let human = db.human();
    {
        let mut uow = SqliteUnitOfWork::begin(db.db.conn_mut(), human.clone(), &clock).unwrap();
        uow.update_financial_total("invoices", &invoice, 8_500).unwrap();
        uow.commit_owned().unwrap();
    }
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = approve_proposal(&mut engine, &human, &proposal_id).unwrap_err();
    assert!(err.message.contains("superseded"));
    let status: String = engine
        .db
        .conn()
        .query_row(
            "SELECT status FROM agent_proposals WHERE id = ?1",
            [&proposal_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "superseded");
    let total: i64 = engine
        .db
        .conn()
        .query_row("SELECT total_minor FROM estimates WHERE id = ?1", [&estimate], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(total, 10_000);
}

#[test]
fn p0_t18_agent_cannot_approve_or_change_scopes() {
    let mut db = TempDb::seeded();
    let actor = agent(&db);
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = approve_proposal(&mut engine, &actor, "missing").unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::Forbidden);
    let err = CommandBus::new()
        .execute(&mut engine, &actor, "agent.limits_update", &json!({}))
        .unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::Forbidden);
}

#[test]
fn p0_t19_dollar_limit_boundary() {
    let mut db = TempDb::seeded();
    let (estimate, _) = seed_financial(&mut db);
    let mut actor = agent(&db);
    actor.limits.max_amount_per_proposal_minor = Some(12_000);
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "estimate.propose_price",
            &json!({"table": "estimates", "id": estimate, "total_minor": 12_000}),
        )
        .unwrap();
    let err = CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "estimate.propose_price",
            &json!({"table": "estimates", "id": estimate, "total_minor": 12_001}),
        )
        .unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::LimitExceeded);
}

#[test]
fn p0_t20_idempotency() {
    let mut db = TempDb::seeded();
    let mut actor = db.human();
    actor.idempotency_key = Some("k1".into());
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let input = json!({"id": db.company_id.to_canonical(), "name": "Once", "time_zone": "America/Phoenix"});
    let first = {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        CommandBus::new()
            .execute(&mut engine, &actor, "company.update", &input)
            .unwrap()
    };
    let second = {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        CommandBus::new()
            .execute(&mut engine, &actor, "company.update", &input)
            .unwrap()
    };
    assert_eq!(first.data, second.data);
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "company.update",
            &json!({"id": db.company_id.to_canonical(), "name": "Twice", "time_zone": "America/Phoenix"}),
        )
        .unwrap_err();
    assert!(err.message.contains("idempotency"));
}

#[test]
fn dry_run_does_not_store_idempotency_key() {
    let mut db = TempDb::seeded();
    let mut actor = db.human();
    actor.dry_run = true;
    actor.idempotency_key = Some("dry".into());
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "company.update",
            &json!({"id": db.company_id.to_canonical(), "name": "Preview", "time_zone": "America/Phoenix"}),
        )
        .unwrap();
    let count: i64 = engine
        .db
        .conn()
        .query_row("SELECT count(*) FROM idempotency_keys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn batch_failure_rolls_back_earlier_commands() {
    let mut db = TempDb::seeded();
    let actor = db.human();
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let id = db.company_id.to_canonical();
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = CommandBus::new()
        .execute_batch(
            &mut engine,
            &actor,
            &[
                (
                    "company.update".into(),
                    json!({"id": id, "name": "Batch", "time_zone": "America/Phoenix"}),
                ),
                (
                    "test.fail_after_write".into(),
                    json!({"id": id, "name": "Nope", "time_zone": "America/Phoenix"}),
                ),
            ],
        )
        .unwrap_err();
    assert!(err.message.contains("forced"));
    let name: String = engine
        .db
        .conn()
        .query_row("SELECT name FROM companies WHERE id = ?1", [&id], |r| r.get(0))
        .unwrap();
    assert_eq!(name, "Seed Co");
}

#[test]
fn empty_and_deny_scopes_block_agent_commands() {
    let mut db = TempDb::seeded();
    let mut actor = agent(&db);
    actor.scopes.allow.clear();
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "company.update",
            &json!({"id": db.company_id.to_canonical(), "name": "X", "time_zone": "America/Phoenix"}),
        )
        .unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::Forbidden);
    actor.scopes.allow = vec!["*".into()];
    actor.scopes.deny = vec!["company.update".into()];
    let err = CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "company.update",
            &json!({"id": db.company_id.to_canonical(), "name": "X", "time_zone": "America/Phoenix"}),
        )
        .unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::Forbidden);
    let calls: i64 = engine
        .db
        .conn()
        .query_row("SELECT count(*) FROM agent_tool_calls", [], |r| r.get(0))
        .unwrap();
    assert!(calls >= 2);
    let timed: i64 = engine
        .db
        .conn()
        .query_row(
            "SELECT count(*) FROM agent_tool_calls WHERE duration_ms IS NOT NULL AND request_id <> '' AND args_hash <> ''",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(timed, calls);
}

#[test]
fn invoice_price_command_cannot_mutate_estimates() {
    let mut db = TempDb::seeded();
    let (estimate, _) = seed_financial(&mut db);
    let actor = agent(&db);
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "invoice.propose_price",
            &json!({"table": "estimates", "id": estimate, "total_minor": 1}),
        )
        .unwrap_err();
    assert!(err.message.contains("invoices"));
}

#[test]
fn company_update_staleness_and_edit_targets() {
    let mut db = TempDb::seeded();
    let actor = agent(&db);
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms() + 5);
    let id = db.company_id.to_canonical();
    let proposal_id = {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        CommandBus::new()
            .execute(
                &mut engine,
                &actor,
                "company.update",
                &json!({"id": id, "name": "Agent Name", "time_zone": "America/Phoenix"}),
            )
            .unwrap()
            .proposal
            .unwrap()["proposal_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let human = db.human();
    {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        CommandBus::new()
            .execute(
                &mut engine,
                &human,
                "company.update",
                &json!({"id": id, "name": "Human Name", "time_zone": "America/Phoenix"}),
            )
            .unwrap();
        let err = ca_app_commands::approve_proposal(&mut engine, &human, &proposal_id).unwrap_err();
        assert!(err.message.contains("superseded"));
    }
    let proposal_id = {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        CommandBus::new()
            .execute(
                &mut engine,
                &actor,
                "company.update",
                &json!({"id": id, "name": "Again", "time_zone": "America/Phoenix"}),
            )
            .unwrap()
            .proposal
            .unwrap()["proposal_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = ca_app_commands::edit_and_approve(
        &mut engine,
        &human,
        &proposal_id,
        &json!({"id": "018f3c2a-7b1e-7c3d-8a4b-0123456789ff", "name": "Other", "time_zone": "America/Phoenix"}),
    )
    .unwrap_err();
    assert!(err.message.contains("same rows"));
}

#[test]
fn approving_company_delete_applies_once() {
    let mut db = TempDb::seeded();
    let actor = agent(&db);
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms() + 8);
    let id = db.company_id.to_canonical();
    let proposal_id = {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        CommandBus::new()
            .execute(&mut engine, &actor, "company.delete", &json!({"id": id}))
            .unwrap()
            .proposal
            .unwrap()["proposal_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let human = db.human();
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    ca_app_commands::approve_proposal(&mut engine, &human, &proposal_id).unwrap();
    let deleted: Option<String> = engine
        .db
        .conn()
        .query_row("SELECT deleted_at FROM companies WHERE id = ?1", [&id], |r| r.get(0))
        .unwrap();
    assert!(deleted.is_some());
    let approved: String = engine
        .db
        .conn()
        .query_row(
            "SELECT approved_by FROM change_log WHERE proposal_id = ?1 LIMIT 1",
            [&proposal_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(approved, human.actor_id.to_canonical());
}

#[test]
fn daily_proposal_limit_is_enforced() {
    let mut db = TempDb::seeded();
    let mut actor = agent(&db);
    actor.limits.max_proposals_per_day = Some(1);
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let id = db.company_id.to_canonical();
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "company.update",
            &json!({"id": id, "name": "One", "time_zone": "America/Phoenix"}),
        )
        .unwrap();
    let err = CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "company.update",
            &json!({"id": id, "name": "Two", "time_zone": "America/Phoenix"}),
        )
        .unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::LimitExceeded);
}

#[test]
fn company_get_is_scoped_to_actor_company() {
    let mut db = TempDb::seeded();
    let actor = db.human();
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = ca_app_commands::QueryBus::execute(
        &engine,
        &actor,
        "company.get",
        &json!({"id": "018f3c2a-7b1e-7c3d-8a4b-0123456789ee"}),
    )
    .unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::NotFound);
}

#[test]
fn human_company_create_inserts_the_row() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("c.sqlite");
    let mut db = ca_storage_sqlite::Db::open(&path).unwrap();
    ca_storage_sqlite::migrate(db.conn_mut(), &path).unwrap();
    let company = ca_core_domain::CompanyId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789d1").unwrap();
    let device = ca_core_domain::DeviceId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789d2").unwrap();
    let user = ca_core_domain::ActorId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789d3").unwrap();
    db.conn()
        .execute(
            "INSERT INTO devices (id, label, platform, created_at, last_seen_at) VALUES (?1, 't', 'linux', 't', 't')",
            [device.to_canonical()],
        )
        .unwrap();
    let hlc = ca_storage_core::Hlc::new(1_798_000_000_000, 0, device).unwrap();
    ca_storage_sqlite::persist_install_meta(db.conn(), &device.to_canonical(), &hlc).unwrap();
    let human = ActorContext::human(user, company, device);
    let clock = ca_storage_core::FakeClock::new(1_798_000_000_100);
    let mut engine = AppEngine {
        db: &mut db,
        clock: &clock,
    };
    CommandBus::new()
        .execute(
            &mut engine,
            &human,
            "company.create",
            &json!({"id": company.to_canonical(), "name": "New Co", "time_zone": "America/Phoenix"}),
        )
        .unwrap();
    let name: String = engine
        .db
        .conn()
        .query_row(
            "SELECT name FROM companies WHERE id = ?1",
            [company.to_canonical()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(name, "New Co");
}

#[test]
fn agent_company_create_is_denied_and_not_staged() {
    let mut db = TempDb::seeded();
    let actor = agent(&db);
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "company.create",
            &json!({"id": db.company_id.to_canonical(), "name": "Nope", "time_zone": "America/Phoenix"}),
        )
        .unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::Forbidden);
    let count: i64 = engine
        .db
        .conn()
        .query_row("SELECT count(*) FROM agent_proposals", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn agent_proposal_before_human_write_does_not_block_human() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("agent-first.sqlite");
    let mut raw = ca_storage_sqlite::Db::open(&path).unwrap();
    ca_storage_sqlite::migrate(raw.conn_mut(), &path).unwrap();
    let company = ca_core_domain::CompanyId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789e1").unwrap();
    let device = ca_core_domain::DeviceId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789e2").unwrap();
    let user = ca_core_domain::ActorId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789e3").unwrap();
    let agent_id = "018f3c2a-7b1e-7c3d-8a4b-0123456789e4";
    raw.conn()
        .execute(
            "INSERT INTO devices (id, label, platform, created_at, last_seen_at) VALUES (?1, 't', 'linux', 't', 't')",
            [device.to_canonical()],
        )
        .unwrap();
    let hlc = ca_storage_core::Hlc::new(1_798_000_000_000, 0, device).unwrap();
    ca_storage_sqlite::persist_install_meta(raw.conn(), &device.to_canonical(), &hlc).unwrap();
    let human = ActorContext::human(user, company, device);
    let clock = ca_storage_core::FakeClock::new(1_798_000_000_100);
    {
        let mut engine = AppEngine {
            db: &mut raw,
            clock: &clock,
        };
        CommandBus::new()
            .execute(
                &mut engine,
                &human,
                "company.create",
                &json!({"id": company.to_canonical(), "name": "Install Co", "time_zone": "America/Phoenix"}),
            )
            .unwrap();
    }
    raw.conn()
        .execute(
            "INSERT INTO agent_principals (
                id, company_id, name, kind, status, created_by_user_id, default_approval_mode,
                device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, 'agent', 'local_mcp', 'active', ?3, 'policy', ?4, '0', 1, 't', 't', 'human', ?3, 'approved')",
            rusqlite::params![agent_id, company.to_canonical(), user.to_canonical(), device.to_canonical()],
        )
        .unwrap();
    let agent = ActorContext {
        actor_type: ActorType::Agent,
        actor_id: ActorId::parse(agent_id).unwrap(),
        company_id: company,
        device_id: device,
        scopes: ScopeSet {
            allow: vec!["*".into()],
            deny: vec![],
        },
        limits: ActorLimits::default(),
        dry_run: false,
        idempotency_key: None,
        request_id: "agent-first".into(),
    };
    {
        let mut engine = AppEngine {
            db: &mut raw,
            clock: &clock,
        };
        CommandBus::new()
            .execute(
                &mut engine,
                &agent,
                "company.update",
                &json!({"id": company.to_canonical(), "name": "Agent staged", "time_zone": "America/Phoenix"}),
            )
            .unwrap();
        CommandBus::new()
            .execute(
                &mut engine,
                &human,
                "company.update",
                &json!({"id": company.to_canonical(), "name": "Human after agent", "time_zone": "America/Phoenix"}),
            )
            .unwrap();
    }
    let name: String = raw
        .conn()
        .query_row(
            "SELECT name FROM companies WHERE id = ?1",
            [company.to_canonical()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(name, "Human after agent");
}

#[test]
fn same_row_version_with_different_content_is_superseded() {
    let mut db = TempDb::seeded();
    let (estimate, _) = seed_financial(&mut db);
    let actor = agent(&db);
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms() + 30);
    let proposal_id = {
        let mut engine = AppEngine {
            db: &mut db.db,
            clock: &clock,
        };
        CommandBus::new()
            .execute(
                &mut engine,
                &actor,
                "estimate.propose_price",
                &json!({"table": "estimates", "id": estimate, "total_minor": 11_500}),
            )
            .unwrap()
            .proposal
            .unwrap()["proposal_id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let staged_version: i64 = db
        .db
        .conn()
        .query_row("SELECT row_version FROM estimates WHERE id = ?1", [&estimate], |r| {
            r.get(0)
        })
        .unwrap();
    db.db
        .conn()
        .execute(
            "UPDATE estimates SET total_minor = 10_250, row_version = ?1, hlc_ts = '1798000000999-00001-018f3c2a-7b1e-7c3d-8a4b-0123456789ac' WHERE id = ?2",
            rusqlite::params![staged_version, estimate],
        )
        .unwrap();
    let human = db.human();
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = approve_proposal(&mut engine, &human, &proposal_id).unwrap_err();
    assert!(err.message.contains("superseded"));
    let version: i64 = engine
        .db
        .conn()
        .query_row("SELECT row_version FROM estimates WHERE id = ?1", [&estimate], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(version, staged_version);
}
