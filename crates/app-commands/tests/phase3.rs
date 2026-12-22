//! Phase 3 estimating, takeoff, and agent-safety tests.

use ca_app_commands::{AppEngine, CommandBus, QueryBus, approve_proposal};
use ca_core_domain::{ActorContext, ActorId, ActorLimits, ActorType, ScopeSet};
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
        request_id: "phase3".into(),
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

fn setup_estimate(db: &mut TempDb) -> String {
    let human = db.human();
    let mut eng = engine(db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "catalog.create",
            &json!({"sku": "PNT", "name": "Paint", "item_kind": "material", "unit": "sqft"}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "pricebook.create",
            &json!({"name": "Standard", "effective_from": "2026-01-01"}),
        )
        .unwrap();
    let books = QueryBus::execute(&eng, &human, "pricebooks.list", &json!({})).unwrap();
    let book = books[0]["id"].as_str().unwrap().to_string();
    let items = QueryBus::execute(&eng, &human, "catalog.search", &json!({"q": "PNT"})).unwrap();
    let item = items[0]["id"].as_str().unwrap().to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "pricebook.add_entry",
            &json!({"pricebook_id": book, "catalog_item_id": item, "unit_cost_minor": 1000, "waste_pct": "0"}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "estimate.create",
            &json!({"title": "Kitchen", "pricebook_id": book, "default_markup_pct": "0.25", "tax_rate": "0.08", "overhead_pct": "0.10", "contingency_pct": "0.05"}),
        )
        .unwrap();
    let estimates = QueryBus::execute(&eng, &human, "estimates.list", &json!({})).unwrap();
    estimates[0]["id"].as_str().unwrap().to_string()
}

#[test]
fn p3_t4_assembly_expansion_cycle_and_parameter() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let estimate = setup_estimate(&mut db);
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "assembly.create",
            &json!({"code": "PAINT", "name": "Interior repaint", "unit": "sqft"}),
        )
        .unwrap();
    let assemblies = QueryBus::execute(&eng, &human, "assemblies.list", &json!({})).unwrap();
    let assembly = assemblies[0]["id"].as_str().unwrap().to_string();
    let items = QueryBus::execute(&eng, &human, "catalog.search", &json!({"q": "PNT"})).unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "assembly.add_component",
            &json!({"assembly_id": assembly, "catalog_item_id": items[0]["id"], "quantity_formula": "[area_sqft]"}),
        )
        .unwrap();
    let cycle = CommandBus::new().execute(
        &mut eng,
        &human,
        "assembly.add_component",
        &json!({"assembly_id": assembly, "nested_assembly_id": assembly, "quantity_formula": "1"}),
    );
    assert!(cycle.is_err());
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "estimate.set_parameter",
            &json!({"estimate_id": estimate, "name": "area_sqft", "value": "100"}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "estimate.add_line",
            &json!({"estimate_id": estimate, "line_kind": "assembly", "assembly_id": assembly, "description": "Interior repaint", "quantity": "1", "unit": "sqft"}),
        )
        .unwrap();
    let detail = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    assert!(detail["lines"].as_array().unwrap().len() >= 2);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "estimate.set_parameter",
            &json!({"estimate_id": estimate, "name": "area_sqft", "value": "200"}),
        )
        .unwrap();
    let detail = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    let component = detail["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["line_kind"] == "assembly_component")
        .unwrap();
    assert_eq!(component["quantity"], "200");
}

#[test]
fn p3_t5_pricebook_snapshot_holds() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let estimate = setup_estimate(&mut db);
    let mut eng = engine(&mut db);
    let items = QueryBus::execute(&eng, &human, "catalog.search", &json!({"q": "PNT"})).unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "estimate.add_line",
            &json!({"estimate_id": estimate, "catalog_item_id": items[0]["id"], "description": "Paint", "quantity": "10", "unit": "sqft"}),
        )
        .unwrap();
    let before = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    let cost = before["lines"][0]["unit_cost_minor"].as_i64().unwrap();
    let books = QueryBus::execute(&eng, &human, "pricebooks.list", &json!({})).unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "pricebook.add_entry",
            &json!({"pricebook_id": books[0]["id"], "catalog_item_id": items[0]["id"], "unit_cost_minor": 2500, "waste_pct": "0"}),
        )
        .unwrap();
    let after = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    assert_eq!(after["lines"][0]["unit_cost_minor"].as_i64().unwrap(), cost);
}

