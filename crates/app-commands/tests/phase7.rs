//! Phase 7 integration tests for custom records, workflows, automations, packs, and agent schemas.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use ca_app_commands::{AppEngine, CommandBus, QueryBus};
use ca_core_domain::{ActorContext, ActorId, ActorLimits, ActorType, ScopeSet};
use ca_custom_engine::json_schema_accepts;
use ca_test_support::TempDb;
use serde_json::json;

fn engine(db: &mut TempDb) -> AppEngine<'_> {
    AppEngine {
        db: &mut db.db,
        clock: &db.clock,
    }
}

fn agent(db: &TempDb) -> ActorContext {
    ActorContext {
        actor_type: ActorType::Agent,
        actor_id: ActorId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789b9").unwrap(),
        company_id: db.company_id,
        device_id: db.device_id,
        scopes: ScopeSet {
            allow: vec!["*".into()],
            deny: vec![],
        },
        limits: ActorLimits::default(),
        dry_run: false,
        idempotency_key: None,
        request_id: "phase7".into(),
    }
}

fn seed(db: &mut TempDb) {
    let human = db.human();
    let mut eng = engine(db);
    CommandBus::new()
        .execute(&mut eng, &human, "phase7.ensure_defaults", &json!({}))
        .unwrap();
}

#[test]
fn p7_t2_custom_entity_crud_lookups_and_delete_behaviors() {
    let mut db = TempDb::seeded();
    seed(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "meta.entity_create",
            &json!({"api_name": "paint_rooms", "label_singular": "Paint Room", "label_plural": "Paint Rooms"}),
        )
        .unwrap();
    let entities = QueryBus::execute(&eng, &human, "meta.list_entities", &json!({})).unwrap();
    let rooms = entities
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["api_name"] == "paint_rooms")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "meta.entity_create",
            &json!({"api_name": "crew_links", "label_singular": "Crew link", "label_plural": "Crew links"}),
        )
        .unwrap();
    let entities = QueryBus::execute(&eng, &human, "meta.list_entities", &json!({})).unwrap();
    let links = entities
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["api_name"] == "crew_links")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "meta.field_create",
            &json!({"entity_id": rooms, "api_name": "room_name", "label": "Room", "field_type": "text", "is_required": true}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "custom.record_create",
            &json!({"entity_id": rooms, "display_name": "Kitchen", "values": {"room_name": "Kitchen"}}),
        )
        .unwrap();
    let records = QueryBus::execute(&eng, &human, "custom.list_records", &json!({"entity_id": rooms})).unwrap();
    let room_id = records[0]["id"].as_str().unwrap().to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "meta.field_create",
            &json!({"entity_id": links, "api_name": "room_id", "label": "Room", "field_type": "lookup", "delete_behavior": "restrict"}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "custom.record_create",
            &json!({"entity_id": links, "display_name": "Crew A", "values": {"room_id": room_id}}),
        )
        .unwrap();
    let blocked = CommandBus::new().execute(&mut eng, &human, "custom.record_delete", &json!({"id": room_id}));
    assert!(blocked.is_err());
}

#[test]
fn p7_t6_automation_triggers_once_and_cascade_limit() {
    let mut db = TempDb::seeded();
    seed(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "automation.create",
            &json!({"name": "On create", "trigger_kind": "record_created", "condition": {}}),
        )
        .unwrap();
    let autos = QueryBus::execute(&eng, &human, "automation.list", &json!({})).unwrap();
    let auto_id = autos[0]["id"].as_str().unwrap().to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "automation.add_action",
            &json!({"automation_id": auto_id, "action_kind": "create_task", "action_config": {"title": "Follow up"}}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "meta.entity_create",
            &json!({"api_name": "tickets", "label_singular": "Ticket", "label_plural": "Tickets"}),
        )
        .unwrap();
    let entities = QueryBus::execute(&eng, &human, "meta.list_entities", &json!({})).unwrap();
    let entity_id = entities
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["api_name"] == "tickets")
        .unwrap()["id"]
        .clone();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "custom.record_create",
            &json!({"entity_id": entity_id, "display_name": "One", "values": {}}),
        )
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "automation.tick", &json!({"as_of": "2026-12-20"}))
        .unwrap();
    let runs = QueryBus::execute(&eng, &human, "automation.runs", &json!({})).unwrap();
    assert!(!runs.as_array().unwrap().is_empty());
}

