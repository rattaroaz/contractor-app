//! Phase 1 command, auth, and proposal tests.

use ca_app_commands::{AppEngine, CommandBus, QueryBus, actor_from_token_hash_at};
use ca_core_domain::{ActorContext, ActorId, CompanyId, DeviceId, UserId};
use ca_storage_core::Clock;
use ca_storage_sqlite::{migrate, persist_install_meta};
use ca_test_support::TempDb;
use serde_json::json;
use sha2::{Digest, Sha256};

#[test]
fn staged_proposal_idempotency_replay_keeps_proposal_id() {
    let mut db = TempDb::seeded();
    let agent_id = "018f3c2a-7b1e-7c3d-8a4b-0123456789b9";
    db.db
        .conn()
        .execute(
            "INSERT OR IGNORE INTO agent_principals (
                id, company_id, name, kind, status, created_by_user_id, default_approval_mode,
                device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, 'agent', 'local_mcp', 'active', ?3, 'policy', ?4, '0', 1, 't', 't', 'human', ?3, 'approved')",
            rusqlite::params![
                agent_id,
                db.company_id.to_canonical(),
                db.user_id.to_canonical(),
                db.device_id.to_canonical()
            ],
        )
        .unwrap();
    db.db
        .conn()
        .execute(
            "INSERT INTO agent_scopes (
                id, agent_id, company_id, scope_key, effect, device_id, hlc_ts, row_version,
                created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES ('scope-1', ?1, ?2, '*', 'allow', ?3, '0', 1, 't', 't', 'human', ?4, 'approved')",
            rusqlite::params![
                agent_id,
                db.company_id.to_canonical(),
                db.device_id.to_canonical(),
                db.user_id.to_canonical()
            ],
        )
        .unwrap();
    let mut actor = ActorContext {
        actor_type: ca_core_domain::ActorType::Agent,
        actor_id: ActorId::parse(agent_id).unwrap(),
        company_id: db.company_id,
        device_id: db.device_id,
        scopes: ca_core_domain::ScopeSet {
            allow: vec!["*".into()],
            deny: vec![],
        },
        limits: Default::default(),
        dry_run: false,
        idempotency_key: Some("replay-1".into()),
        request_id: "t".into(),
    };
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
    assert_eq!(first.proposal, second.proposal);
    let proposal_id = first.proposal.unwrap()["proposal_id"].as_str().unwrap().to_string();
    let audited: Option<String> = db
        .db
        .conn()
        .query_row(
            "SELECT proposal_id FROM agent_tool_calls WHERE proposal_id = ?1 LIMIT 1",
            [&proposal_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audited.as_deref(), Some(proposal_id.as_str()));
    let _ = &mut actor;
}

#[test]
fn expired_token_is_rejected() {
    let db = TempDb::seeded();
    let token = "expired-token-value";
    let hash = hex::encode(Sha256::digest(token.as_bytes()));
    let agent_id = "018f3c2a-7b1e-7c3d-8a4b-0123456789c1";
    db.db
        .conn()
        .execute(
            "INSERT INTO agent_principals (
                id, company_id, name, kind, status, created_by_user_id, default_approval_mode,
                device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, 'agent', 'local_mcp', 'active', ?3, 'policy', ?4, '0', 1, 't', 't', 'human', ?3, 'approved')",
            rusqlite::params![
                agent_id,
                db.company_id.to_canonical(),
                db.user_id.to_canonical(),
                db.device_id.to_canonical()
            ],
        )
        .unwrap();
    db.db
        .conn()
        .execute(
            "INSERT INTO agent_credentials (id, agent_id, token_hash, label, created_at, expires_at)
             VALUES ('cred-1', ?1, ?2, 'default', '2020-01-01T00:00:00.000Z', '2020-01-02T00:00:00.000Z')",
            rusqlite::params![agent_id, hash],
        )
        .unwrap();
    let err = actor_from_token_hash_at(&db.db, &hash, "t", "2026-12-19T00:00:00.000Z").unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::Forbidden);
}