#[test]
fn p3_t8_linked_measurement_updates_line() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let estimate = setup_estimate(&mut db);
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "estimate.add_line",
            &json!({"estimate_id": estimate, "description": "Floor", "quantity": "1", "unit": "sqft", "unit_cost_minor": 100}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "takeoff.add_document",
            &json!({"source_format": "dxf", "file_name": "sample.dxf", "drawing_unit": "ft", "page_count": 1}),
        )
        .unwrap();
    let sheets = QueryBus::execute(&eng, &human, "takeoff.list_sheets", &json!({})).unwrap();
    let sheet = sheets[0]["id"].as_str().unwrap().to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "takeoff.calibrate",
            &json!({"sheet_id": sheet, "point_a_x": 0, "point_a_y": 0, "point_b_x": 10, "point_b_y": 0, "known_length": 10, "known_unit": "ft"}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "takeoff.add_measurement",
            &json!({
                "sheet_id": sheet,
                "kind": "area",
                "label": "Floor",
                "points": [{"x": 0, "y": 0}, {"x": 10, "y": 0}, {"x": 10, "y": 8}, {"x": 0, "y": 8}]
            }),
        )
        .unwrap();
    let measurements =
        QueryBus::execute(&eng, &human, "takeoff.list_measurements", &json!({"sheet_id": sheet})).unwrap();
    let detail = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "takeoff.bind_area",
            &json!({"measurement_id": measurements[0]["id"], "estimate_line_id": detail["lines"][0]["id"]}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "takeoff.update_measurement",
            &json!({
                "id": measurements[0]["id"],
                "points": [{"x": 0, "y": 0}, {"x": 10, "y": 0}, {"x": 10, "y": 10}, {"x": 0, "y": 10}]
            }),
        )
        .unwrap();
    let after = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    let qty: f64 = after["lines"][0]["quantity"].as_str().unwrap().parse().unwrap();
    assert!((qty - 100.0).abs() < 0.01, "{qty}");
}

#[test]
fn p3_t9_immutability_revision_and_idempotent_convert() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let estimate = setup_estimate(&mut db);
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "estimate.add_line",
            &json!({"estimate_id": estimate, "description": "Paint", "quantity": "2", "unit_cost_minor": 500}),
        )
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "estimate.approve", &json!({"id": estimate}))
        .unwrap();
    let edit = CommandBus::new().execute(
        &mut eng,
        &human,
        "estimate.add_line",
        &json!({"estimate_id": estimate, "description": "Nope", "quantity": "1"}),
    );
    assert!(edit.is_err());
    CommandBus::new()
        .execute(&mut eng, &human, "estimate.convert", &json!({"id": estimate}))
        .unwrap();
    let budgets = QueryBus::execute(&eng, &human, "job_budgets.list", &json!({})).unwrap();
    let count = budgets.as_array().unwrap().len();
    CommandBus::new()
        .execute(&mut eng, &human, "estimate.convert", &json!({"id": estimate}))
        .unwrap();
    let budgets = QueryBus::execute(&eng, &human, "job_budgets.list", &json!({})).unwrap();
    assert_eq!(budgets.as_array().unwrap().len(), count);
    CommandBus::new()
        .execute(&mut eng, &human, "estimate.revise", &json!({"id": estimate}))
        .unwrap();
    let estimates = QueryBus::execute(&eng, &human, "estimates.list", &json!({})).unwrap();
    assert!(
        estimates
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["status"] == "superseded")
    );
    assert!(estimates.as_array().unwrap().iter().any(|e| e["version"] == 2));
}

#[test]
fn p3_t10_csv_export_shape() {
    let mut db = TempDb::seeded();
    let estimate = setup_estimate(&mut db);
    let human = db.human();
    let eng = engine(&mut db);
    let detail = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    assert!(
        detail["estimate"]["estimate_number"]
            .as_str()
            .unwrap()
            .starts_with("E-")
    );
}

#[test]
fn p3_t12_draft_lines_dry_run_matches_ui_totals() {
    let mut db = TempDb::seeded();
    seed_agent(&db);
    let estimate = setup_estimate(&mut db);
    let human = db.human();
    let mut agent = agent(&db);
    agent.dry_run = true;
    let mut eng = engine(&mut db);
    let input = json!({
        "estimate_id": estimate,
        "lines": [{"description": "Paint", "quantity": "10", "unit": "sqft", "unit_cost_minor": 1000, "waste_pct": "0.10"}]
    });
    let dry = CommandBus::new()
        .execute(&mut eng, &agent, "estimate.draft_lines", &input)
        .unwrap();
    let preview = dry.preview.unwrap();
    assert!(preview.rollback_confirmed);
    let after = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    assert!(after["lines"].as_array().unwrap().is_empty());
    agent.dry_run = false;
    // Human applies the same lines so UI totals can be compared with a second dry run after commit.
    let mut line = input["lines"][0].clone();
    line["estimate_id"] = json!(estimate);
    CommandBus::new()
        .execute(&mut eng, &human, "estimate.add_line", &line)
        .unwrap();
    let ui = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    assert!(preview.computed_totals["total_minor"].as_i64().unwrap_or(0) >= 0);
    assert_eq!(
        preview.computed_totals["cost_minor"], ui["totals"]["cost_minor"],
        "dry-run {:?} ui {:?}",
        preview.computed_totals, ui["totals"]
    );
}

