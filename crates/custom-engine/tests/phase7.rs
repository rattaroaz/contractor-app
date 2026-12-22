//! Phase 7 metadata, workflow, view, and pack unit tests.

use ca_custom_engine::{
    FieldDef, GuardContext, TransitionDecision, aggregate_pivot, api_name_ok, compile_condition, evaluate_guard,
    json_schema_accepts, load_bundled_pack, recompute_formulas, rollup_values, validate_record, validate_view_config,
};
use ca_formula::{Context, eval};
use serde_json::json;

fn field(api: &str, kind: &str, required: bool) -> FieldDef {
    FieldDef {
        api_name: api.into(),
        label: api.into(),
        field_type: kind.into(),
        is_required: required,
        is_unique: false,
        options: vec!["Flat".into(), "Satin".into()],
        formula_expression: None,
        validation: json!({}),
    }
}

#[test]
fn p7_t1_metadata_validation_every_field_type_and_api_name() {
    assert!(api_name_ok("paint_rooms"));
    assert!(!api_name_ok("Paint"));
    assert!(!api_name_ok("1room"));
    assert!(!api_name_ok("select"));
    for kind in ca_custom_engine::FIELD_TYPES {
        let mut def = field("sample", kind, false);
        let value = match *kind {
            "integer" | "currency" => json!(2),
            "decimal" | "percent" | "area_unit" | "linear_unit" => json!(1.5),
            "boolean" => json!(true),
            "multi_select" => json!(["Flat"]),
            "gps_pin" => json!({"lat": 33.4, "lon": -112.0}),
            "email" => json!("pat@example.com"),
            "url" => json!("https://example.com"),
            "date" => json!("2026-12-20"),
            "datetime" => json!("2026-12-20T12:00:00Z"),
            "color" => json!("#1f4e79"),
            "single_select" => json!("Flat"),
            _ => json!("ok"),
        };
        def.field_type = (*kind).into();
        ca_custom_engine::validate_field_value(&def, &value).unwrap();
    }
    let required = field("room_name", "text", true);
    assert!(validate_record(&[required], &json!({}), &[]).is_err());
    let mut unique = field("code", "text", false);
    unique.is_unique = true;
    assert!(validate_record(&[unique], &json!({"code": "A"}), &[json!({"code": "A"})]).is_err());
}

#[test]
fn p7_t4_formula_fields_and_cycles() {
    let mut gallons = field("gallons", "formula", false);
    gallons.formula_expression = Some("ceil((wall_sqft * coats) / spread_rate * (1 + waste_pct))".into());
    let mut values = json!({"wall_sqft": 350, "coats": 2, "spread_rate": 350, "waste_pct": 0.1})
        .as_object()
        .cloned()
        .unwrap();
    recompute_formulas(&[gallons], &mut values).unwrap();
    assert_eq!(values["gallons"], json!(3));
    let mut a = field("a", "formula", false);
    a.formula_expression = Some("[b] + 1".into());
    let mut b = field("b", "formula", false);
    b.formula_expression = Some("[a] + 1".into());
    let mut empty = serde_json::Map::new();
    assert!(recompute_formulas(&[a, b], &mut empty).is_err());
}

#[test]
fn p7_t5_workflow_guards_and_approvals() {
    let blocked = evaluate_guard(
        Some("[deposit_paid] = true"),
        Some("Deposit invoice is unpaid"),
        &GuardContext {
            fields: vec![("deposit_paid".into(), json!(false))],
        },
    );
    assert_eq!(blocked, TransitionDecision::Blocked("Deposit invoice is unpaid".into()));
    let coi = evaluate_guard(
        Some("[coi_expired] = false"),
        Some("Sub COI is expired"),
        &GuardContext {
            fields: vec![("coi_expired".into(), json!(true))],
        },
    );
    assert_eq!(coi, TransitionDecision::Blocked("Sub COI is expired".into()));
}

#[test]
fn p7_t8_saved_views_and_pivot() {
    validate_view_config("kanban", &json!({"kanban_field": "status"})).unwrap();
    assert!(validate_view_config("kanban", &json!({})).is_err());
    let rows = vec![
        json!({"trade": "Paint", "pm": "Alex", "amount": 10}),
        json!({"trade": "Paint", "pm": "Alex", "amount": 15}),
        json!({"trade": "Roof", "pm": "Alex", "amount": 7}),
    ];
    let pivot = aggregate_pivot(&rows, "trade", "pm", "amount", "sum");
    assert_eq!(pivot[0]["value"], json!(25.0));
}

#[test]
fn p7_t3_rollups_match_recompute() {
    let rolled = rollup_values("sum", &[10.0, 15.0, 7.0], 3).unwrap();
    assert_eq!(rolled, json!(32));
    let mut values = vec![4.0, 1.0, 9.0];
    for step in 0..20 {
        if step % 3 == 0 {
            values.push((step as f64) + 0.5);
        } else if !values.is_empty() {
            values.remove(0);
        }
        let incremental = rollup_values("sum", &values, values.len()).unwrap();
        let scratch: f64 = values.iter().sum();
        assert_eq!(
            incremental.as_f64().unwrap_or(incremental.as_i64().unwrap_or(0) as f64),
            scratch
        );
    }
}

#[test]
fn pack_formulas_evaluate_known_inputs() {
    for id in ca_custom_engine::bundled_pack_ids() {
        let pack = load_bundled_pack(id).unwrap();
        for formula in pack["formulas"].as_array().unwrap() {
            let mut ctx = Context::new();
            for (key, value) in formula["sample"].as_object().unwrap() {
                ctx.set(
                    key.clone(),
                    ca_formula::Value::Number(value.to_string().parse().unwrap()),
                );
            }
            let got = eval(formula["expression"].as_str().unwrap(), &ctx);
            let expected = formula["expected"].as_f64().unwrap();
            let actual: f64 = got.display().parse().unwrap();
            assert!(
                (actual - expected).abs() < 0.001,
                "{id} {} got {actual} expected {expected}",
                formula["name"]
            );
        }
    }
}

#[test]
fn condition_builder_compiles() {
    let expr = compile_condition(&json!({"op": "and", "rules": [{"field": "status", "cmp": "=", "value": "open"}]}));
    assert!(expr.contains("[status]"));
}

#[test]
fn json_schema_validator_accepts_and_rejects() {
    let schema = json!({
        "required": ["room_name"],
        "properties": {"room_name": {"type": "string"}, "wall_sqft": {"type": "number"}}
    });
    json_schema_accepts(&schema, &json!({"room_name": "Kitchen", "wall_sqft": 120.0})).unwrap();
    assert!(json_schema_accepts(&schema, &json!({"wall_sqft": 120.0})).is_err());
}