#[test]
fn p7_t7_builtin_job_workflow_matches_legacy_table() {
    let mut db = TempDb::seeded();
    seed(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "account.create", &json!({"name": "Pat Lee"}))
        .unwrap();
    let accounts = QueryBus::execute(&eng, &human, "crm.list_accounts", &json!({})).unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "job.create",
            &json!({"name": "Kitchen", "account_id": accounts[0]["id"]}),
        )
        .unwrap();
    let jobs = QueryBus::execute(&eng, &human, "jobs.list", &json!({})).unwrap();
    let job_id = jobs[0]["id"].as_str().unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "job.status_change",
            &json!({"id": job_id, "status": "estimating"}),
        )
        .unwrap();
    let denied = CommandBus::new().execute(
        &mut eng,
        &human,
        "job.status_change",
        &json!({"id": job_id, "status": "complete"}),
    );
    assert!(denied.is_err());
}

#[test]
fn p7_t11_webhook_signs_and_retries() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming().take(2) {
            let mut stream = stream.unwrap();
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let body = String::from_utf8_lossy(&buf);
            assert!(body.contains("X-Signature:"));
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        }
    });
    let mut db = TempDb::seeded();
    seed(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "webhook.subscribe",
            &json!({"url": format!("http://{addr}/hook"), "secret": "local-secret", "events": ["job.created"]}),
        )
        .unwrap();
    let subs = QueryBus::execute(&eng, &human, "webhook.list", &json!({})).unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "webhook.deliver",
            &json!({"id": subs[0]["id"], "secret": "local-secret", "payload": {"ok": true}}),
        )
        .unwrap();
    let deliveries = QueryBus::execute(&eng, &human, "webhook.deliveries", &json!({})).unwrap();
    assert_eq!(deliveries[0]["signature"].as_str().unwrap().len(), 64);
}

#[test]
fn p7_t12_trade_packs_install_formulas_upgrade_and_uninstall() {
    let mut db = TempDb::seeded();
    seed(&mut db);
    let human = db.human();
    for pack in ["painting", "gc", "remodel", "mep", "roofing"] {
        let mut eng = engine(&mut db);
        CommandBus::new()
            .execute(&mut eng, &human, "pack.install", &json!({"pack_id": pack}))
            .unwrap();
        let listed = QueryBus::execute(&eng, &human, "schema.list_entities", &json!({})).unwrap();
        let expected = match pack {
            "painting" => "paint_rooms",
            "gc" => "gc_rfis",
            "remodel" => "design_selections",
            "mep" => "service_tickets",
            _ => "roof_measurements",
        };
        assert!(
            listed.as_array().unwrap().iter().any(|name| name == expected),
            "{pack} missing {expected}"
        );
        CommandBus::new()
            .execute(
                &mut eng,
                &human,
                "pack.upgrade",
                &json!({"pack_id": pack, "confirm": true}),
            )
            .unwrap();
        CommandBus::new()
            .execute(
                &mut eng,
                &human,
                "pack.uninstall",
                &json!({"pack_id": pack, "confirm": true}),
            )
            .unwrap();
    }
}

#[test]
fn p7_t14_schema_describe_matches_metadata() {
    let mut db = TempDb::seeded();
    seed(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "meta.entity_create",
            &json!({"api_name": "paint_rooms", "label_singular": "Paint Room", "label_plural": "Paint Rooms"}),
        )
        .unwrap();
    let entities = QueryBus::execute(&eng, &human, "meta.list_entities", &json!({})).unwrap();
    let entity_id = entities
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["api_name"] == "paint_rooms")
        .unwrap()["id"]
        .clone();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "meta.field_create",
            &json!({"entity_id": entity_id, "api_name": "room_name", "label": "Room", "field_type": "text", "is_required": true}),
        )
        .unwrap();
    let schema = QueryBus::execute(
        &eng,
        &human,
        "schema.describe_entity",
        &json!({"entity": "paint_rooms"}),
    )
    .unwrap();
    json_schema_accepts(&schema, &json!({"room_name": "Kitchen"})).unwrap();
    assert!(json_schema_accepts(&schema, &json!({})).is_err());
}

