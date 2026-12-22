//! Phase 8 desktop RBAC, field permissions, and audit tests.

use ca_app_commands::{AppEngine, CommandBus, QueryBus};
use ca_core_domain::{ActorContext, ActorId, ActorLimits, ActorType, ScopeSet};
use ca_test_support::TempDb;
use serde_json::json;

fn engine(db: &mut TempDb) -> AppEngine<'_> {
    AppEngine {
        db: &mut db.db,
        clock: &db.clock,
    }
}

#[test]
fn p8_t5_roles_hide_pay_rates_for_field_lead() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let company_id = db.company_id;
    let device_id = db.device_id;
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "phase8.ensure_defaults", &json!({}))
        .unwrap();
    let roles = QueryBus::execute(&eng, &human, "role.list", &json!({})).unwrap();
    let names: Vec<String> = roles
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap().to_string())
        .collect();
    assert!(names.contains(&"Owner/Admin".into()));
    assert!(names.contains(&"Field Lead".into()));
    assert_eq!(
        ca_security::field_access_for_role("Field Lead", "employees", "base_rate_minor"),
        "hidden"
    );
    assert_eq!(
        ca_security::field_access_for_role("Field Lead", "jobs", "margin_pct"),
        "hidden"
    );
    let agent = ActorContext {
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
        request_id: "phase8".into(),
    };
    let denied = CommandBus::new().execute(&mut eng, &agent, "user.invite", &json!({"email": "a@b.c"}));
    assert!(denied.is_err());
}

#[test]
fn p8_desktop_users_and_audit_queries() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "phase8.ensure_defaults", &json!({}))
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "user.invite",
            &json!({"email": "pat@example.com", "display_name": "Pat Lee", "role": "Estimator"}),
        )
        .unwrap();
    let users = QueryBus::execute(&eng, &human, "user.list", &json!({})).unwrap();
    assert_eq!(users.as_array().unwrap().len(), 1);
    let audit = QueryBus::execute(&eng, &human, "audit.change_log", &json!({})).unwrap();
    assert!(!audit.as_array().unwrap().is_empty());
}