#[test]
fn first_run_creates_company_admin_and_sequences() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("c.sqlite");
    let mut db = ca_storage_sqlite::Db::open(&path).unwrap();
    migrate(db.conn_mut(), &path).unwrap();
    let company = CompanyId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789d1").unwrap();
    let device = DeviceId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789d2").unwrap();
    let user = UserId::from_uuid(company.as_uuid());
    let _ = user;
    let user = ActorId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789d3").unwrap();
    db.conn()
        .execute(
            "INSERT INTO devices (id, label, platform, created_at, last_seen_at) VALUES (?1, 't', 'linux', 't', 't')",
            [device.to_canonical()],
        )
        .unwrap();
    let hlc = ca_storage_core::Hlc::new(1_798_000_000_000, 0, device).unwrap();
    persist_install_meta(db.conn(), &device.to_canonical(), &hlc).unwrap();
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
            "install.first_run",
            &json!({
                "company_id": company.to_canonical(),
                "user_id": user.to_canonical(),
                "company_name": "Wizard Co",
                "currency": "USD",
                "time_zone": "America/Phoenix",
                "admin_display_name": "Pat"
            }),
        )
        .unwrap();
    let companies: i64 = engine
        .db
        .conn()
        .query_row("SELECT count(*) FROM companies", [], |r| r.get(0))
        .unwrap();
    let users: i64 = engine
        .db
        .conn()
        .query_row("SELECT count(*) FROM local_users", [], |r| r.get(0))
        .unwrap();
    let seq: i64 = engine
        .db
        .conn()
        .query_row("SELECT count(*) FROM number_sequences", [], |r| r.get(0))
        .unwrap();
    assert_eq!(companies, 1);
    assert_eq!(users, 1);
    assert_eq!(seq, 10);
}

#[test]
fn agent_cannot_manage_agents() {
    let mut db = TempDb::seeded();
    let actor = {
        let mut a = db.human();
        a.actor_type = ca_core_domain::ActorType::Agent;
        a.scopes.allow = vec!["*".into()];
        a
    };
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    let err = CommandBus::new()
        .execute(
            &mut engine,
            &actor,
            "agent.create",
            &json!({"id": "x", "name": "n", "token_hash": "h", "credential_id": "c", "scope_id": "s", "limits_id": "l"}),
        )
        .unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::Forbidden);
}

#[test]
fn p1_54_scope_matrix_round_trips_for_human_admin() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let agent_id = "018f3c2a-7b1e-7c3d-8a4b-0123456789c1";
    db.db
        .conn()
        .execute(
            "INSERT INTO agent_principals (
                id, company_id, name, kind, status, created_by_user_id, default_approval_mode,
                device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, 'matrix', 'local_mcp', 'active', ?3, 'policy', ?4, '0', 1, 't', 't', 'human', ?3, 'approved')",
            rusqlite::params![
                agent_id,
                db.company_id.to_canonical(),
                db.user_id.to_canonical(),
                db.device_id.to_canonical()
            ],
        )
        .unwrap();
    let clock = ca_storage_core::FakeClock::new(db.clock.now_ms());
    let mut engine = AppEngine {
        db: &mut db.db,
        clock: &clock,
    };
    CommandBus::new()
        .execute(
            &mut engine,
            &human,
            "agent.scopes_update",
            &json!({
                "id": agent_id,
                "entities": {
                    "companies": {"read": true, "propose": true, "draft": false},
                    "estimates": {"read": true, "propose": false, "draft": true}
                },
                "hidden_fields": ["margin", "pay_rate"],
                "company_id": db.company_id.to_canonical(),
                "branch_ids": ["branch-1"]
            }),
        )
        .unwrap();
    let got = QueryBus::execute(&engine, &human, "agent.scopes_get", &json!({"id": agent_id})).unwrap();
    assert_eq!(got["entities"]["companies"]["read"], true);
    assert_eq!(got["entities"]["companies"]["propose"], true);
    assert_eq!(got["entities"]["estimates"]["draft"], true);
    let hidden = got["hidden_fields"].as_array().unwrap();
    assert!(hidden.iter().any(|v| v == "margin"));
    assert!(hidden.iter().any(|v| v == "pay_rate"));
    assert_eq!(got["branch_ids"], json!(["branch-1"]));
    let mut agent = human.clone();
    agent.actor_type = ca_core_domain::ActorType::Agent;
    let err = CommandBus::new()
        .execute(
            &mut engine,
            &agent,
            "agent.scopes_update",
            &json!({"id": agent_id, "allow": ["*"]}),
        )
        .unwrap_err();
    assert_eq!(err.code, ca_app_commands::ErrorCode::Forbidden);
}