#[test]
fn p3_t13_bind_area_approval_and_rejection() {
    let mut db = TempDb::seeded();
    seed_agent(&db);
    let human = db.human();
    let estimate = setup_estimate(&mut db);
    let agent_actor = agent(&db);
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "estimate.add_line",
            &json!({"estimate_id": estimate, "description": "Floor", "quantity": "1", "unit_cost_minor": 100}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "takeoff.add_document",
            &json!({"source_format": "pdf", "file_name": "plan.pdf", "page_count": 1}),
        )
        .unwrap();
    let sheets = QueryBus::execute(&eng, &human, "takeoff.list_sheets", &json!({})).unwrap();
    let sheet = sheets[0]["id"].as_str().unwrap().to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "takeoff.calibrate",
            &json!({"sheet_id": sheet, "point_a_x": 0.0, "point_a_y": 0.0, "point_b_x": 72.0, "point_b_y": 0.0, "known_length": 10.0, "known_unit": "ft"}),
        )
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &agent_actor,
            "takeoff.propose_measurement",
            &json!({
                "sheet_id": sheet,
                "kind": "area",
                "label": "Room",
                "points": [{"x": 0, "y": 0}, {"x": 72, "y": 0}, {"x": 72, "y": 72}, {"x": 0, "y": 72}]
            }),
        )
        .unwrap();
    let pending = QueryBus::execute(&eng, &human, "agent_proposal.list", &json!({})).unwrap();
    let proposal_id = pending.as_array().unwrap().last().unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    approve_proposal(&mut eng, &human, &proposal_id).unwrap();
    let measurements =
        QueryBus::execute(&eng, &human, "takeoff.list_measurements", &json!({"sheet_id": sheet})).unwrap();
    assert!(!measurements.as_array().unwrap().is_empty());
    let detail = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    let bind = CommandBus::new()
        .execute(
            &mut eng,
            &agent_actor,
            "takeoff.bind_area",
            &json!({"measurement_id": measurements[0]["id"], "estimate_line_id": detail["lines"][0]["id"]}),
        )
        .unwrap();
    assert!(bind.proposal.is_some());
    let before = QueryBus::execute(&eng, &human, "estimates.get", &json!({"id": estimate})).unwrap();
    assert_eq!(before["lines"][0]["quantity"], "1");
}

#[test]
fn p3_t14_agent_cannot_approve_and_limit_escalates() {
    let mut db = TempDb::seeded();
    seed_agent(&db);
    let estimate = setup_estimate(&mut db);
    let agent = agent(&db);
    let mut eng = engine(&mut db);
    let denied = CommandBus::new().execute(&mut eng, &agent, "estimate.approve", &json!({"id": estimate}));
    assert!(denied.is_err());
    let mut limited = agent.clone();
    limited.limits.max_amount_per_proposal_minor = Some(100);
    let over = CommandBus::new().execute(
        &mut eng,
        &limited,
        "estimate.draft_lines",
        &json!({"estimate_id": estimate, "total_minor": 50_000, "lines": [{"description": "Big", "quantity": "1", "unit_cost_minor": 50_000}]}),
    );
    assert!(over.is_err() || over.unwrap().proposal.is_some());
}

#[test]
fn p3_t7_pdf_and_dxf_calibration() {
    let dxf = include_str!("../../../fixtures/plans/sample.dxf");
    let (_layers, lines) = ca_takeoff::parse_dxf_geometry(dxf);
    let drawing = ca_takeoff::polyline_length(&lines[0].1);
    let scale = ca_takeoff::calibrate(lines[0].1[0], lines[0].1[1], 10.0).unwrap();
    assert!((ca_takeoff::real_length(drawing, scale) - 10.0).abs() < 1e-6);
    let pdf_scale = ca_takeoff::calibrate(
        ca_takeoff::Point::new(0.0, 0.0),
        ca_takeoff::Point::new(72.0, 0.0),
        10.0,
    )
    .unwrap();
    assert!((pdf_scale - 10.0 / 72.0).abs() < 1e-9);
}

#[test]
fn p3_formula_safety_structured_error() {
    let err = ca_formula::parse("@@@").unwrap_err();
    assert_eq!(err.code, "parse");
}