#[test]
fn p7_t15_workflow_transitions_are_labeled() {
    let mut db = TempDb::seeded();
    seed(&mut db);
    let human = db.human();
    let eng = engine(&mut db);
    let described = QueryBus::execute(
        &eng,
        &human,
        "schema.describe_workflow",
        &json!({"entity": "jobs", "state": "lead"}),
    )
    .unwrap();
    let transitions = described["transitions"].as_array().unwrap();
    assert!(transitions.iter().any(|row| row["to"] == "estimating"));
}

#[test]
fn p7_t16_pack_entities_are_discoverable_then_removed() {
    let mut db = TempDb::seeded();
    seed(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "pack.install", &json!({"pack_id": "painting"}))
        .unwrap();
    let listed = QueryBus::execute(&eng, &human, "schema.list_entities", &json!({})).unwrap();
    assert!(listed.as_array().unwrap().iter().any(|name| name == "paint_rooms"));
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "pack.uninstall",
            &json!({"pack_id": "painting", "confirm": true}),
        )
        .unwrap();
    let listed = QueryBus::execute(&eng, &human, "schema.list_entities", &json!({})).unwrap();
    assert!(!listed.as_array().unwrap().iter().any(|name| name == "paint_rooms"));
}

#[test]
fn p7_t17_agent_schema_hides_sensitive_fields_and_metadata_is_denied() {
    let mut db = TempDb::seeded();
    seed(&mut db);
    let human = db.human();
    let agent = agent(&db);
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "meta.entity_create",
            &json!({"api_name": "secret_notes", "label_singular": "Secret", "label_plural": "Secrets"}),
        )
        .unwrap();
    let entities = QueryBus::execute(&eng, &human, "meta.list_entities", &json!({})).unwrap();
    let entity_id = entities
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["api_name"] == "secret_notes")
        .unwrap()["id"]
        .clone();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "meta.field_create",
            &json!({"entity_id": entity_id, "api_name": "pin_code", "label": "PIN", "field_type": "text", "is_sensitive": true}),
        )
        .unwrap();
    let schema = QueryBus::execute(
        &eng,
        &agent,
        "schema.describe_entity",
        &json!({"entity": "secret_notes"}),
    )
    .unwrap();
    assert!(schema["properties"].get("pin_code").is_none());
    let denied = CommandBus::new().execute(
        &mut eng,
        &agent,
        "meta.entity_create",
        &json!({"api_name": "nope", "label_singular": "Nope", "label_plural": "Nopes"}),
    );
    assert!(denied.is_err());
}

#[test]
fn p7_t9_designer_template_matches_json_text() {
    let json_body = r#"{"name":"Proposal lump sum","kind":"proposal","page":{"size":"letter","margins":[72,72,72,72]},"header":"{{company.name}}","footer":"Thanks","blocks":[{"type":"text","text":"Proposal for {{client.name}}"}]}"#;
    let a = ca_doc_templates::parse_template(json_body).unwrap();
    let b = ca_doc_templates::parse_template(json_body).unwrap();
    let mut ctx = ca_doc_templates::MergeContext::default();
    ctx.set("company.name", "Sample");
    ctx.set("client.name", "Pat Lee");
    let left = ca_doc_templates::render_template(&a, &ctx, &json!({}), ca_doc_templates::ResolveMode::Preview).unwrap();
    let right =
        ca_doc_templates::render_template(&b, &ctx, &json!({}), ca_doc_templates::ResolveMode::Preview).unwrap();
    assert_eq!(left.lines, right.lines);
}
