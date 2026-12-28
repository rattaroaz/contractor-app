//! Phase 3 estimating, catalog, pricebooks, assemblies, takeoff, and conversion.

use std::collections::{BTreeMap, BTreeSet};

use ca_core_domain::{
    ActorType, Currency, Money, PricedLine, PricingMode, TaxTreatment, compute_totals, extended_cost, margin_price,
    markup_price,
};
use ca_formula::{Context, Value as FormulaValue, eval, parse};
use ca_storage_sqlite::{CompanyScope, SqliteUnitOfWork};
use ca_takeoff::{
    Point, area_minus_holes, calibrate, count_markers, perimeter, polyline_length, real_area, real_length,
};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};

use crate::bus::FieldChange;
use crate::{AppEngine, CommandError};

const MAX_ASSEMBLY_DEPTH: usize = 5;

/// Apply a Phase 3 command.
pub fn apply(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "catalog.create" => create_simple(uow, "catalog_items", input, &["sku", "name", "item_kind", "unit"]),
        "vendor.create" => create_simple(uow, "vendors", input, &["name"]),
        "pricebook.create" => create_pricebook(uow, input),
        "pricebook.add_entry" | "pricebook.updated" => add_pricebook_entry(uow, input),
        "labor_rate.create" => create_labor_rate(uow, input),
        "assembly.create" => create_assembly(uow, input),
        "assembly.add_component" => add_component(uow, input),
        "estimate.create" => create_estimate(uow, input),
        "estimate.add_section" => add_section(uow, input),
        "estimate.add_line" | "estimate.update_line" | "estimate.draft_lines" => upsert_lines(uow, name, input),
        "estimate.delete_line" => delete_line(uow, input),
        "estimate.set_parameter" => set_parameter(uow, input),
        "estimate.add_option_group" | "estimate.propose_option_group" => add_option_group(uow, input),
        "estimate.select_option" => select_option(uow, input),
        "estimate.propose_markup" => propose_markup(uow, input),
        "estimate.revise" | "estimate.propose_revision" => revise_estimate(uow, input),
        "estimate.approve" => approve_estimate(uow, input),
        "estimate.convert" | "estimates.propose_convert" => convert_estimate(uow, input),
        "estimate.save_template" => save_template(uow, input),
        "estimate.from_template" => from_template(uow, input),
        "estimate.import_lines" => import_lines(uow, input),
        "estimate.set_tax" => set_tax(uow, input),
        "tax_certificate.create" => create_simple(
            uow,
            "tax_exemption_certificates",
            input,
            &["account_id", "certificate_no", "jurisdiction", "issued_on"],
        ),
        "takeoff.add_document" => add_document(uow, input),
        "takeoff.calibrate" => calibrate_sheet(uow, input),
        "takeoff.add_measurement" | "takeoff.propose_measurement" => add_measurement(uow, input),
        "takeoff.update_measurement" => update_measurement(uow, input),
        "takeoff.delete_measurement" => delete_measurement(uow, input),
        "takeoff.bind_area" => bind_area(uow, input),
        other => crate::phase4::apply(uow, other, input),
    }
}

/// Phase 3 queries.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let scope = CompanyScope::new(actor.company_id.to_canonical()).map_err(conflict)?;
    let conn = engine.db.conn();
    match name {
        "estimates.list" => {
            let mut rows = ca_storage_sqlite::list_rows(conn, &scope, "estimates", "", &[]).map_err(conflict)?;
            hide_money(actor, &mut rows);
            Ok(Value::Array(rows))
        }
        "estimates.get" | "estimates.compute" => get_estimate(conn, &scope, actor, input),
        "catalog.search" | "catalog.list" => search_catalog(conn, &scope, input),
        "pricebooks.list" => list(conn, &scope, "pricebooks"),
        "pricebooks.get_prices" => pricebook_prices(conn, &scope, actor, input),
        "assemblies.list" => list(conn, &scope, "assemblies"),
        "assemblies.get" => get_assembly(conn, &scope, input),
        "vendors.list" => list(conn, &scope, "vendors"),
        "labor_rates.list" => list(conn, &scope, "labor_rates"),
        "takeoff.list_documents" => list(conn, &scope, "plan_documents"),
        "takeoff.list_sheets" => list_eq(conn, &scope, "plan_sheets", input, "plan_document_id"),
        "takeoff.list_measurements" => list_eq(conn, &scope, "takeoff_measurements", input, "sheet_id"),
        "takeoff.summary" => takeoff_summary(conn, &scope, input),
        "job_budgets.list" => list_eq(conn, &scope, "job_budgets", input, "job_id"),
        "conversion_drafts.list" => list_eq(conn, &scope, "conversion_drafts", input, "estimate_id"),
        "tax_certificates.list" => certificates(conn, &scope),
        "estimate.templates" => list(conn, &scope, "estimate_templates"),
        other => crate::phase4::run_query(engine, actor, other, input),
    }
}

/// Totals after a simulated write, before rollback.
pub fn preview_totals_in_uow(uow: &SqliteUnitOfWork<'_>, input: &Value) -> Value {
    let Some(id) = input
        .get("estimate_id")
        .or_else(|| input.get("id"))
        .and_then(|v| v.as_str())
    else {
        return json!({});
    };
    let Ok(estimate) = load(uow, "estimates", id) else {
        return json!({});
    };
    let Ok(lines) = rows_eq(uow, "estimate_lines", "estimate_id", id) else {
        return json!({});
    };
    totals_from_rows(&estimate, &lines).unwrap_or(json!({}))
}

fn create_simple(
    uow: &mut SqliteUnitOfWork<'_>,
    table: &str,
    input: &Value,
    required: &[&str],
) -> Result<Vec<FieldChange>, CommandError> {
    for key in required {
        req(input, key)?;
    }
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    uow.insert_synced(table, &id, &fields).map_err(conflict)?;
    Ok(vec![change(table, &id, "id", None, Some(&id))])
}

fn create_pricebook(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    req(input, "name")?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields
        .entry("effective_from")
        .or_insert_with(|| json!(uow.now_rfc3339()));
    fields.entry("currency").or_insert_with(|| json!("USD"));
    fields.entry("version").or_insert_with(|| json!(1));
    uow.insert_synced("pricebooks", &id, &fields).map_err(conflict)?;
    emit(uow, "pricebook.updated", "pricebooks", &id)?;
    Ok(vec![change(
        "pricebooks",
        &id,
        "name",
        None,
        input.get("name").and_then(|v| v.as_str()),
    )])
}

fn add_pricebook_entry(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let book = req(input, "pricebook_id")?;
    req(input, "catalog_item_id")?;
    let current = load(uow, "pricebooks", book)?;
    let version = current["version"].as_i64().unwrap_or(1) + 1;
    let mut book_fields = Map::new();
    book_fields.insert("version".into(), json!(version));
    uow.update_synced("pricebooks", book, &book_fields).map_err(conflict)?;
    let id = new_id(uow);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields
        .entry("effective_from")
        .or_insert_with(|| json!(uow.now_rfc3339()));
    fields.entry("waste_pct").or_insert_with(|| json!("0"));
    uow.insert_synced("pricebook_entries", &id, &fields).map_err(conflict)?;
    emit(uow, "pricebook.updated", "pricebooks", book)?;
    Ok(vec![change(
        "pricebook_entries",
        &id,
        "unit_cost_minor",
        None,
        Some("set"),
    )])
}

fn create_labor_rate(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    req(input, "trade")?;
    let base = input.get("base_rate_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    let burden = decimal_field(input, "burden_pct", Decimal::ZERO);
    let burdened =
        ca_core_domain::burdened_labor(&Money::from_minor(base, Currency::usd()), burden).map_err(invalid)?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert("base_rate_minor".into(), json!(base));
    fields.insert("burden_pct".into(), json!(burden.to_string()));
    fields
        .entry("billable_rate_minor")
        .or_insert_with(|| json!(burdened.minor()));
    fields
        .entry("effective_from")
        .or_insert_with(|| json!(uow.now_rfc3339()));
    uow.insert_synced("labor_rates", &id, &fields).map_err(conflict)?;
    Ok(vec![change(
        "labor_rates",
        &id,
        "trade",
        None,
        input.get("trade").and_then(|v| v.as_str()),
    )])
}

fn create_assembly(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    req(input, "code")?;
    req(input, "name")?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.entry("unit").or_insert_with(|| json!("sqft"));
    fields.entry("parameter_schema").or_insert_with(|| json!("{}"));
    uow.insert_synced("assemblies", &id, &fields).map_err(conflict)?;
    Ok(vec![change(
        "assemblies",
        &id,
        "code",
        None,
        input.get("code").and_then(|v| v.as_str()),
    )])
}

fn add_component(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let assembly_id = req(input, "assembly_id")?;
    let formula = req(input, "quantity_formula")?;
    parse(formula).map_err(|e| CommandError::validation("quantity_formula", e.message))?;
    if let Some(nested) = input.get("nested_assembly_id").and_then(|v| v.as_str()) {
        detect_assembly_cycle(uow, assembly_id, nested, 1)?;
    }
    let id = new_id(uow);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.entry("waste_pct").or_insert_with(|| json!("0"));
    uow.insert_synced("assembly_components", &id, &fields)
        .map_err(conflict)?;
    Ok(vec![change(
        "assembly_components",
        &id,
        "quantity_formula",
        None,
        Some(formula),
    )])
}

fn create_estimate(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent && input.get("status").and_then(|v| v.as_str()) == Some("approved") {
        return Err(CommandError::forbidden("agents cannot approve estimates"));
    }
    let id = id_or_new(uow, input);
    let number = match input.get("estimate_number").and_then(|v| v.as_str()) {
        Some(n) => n.to_string(),
        None => ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "estimate")
            .map_err(conflict)?,
    };
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert("estimate_number".into(), json!(number));
    fields
        .entry("title")
        .or_insert_with(|| json!(input.get("title").and_then(|v| v.as_str()).unwrap_or("Estimate")));
    fields.entry("total_minor").or_insert_with(|| json!(0));
    fields.entry("currency").or_insert_with(|| json!("USD"));
    fields.entry("version").or_insert_with(|| json!(1));
    fields.entry("status").or_insert_with(|| json!("draft"));
    fields.entry("pricing_mode").or_insert_with(|| json!("markup"));
    uow.insert_synced("estimates", &id, &fields).map_err(conflict)?;
    emit(uow, "estimate.created", "estimates", &id)?;
    Ok(vec![change("estimates", &id, "estimate_number", None, Some(&number))])
}

fn add_section(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let estimate_id = req(input, "estimate_id")?;
    ensure_editable(uow, estimate_id)?;
    req(input, "name")?;
    let id = new_id(uow);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.entry("code").or_insert_with(|| json!("A"));
    uow.insert_synced("estimate_sections", &id, &fields).map_err(conflict)?;
    Ok(vec![change(
        "estimate_sections",
        &id,
        "name",
        None,
        input.get("name").and_then(|v| v.as_str()),
    )])
}

fn upsert_lines(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let estimate_id = req(input, "estimate_id")?;
    ensure_editable(uow, estimate_id)?;
    if let Some(formula) = input.get("quantity_formula").and_then(|v| v.as_str()) {
        parse(formula).map_err(|e| CommandError::validation("quantity_formula", e.message))?;
    }
    let lines = if let Some(rows) = input.get("lines").and_then(|v| v.as_array()) {
        rows.clone()
    } else {
        vec![input.clone()]
    };
    let mut changes = Vec::new();
    for line in lines {
        if let Some(formula) = line.get("quantity_formula").and_then(|v| v.as_str()) {
            parse(formula).map_err(|e| CommandError::validation("quantity_formula", e.message))?;
        }
        if let Some(id) = line.get("id").and_then(|v| v.as_str()) {
            let mut fields = Map::new();
            copy_fields(&line, &mut fields);
            uow.update_synced("estimate_lines", id, &fields).map_err(conflict)?;
            changes.push(change("estimate_lines", id, "description", None, Some("updated")));
        } else {
            let id = new_id(uow);
            let mut fields = Map::new();
            copy_fields(&line, &mut fields);
            fields.insert("estimate_id".into(), json!(estimate_id));
            fields.entry("description").or_insert_with(|| json!("Line"));
            fields.entry("quantity").or_insert_with(|| json!("1"));
            fields.entry("unit").or_insert_with(|| json!("ea"));
            fields.entry("unit_price_minor").or_insert_with(|| json!(0));
            fields.entry("line_total_minor").or_insert_with(|| json!(0));
            snapshot_price(uow, estimate_id, &mut fields)?;
            uow.insert_synced("estimate_lines", &id, &fields).map_err(conflict)?;
            if line.get("line_kind").and_then(|v| v.as_str()) == Some("assembly")
                || line.get("assembly_id").and_then(|v| v.as_str()).is_some()
            {
                expand_assembly(uow, estimate_id, &id, &fields)?;
            }
            changes.push(change("estimate_lines", &id, "description", None, Some("added")));
        }
    }
    recalc(uow, estimate_id)?;
    if name == "estimate.draft_lines" {
        emit(uow, "estimate.lines_drafted", "estimates", estimate_id)?;
    }
    Ok(changes)
}

fn delete_line(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let estimate_id = req(input, "estimate_id")?;
    ensure_editable(uow, estimate_id)?;
    let id = req(input, "id")?;
    uow.soft_delete_synced("estimate_lines", id).map_err(conflict)?;
    recalc(uow, estimate_id)?;
    Ok(vec![change("estimate_lines", id, "deleted_at", None, Some("deleted"))])
}

fn set_parameter(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let estimate_id = req(input, "estimate_id")?;
    ensure_editable(uow, estimate_id)?;
    let name = req(input, "name")?;
    let value = req(input, "value")?;
    let existing = rows_eq(uow, "estimate_parameters", "estimate_id", estimate_id)?;
    if let Some(row) = existing.iter().find(|r| r["name"] == name) {
        let id = row["id"].as_str().unwrap_or("");
        let mut fields = Map::new();
        fields.insert("value".into(), json!(value));
        uow.update_synced("estimate_parameters", id, &fields)
            .map_err(conflict)?;
    } else {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("estimate_id".into(), json!(estimate_id));
        fields.insert("name".into(), json!(name));
        fields.insert("value".into(), json!(value));
        if let Some(unit) = input.get("unit") {
            fields.insert("unit".into(), unit.clone());
        }
        uow.insert_synced("estimate_parameters", &id, &fields)
            .map_err(conflict)?;
    }
    recalc(uow, estimate_id)?;
    Ok(vec![change(
        "estimate_parameters",
        estimate_id,
        "value",
        None,
        Some(value),
    )])
}

fn add_option_group(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let estimate_id = req(input, "estimate_id")?;
    ensure_editable(uow, estimate_id)?;
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("estimate_id".into(), json!(estimate_id));
    fields.insert(
        "name".into(),
        json!(input.get("name").and_then(|v| v.as_str()).unwrap_or("Good Better Best")),
    );
    fields.insert(
        "selection_mode".into(),
        json!(input.get("selection_mode").and_then(|v| v.as_str()).unwrap_or("single")),
    );
    uow.insert_synced("estimate_option_groups", &id, &fields)
        .map_err(conflict)?;
    if let Some(options) = input.get("options").and_then(|v| v.as_array()) {
        for option in options {
            let oid = new_id(uow);
            let mut of = Map::new();
            of.insert("group_id".into(), json!(id.clone()));
            of.insert(
                "name".into(),
                json!(option.get("name").and_then(|v| v.as_str()).unwrap_or("Option")),
            );
            of.insert(
                "tier".into(),
                json!(option.get("tier").and_then(|v| v.as_str()).unwrap_or("alternate")),
            );
            of.insert(
                "is_selected".into(),
                json!(option.get("is_selected").and_then(|v| v.as_i64()).unwrap_or(0)),
            );
            uow.insert_synced("estimate_options", &oid, &of).map_err(conflict)?;
        }
    }
    Ok(vec![change(
        "estimate_option_groups",
        &id,
        "name",
        None,
        Some("created"),
    )])
}

fn select_option(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let option = load(uow, "estimate_options", id)?;
    let group_id = option["group_id"].as_str().unwrap_or("");
    let group = load(uow, "estimate_option_groups", group_id)?;
    let estimate_id = group["estimate_id"].as_str().unwrap_or("");
    ensure_editable(uow, estimate_id)?;
    if group["selection_mode"] == "single" {
        for row in rows_eq(uow, "estimate_options", "group_id", group_id)? {
            let mut fields = Map::new();
            fields.insert("is_selected".into(), json!(0));
            uow.update_synced("estimate_options", row["id"].as_str().unwrap_or(""), &fields)
                .map_err(conflict)?;
        }
    }
    let mut fields = Map::new();
    fields.insert("is_selected".into(), json!(1));
    uow.update_synced("estimate_options", id, &fields).map_err(conflict)?;
    recalc(uow, estimate_id)?;
    Ok(vec![change(
        "estimate_options",
        id,
        "is_selected",
        Some("0"),
        Some("1"),
    )])
}

fn propose_markup(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "estimate_id").or_else(|_| req(input, "id"))?;
    ensure_editable(uow, id)?;
    let mut fields = Map::new();
    if let Some(markup) = input.get("default_markup_pct") {
        fields.insert("default_markup_pct".into(), json!(markup.to_string().trim_matches('"')));
        fields.insert("pricing_mode".into(), json!("markup"));
    }
    if let Some(margin) = input.get("default_margin_pct") {
        let parsed = decimal_from_value(margin);
        if parsed >= Decimal::ONE {
            return Err(CommandError::validation(
                "default_margin_pct",
                "margin must be less than 100%",
            ));
        }
        fields.insert("default_margin_pct".into(), json!(parsed.to_string()));
        fields.insert("pricing_mode".into(), json!("margin"));
    }
    if input.get("toggle").and_then(|v| v.as_bool()) == Some(true) {
        let estimate = load(uow, "estimates", id)?;
        let mode = if estimate["pricing_mode"] == "markup" {
            "margin"
        } else {
            "markup"
        };
        fields.insert("pricing_mode".into(), json!(mode));
    }
    uow.update_synced("estimates", id, &fields).map_err(conflict)?;
    recalc(uow, id)?;
    Ok(vec![change("estimates", id, "pricing_mode", None, Some("updated"))])
}

fn revise_estimate(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let current = load(uow, "estimates", id)?;
    let revised_id = new_id(uow);
    let version = current["version"].as_i64().unwrap_or(1) + 1;
    let mut fields = Map::new();
    for (key, value) in current.as_object().cloned().unwrap_or_default() {
        if matches!(
            key.as_str(),
            "id" | "company_id"
                | "device_id"
                | "hlc_ts"
                | "row_version"
                | "created_at"
                | "updated_at"
                | "deleted_at"
                | "created_by"
                | "updated_by"
                | "actor_type"
                | "actor_id"
                | "approval_status"
                | "proposal_id"
        ) {
            continue;
        }
        fields.insert(key, value);
    }
    fields.insert("version".into(), json!(version));
    fields.insert("status".into(), json!("draft"));
    uow.insert_synced("estimates", &revised_id, &fields).map_err(conflict)?;
    let mut old = Map::new();
    old.insert("status".into(), json!("superseded"));
    uow.update_synced("estimates", id, &old).map_err(conflict)?;
    for line in rows_eq(uow, "estimate_lines", "estimate_id", id)? {
        let lid = new_id(uow);
        let mut lf = Map::new();
        copy_row(&line, &mut lf);
        lf.insert("estimate_id".into(), json!(revised_id.clone()));
        uow.insert_synced("estimate_lines", &lid, &lf).map_err(conflict)?;
    }
    emit(uow, "estimate.revised", "estimates", &revised_id)?;
    Ok(vec![change(
        "estimates",
        &revised_id,
        "version",
        None,
        Some(&version.to_string()),
    )])
}

fn approve_estimate(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden("agents cannot approve estimates"));
    }
    let id = req(input, "id")?;
    let estimate = load(uow, "estimates", id)?;
    if estimate["status"] == "approved" {
        return convert_estimate(uow, input);
    }
    let mut fields = Map::new();
    fields.insert("status".into(), json!("approved"));
    uow.update_synced("estimates", id, &fields).map_err(conflict)?;
    if let Some(job_id) = estimate["job_id"].as_str() {
        let mut job = Map::new();
        job.insert("status".into(), json!("proposed"));
        let _ = uow.update_synced("jobs", job_id, &job);
    }
    emit(uow, "estimate.approved", "estimates", id)?;
    convert_estimate(uow, input)
}

fn convert_estimate(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id").or_else(|_| req(input, "estimate_id"))?;
    let estimate = load(uow, "estimates", id)?;
    if estimate["status"] != "approved" && uow.actor().actor_type != ActorType::Agent {
        return Err(CommandError::validation("status", "estimate must be approved"));
    }
    let job_id = estimate["job_id"].as_str().unwrap_or("").to_string();
    let existing = rows_eq(uow, "job_budgets", "source_estimate_id", id)?;
    if existing.is_empty() {
        let mut by_code: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        for line in rows_eq(uow, "estimate_lines", "estimate_id", id)? {
            let code = line["cost_code_id"].as_str().unwrap_or("").to_string();
            let entry = by_code.entry(code).or_insert((0, 0));
            entry.0 += line["extended_cost_minor"].as_i64().unwrap_or(0);
            entry.1 += line["extended_price_minor"]
                .as_i64()
                .or_else(|| line["line_total_minor"].as_i64())
                .unwrap_or(0);
        }
        if by_code.is_empty() {
            by_code.insert(String::new(), (0, estimate["total_minor"].as_i64().unwrap_or(0)));
        }
        for (code, (cost, price)) in by_code {
            let bid = new_id(uow);
            let mut fields = Map::new();
            fields.insert("job_id".into(), json!(job_id.clone()));
            if !code.is_empty() {
                fields.insert("cost_code_id".into(), json!(code));
            }
            fields.insert("source_estimate_id".into(), json!(id));
            fields.insert("original_budget_cost_minor".into(), json!(cost));
            fields.insert("original_budget_price_minor".into(), json!(price));
            uow.insert_synced("job_budgets", &bid, &fields).map_err(conflict)?;
        }
        crate::phase6::post_budget_for_estimate(uow, id)?;
    }
    let drafts = rows_eq(uow, "conversion_drafts", "estimate_id", id)?;
    if drafts.is_empty() {
        write_conversion_drafts(uow, id)?;
    }
    Ok(vec![change("estimates", id, "status", None, Some("approved"))])
}

fn write_conversion_drafts(uow: &mut SqliteUnitOfWork<'_>, estimate_id: &str) -> Result<(), CommandError> {
    let mut materials: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut subs: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for line in rows_eq(uow, "estimate_lines", "estimate_id", estimate_id)? {
        let kind = line["line_kind"].as_str().unwrap_or("item");
        let catalog = line["catalog_item_id"].as_str().unwrap_or("");
        let item_kind = if catalog.is_empty() {
            kind.to_string()
        } else {
            load(uow, "catalog_items", catalog)
                .ok()
                .and_then(|r| r["item_kind"].as_str().map(str::to_string))
                .unwrap_or_else(|| "other".into())
        };
        if item_kind == "material" {
            let vendor = load(uow, "catalog_items", catalog)
                .ok()
                .and_then(|r| r["vendor_id"].as_str().map(str::to_string))
                .unwrap_or_else(|| "unassigned".into());
            materials.entry(vendor).or_default().push(line);
        } else if item_kind == "subcontract" {
            let trade = line["description"].as_str().unwrap_or("trade").to_string();
            subs.entry(trade).or_default().push(line);
        }
    }
    for (vendor, lines) in materials {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("estimate_id".into(), json!(estimate_id));
        fields.insert("draft_kind".into(), json!("material_po"));
        fields.insert("group_key".into(), json!(vendor));
        fields.insert("body_json".into(), json!(Value::Array(lines).to_string()));
        uow.insert_synced("conversion_drafts", &id, &fields).map_err(conflict)?;
    }
    for (trade, lines) in subs {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("estimate_id".into(), json!(estimate_id));
        fields.insert("draft_kind".into(), json!("sub_work_order"));
        fields.insert("group_key".into(), json!(trade));
        fields.insert("body_json".into(), json!(Value::Array(lines).to_string()));
        uow.insert_synced("conversion_drafts", &id, &fields).map_err(conflict)?;
    }
    Ok(())
}

fn save_template(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let estimate_id = req(input, "estimate_id")?;
    let name = req(input, "name")?;
    let body = json!({
        "sections": rows_eq(uow, "estimate_sections", "estimate_id", estimate_id)?,
        "lines": rows_eq(uow, "estimate_lines", "estimate_id", estimate_id)?,
        "parameters": rows_eq(uow, "estimate_parameters", "estimate_id", estimate_id)?,
    });
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(name));
    fields.insert("body_json".into(), json!(body.to_string()));
    uow.insert_synced("estimate_templates", &id, &fields)
        .map_err(conflict)?;
    Ok(vec![change("estimate_templates", &id, "name", None, Some(name))])
}

fn from_template(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let template_id = req(input, "template_id")?;
    let template = load(uow, "estimate_templates", template_id)?;
    let created = create_estimate(uow, input)?;
    let estimate_id = created[0].row_id.clone();
    let body: Value = serde_json::from_str(template["body_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
    if let Some(lines) = body["lines"].as_array() {
        for line in lines {
            let mut copy = line.clone();
            if let Some(map) = copy.as_object_mut() {
                map.remove("id");
                map.insert("estimate_id".into(), json!(estimate_id.clone()));
            }
            upsert_lines(uow, "estimate.add_line", &copy)?;
        }
    }
    Ok(created)
}

fn import_lines(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    upsert_lines(uow, "estimate.add_line", input)
}

fn set_tax(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "estimate_id")?;
    ensure_editable(uow, id)?;
    if let Some(treatment) = input.get("tax_treatment").and_then(|v| v.as_str()) {
        TaxTreatment::parse(treatment).map_err(invalid)?;
    }
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    uow.update_synced("estimates", id, &fields).map_err(conflict)?;
    recalc(uow, id)?;
    Ok(vec![change("estimates", id, "tax_treatment", None, Some("updated"))])
}

fn add_document(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let format = req(input, "source_format")?;
    if !matches!(format, "pdf" | "dxf" | "dwg") {
        return Err(CommandError::validation(
            "source_format",
            "unsupported plan format; export to DXF or PDF",
        ));
    }
    let id = new_id(uow);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.remove("drawing_unit");
    fields.entry("page_count").or_insert_with(|| json!(1));
    uow.insert_synced("plan_documents", &id, &fields).map_err(conflict)?;
    let pages = input.get("page_count").and_then(|v| v.as_i64()).unwrap_or(1);
    for page in 0..pages {
        let sid = new_id(uow);
        let mut sheet = Map::new();
        sheet.insert("plan_document_id".into(), json!(id.clone()));
        sheet.insert("page_index".into(), json!(page));
        sheet.insert("name".into(), json!(format!("Sheet {}", page + 1)));
        uow.insert_synced("plan_sheets", &sid, &sheet).map_err(conflict)?;
        if (format == "dxf" || format == "dwg")
            && let Some(units) = input.get("drawing_unit").and_then(|v| v.as_str())
        {
            let cid = new_id(uow);
            let mut cal = Map::new();
            cal.insert("sheet_id".into(), json!(sid.clone()));
            cal.insert("point_a_x".into(), json!("0"));
            cal.insert("point_a_y".into(), json!("0"));
            cal.insert("point_b_x".into(), json!("1"));
            cal.insert("point_b_y".into(), json!("0"));
            cal.insert("known_length".into(), json!("1"));
            cal.insert("known_unit".into(), json!(units));
            cal.insert("units_per_drawing_unit".into(), json!("1"));
            cal.insert("calibrated_by".into(), json!("drawing_units"));
            uow.insert_synced("takeoff_calibrations", &cid, &cal)
                .map_err(conflict)?;
        }
    }
    Ok(vec![change("plan_documents", &id, "source_format", None, Some(format))])
}

fn calibrate_sheet(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let sheet_id = req(input, "sheet_id")?;
    let a = Point::new(f64_field(input, "point_a_x"), f64_field(input, "point_a_y"));
    let b = Point::new(f64_field(input, "point_b_x"), f64_field(input, "point_b_y"));
    let known = f64_field(input, "known_length");
    let scale = calibrate(a, b, known).map_err(|e| CommandError::validation("known_length", e.to_string()))?;
    let id = new_id(uow);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert("units_per_drawing_unit".into(), json!(scale.to_string()));
    fields.entry("known_unit").or_insert_with(|| json!("ft"));
    uow.insert_synced("takeoff_calibrations", &id, &fields)
        .map_err(conflict)?;
    recompute_sheet(uow, sheet_id, &id, scale)?;
    Ok(vec![change(
        "takeoff_calibrations",
        &id,
        "units_per_drawing_unit",
        None,
        Some("set"),
    )])
}

fn add_measurement(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let sheet_id = req(input, "sheet_id")?;
    let kind = req(input, "kind")?;
    let points = parse_points(input.get("geometry").or_else(|| input.get("points")));
    let holes = parse_holes(input.get("holes"));
    let cal = latest_calibration(uow, sheet_id)?;
    if cal.is_none() && kind != "count" {
        return Err(CommandError::validation(
            "calibration",
            "calibrate the sheet before measuring",
        ));
    }
    let scale = cal
        .as_ref()
        .and_then(|c| c["units_per_drawing_unit"].as_str())
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.0);
    let (value, unit) = measure(kind, &points, &holes, scale, input)?;
    let id = new_id(uow);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert(
        "geometry_json".into(),
        json!(json!({"points": points, "holes": holes}).to_string()),
    );
    fields.insert("computed_value".into(), json!(value.to_string()));
    fields.insert("unit".into(), json!(unit));
    fields.entry("label").or_insert_with(|| json!("Measurement"));
    if let Some(cal) = &cal {
        fields.insert("calibration_id".into(), cal["id"].clone());
    }
    uow.insert_synced("takeoff_measurements", &id, &fields)
        .map_err(conflict)?;
    emit(uow, "takeoff.measurement_added", "takeoff_measurements", &id)?;
    Ok(vec![change(
        "takeoff_measurements",
        &id,
        "computed_value",
        None,
        Some(&value.to_string()),
    )])
}

fn update_measurement(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let current = load(uow, "takeoff_measurements", id)?;
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    if input.get("geometry").is_some() || input.get("points").is_some() {
        let kind = current["kind"].as_str().unwrap_or("linear");
        let points = parse_points(input.get("geometry").or_else(|| input.get("points")));
        let holes = parse_holes(input.get("holes"));
        let scale = current["calibration_id"]
            .as_str()
            .and_then(|cid| load(uow, "takeoff_calibrations", cid).ok())
            .and_then(|c| c["units_per_drawing_unit"].as_str().and_then(|s| s.parse().ok()))
            .unwrap_or(1.0);
        let (value, unit) = measure(kind, &points, &holes, scale, input)?;
        fields.insert(
            "geometry_json".into(),
            json!(json!({"points": points, "holes": holes}).to_string()),
        );
        fields.insert("computed_value".into(), json!(value.to_string()));
        fields.insert("unit".into(), json!(unit));
    }
    uow.update_synced("takeoff_measurements", id, &fields)
        .map_err(conflict)?;
    if let Some(line_id) = current["estimate_line_id"].as_str() {
        refresh_linked_line(uow, line_id, id)?;
    }
    Ok(vec![change("takeoff_measurements", id, "label", None, Some("updated"))])
}

fn delete_measurement(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    uow.soft_delete_synced("takeoff_measurements", id).map_err(conflict)?;
    Ok(vec![change(
        "takeoff_measurements",
        id,
        "deleted_at",
        None,
        Some("deleted"),
    )])
}

fn bind_area(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let measurement_id = req(input, "measurement_id")?;
    let measurement = load(uow, "takeoff_measurements", measurement_id)?;
    let value = measurement["computed_value"].as_str().unwrap_or("0");
    if let Some(line_id) = input.get("estimate_line_id").and_then(|v| v.as_str()) {
        let line = load(uow, "estimate_lines", line_id)?;
        let estimate_id = line["estimate_id"].as_str().unwrap_or("");
        ensure_editable(uow, estimate_id)?;
        let mut fields = Map::new();
        fields.insert("quantity".into(), json!(value));
        fields.insert("takeoff_measurement_id".into(), json!(measurement_id));
        uow.update_synced("estimate_lines", line_id, &fields)
            .map_err(conflict)?;
        let mut m = Map::new();
        m.insert("estimate_line_id".into(), json!(line_id));
        uow.update_synced("takeoff_measurements", measurement_id, &m)
            .map_err(conflict)?;
        recalc(uow, estimate_id)?;
    }
    if let Some(parameter_id) = input.get("estimate_parameter_id").and_then(|v| v.as_str()) {
        let param = load(uow, "estimate_parameters", parameter_id)?;
        let estimate_id = param["estimate_id"].as_str().unwrap_or("");
        ensure_editable(uow, estimate_id)?;
        let mut fields = Map::new();
        fields.insert("value".into(), json!(value));
        fields.insert("takeoff_measurement_id".into(), json!(measurement_id));
        uow.update_synced("estimate_parameters", parameter_id, &fields)
            .map_err(conflict)?;
        recalc(uow, estimate_id)?;
    }
    emit(uow, "takeoff.area_bound", "takeoff_measurements", measurement_id)?;
    Ok(vec![change(
        "takeoff_measurements",
        measurement_id,
        "estimate_line_id",
        None,
        input.get("estimate_line_id").and_then(|v| v.as_str()),
    )])
}

fn get_estimate(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    let id = req(input, "id")?;
    let mut estimate = ca_storage_sqlite::get_row(conn, scope, "estimates", id)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found("estimate not found"))?;
    let sections =
        ca_storage_sqlite::list_rows_eq(conn, scope, "estimate_sections", "estimate_id", id).map_err(conflict)?;
    let mut lines =
        ca_storage_sqlite::list_rows_eq(conn, scope, "estimate_lines", "estimate_id", id).map_err(conflict)?;
    lines.sort_by_key(|l| l["sort_order"].as_i64().unwrap_or(0));
    let groups =
        ca_storage_sqlite::list_rows_eq(conn, scope, "estimate_option_groups", "estimate_id", id).map_err(conflict)?;
    let parameters =
        ca_storage_sqlite::list_rows_eq(conn, scope, "estimate_parameters", "estimate_id", id).map_err(conflict)?;
    let totals = totals_from_rows(&estimate, &lines)?;
    let options = option_side_by_side(&estimate, &lines, conn, scope)?;
    hide_money_row(actor, estimate.as_object_mut());
    hide_money(actor, &mut lines);
    Ok(json!({
        "estimate": estimate,
        "sections": sections,
        "lines": lines,
        "options": groups,
        "parameters": parameters,
        "totals": totals,
        "option_totals": options
    }))
}

fn totals_from_rows(estimate: &Value, lines: &[Value]) -> Result<Value, CommandError> {
    let mode = if estimate["pricing_mode"] == "margin" {
        PricingMode::Margin
    } else {
        PricingMode::Markup
    };
    let treatment = TaxTreatment::parse(
        estimate["tax_treatment"]
            .as_str()
            .unwrap_or("separated_materials_taxed"),
    )
    .unwrap_or(TaxTreatment::SeparatedMaterialsTaxed);
    let priced: Vec<PricedLine> = lines
        .iter()
        .filter(|l| l["line_kind"] != "text" && l["line_kind"] != "subtotal")
        .map(|line| PricedLine {
            quantity: decimal_from_value(&line["quantity"]),
            waste: decimal_from_value(&line["waste_pct"]),
            unit_cost: Money::from_minor(
                line["unit_cost_minor"]
                    .as_i64()
                    .unwrap_or_else(|| line["unit_price_minor"].as_i64().unwrap_or(0)),
                Currency::usd(),
            ),
            markup: line["markup_pct"].as_str().map(decimal_from_str),
            margin: line["margin_pct"].as_str().map(decimal_from_str),
            taxable: Some(line["taxable"].as_i64().unwrap_or(1) != 0),
            is_material: true,
        })
        .collect();
    let totals = compute_totals(
        &priced,
        &ca_core_domain::TotalsInput {
            mode,
            default_markup: decimal_from_value(&estimate["default_markup_pct"]),
            default_margin: decimal_from_value(&estimate["default_margin_pct"]),
            overhead_pct: decimal_from_value(&estimate["overhead_pct"]),
            contingency_pct: decimal_from_value(&estimate["contingency_pct"]),
            tax_rate: decimal_from_value(&estimate["tax_rate"]),
            treatment,
            tax_on_gross: estimate["tax_on_gross"].as_i64().unwrap_or(1) != 0,
            retainage_pct: decimal_from_value(&estimate["retainage_pct"]),
            currency: Currency::usd(),
        },
    )
    .map_err(invalid)?;
    Ok(json!({
        "cost_minor": totals.cost.minor(),
        "price_minor": totals.price.minor(),
        "overhead_minor": totals.overhead.minor(),
        "contingency_minor": totals.contingency.minor(),
        "tax_minor": totals.tax.minor(),
        "total_minor": totals.total.minor(),
        "gross_profit_minor": totals.gross_profit.minor(),
        "margin_bp": totals.margin_bp
    }))
}

fn option_side_by_side(
    estimate: &Value,
    lines: &[Value],
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
) -> Result<Value, CommandError> {
    let base = totals_from_rows(estimate, lines)?;
    let mut out = vec![json!({"tier": "base", "total_minor": base["total_minor"]})];
    let groups = ca_storage_sqlite::list_rows_eq(
        conn,
        scope,
        "estimate_option_groups",
        "estimate_id",
        estimate["id"].as_str().unwrap_or(""),
    )
    .map_err(conflict)?;
    for group in groups {
        let options = ca_storage_sqlite::list_rows_eq(
            conn,
            scope,
            "estimate_options",
            "group_id",
            group["id"].as_str().unwrap_or(""),
        )
        .map_err(conflict)?;
        for option in options {
            let extra: i64 = lines
                .iter()
                .filter(|l| l["option_group_id"] == group["id"])
                .map(|l| l["extended_price_minor"].as_i64().unwrap_or(0))
                .sum();
            out.push(json!({
                "tier": option["tier"],
                "name": option["name"],
                "total_minor": base["total_minor"].as_i64().unwrap_or(0) + extra
            }));
        }
    }
    out.sort_by(|left, right| {
        let left_tier = left["tier"].as_str().unwrap_or("");
        let right_tier = right["tier"].as_str().unwrap_or("");
        tier_rank(left_tier)
            .cmp(&tier_rank(right_tier))
            .then_with(|| left_tier.cmp(right_tier))
            .then_with(|| {
                left["name"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(right["name"].as_str().unwrap_or(""))
            })
    });
    Ok(Value::Array(out))
}

fn tier_rank(tier: &str) -> u8 {
    match tier.to_ascii_lowercase().as_str() {
        "base" => 0,
        "good" => 1,
        "better" => 2,
        "best" => 3,
        _ => 4,
    }
}

fn recalc(uow: &mut SqliteUnitOfWork<'_>, estimate_id: &str) -> Result<(), CommandError> {
    let estimate = load(uow, "estimates", estimate_id)?;
    let params = rows_eq(uow, "estimate_parameters", "estimate_id", estimate_id)?;
    let mut ctx = Context::new();
    for param in &params {
        let name = param["name"].as_str().unwrap_or("");
        let value = decimal_from_value(&param["value"]);
        ctx.set(name, FormulaValue::Number(value));
    }
    let mut lines = rows_eq(uow, "estimate_lines", "estimate_id", estimate_id)?;
    for line in &mut lines {
        if let Some(formula) = line["quantity_formula"].as_str().filter(|s| !s.is_empty()) {
            match eval(formula, &ctx) {
                FormulaValue::Number(n) => {
                    line["quantity"] = json!(n.normalize().to_string());
                }
                FormulaValue::Quantity { amount, .. } => {
                    line["quantity"] = json!(amount.normalize().to_string());
                }
                FormulaValue::Error(err) => {
                    line["quantity"] = json!(format!("#ERR {}", err.message));
                }
                other => line["quantity"] = json!(other.display()),
            }
        }
        let qty = decimal_from_value(&line["quantity"]);
        let waste = decimal_from_value(&line["waste_pct"]);
        let unit_cost = line["unit_cost_minor"]
            .as_i64()
            .unwrap_or_else(|| line["unit_price_minor"].as_i64().unwrap_or(0));
        let ext_cost = extended_cost(qty, waste, &Money::from_minor(unit_cost, Currency::usd())).map_err(invalid)?;
        let mode = estimate["pricing_mode"].as_str().unwrap_or("markup");
        let ext_price = if mode == "margin" {
            let margin = line["margin_pct"]
                .as_str()
                .map(decimal_from_str)
                .unwrap_or_else(|| decimal_from_value(&estimate["default_margin_pct"]));
            margin_price(&ext_cost, margin).map_err(invalid)?
        } else {
            let markup = line["markup_pct"]
                .as_str()
                .map(decimal_from_str)
                .unwrap_or_else(|| decimal_from_value(&estimate["default_markup_pct"]));
            markup_price(&ext_cost, markup).map_err(invalid)?
        };
        let mut fields = Map::new();
        fields.insert("quantity".into(), line["quantity"].clone());
        fields.insert("extended_cost_minor".into(), json!(ext_cost.minor()));
        fields.insert("extended_price_minor".into(), json!(ext_price.minor()));
        fields.insert("unit_price_minor".into(), json!(ext_price.minor()));
        fields.insert("line_total_minor".into(), json!(ext_price.minor()));
        uow.update_synced("estimate_lines", line["id"].as_str().unwrap_or(""), &fields)
            .map_err(conflict)?;
    }
    let lines = rows_eq(uow, "estimate_lines", "estimate_id", estimate_id)?;
    let totals = totals_from_rows(&estimate, &lines)?;
    let mut fields = Map::new();
    fields.insert("subtotal_minor".into(), totals["price_minor"].clone());
    fields.insert("tax_minor".into(), totals["tax_minor"].clone());
    fields.insert("total_minor".into(), totals["total_minor"].clone());
    uow.update_synced("estimates", estimate_id, &fields).map_err(conflict)?;
    Ok(())
}

fn expand_assembly(
    uow: &mut SqliteUnitOfWork<'_>,
    estimate_id: &str,
    parent_line_id: &str,
    parent: &Map<String, Value>,
) -> Result<(), CommandError> {
    let Some(assembly_id) = parent.get("assembly_id").and_then(|v| v.as_str()) else {
        return Ok(());
    };
    expand_assembly_inner(uow, estimate_id, parent_line_id, assembly_id, 1, &mut BTreeSet::new())
}

fn expand_assembly_inner(
    uow: &mut SqliteUnitOfWork<'_>,
    estimate_id: &str,
    parent_line_id: &str,
    assembly_id: &str,
    depth: usize,
    stack: &mut BTreeSet<String>,
) -> Result<(), CommandError> {
    if depth > MAX_ASSEMBLY_DEPTH {
        return Err(CommandError::validation("assembly", "nested assembly depth exceeds 5"));
    }
    if !stack.insert(assembly_id.to_string()) {
        return Err(CommandError::validation("assembly", "assembly cycle detected"));
    }
    let components = rows_eq(uow, "assembly_components", "assembly_id", assembly_id)?;
    for (i, component) in components.iter().enumerate() {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("estimate_id".into(), json!(estimate_id));
        fields.insert("parent_line_id".into(), json!(parent_line_id));
        fields.insert("indent_level".into(), json!(depth as i64));
        fields.insert("line_kind".into(), json!("assembly_component"));
        fields.insert("sort_order".into(), json!(i as i64 + 1));
        fields.insert("quantity_formula".into(), component["quantity_formula"].clone());
        fields.insert("waste_pct".into(), component["waste_pct"].clone());
        fields.insert("quantity".into(), json!("0"));
        fields.insert("unit".into(), json!("ea"));
        fields.insert("description".into(), json!("Component"));
        fields.insert("unit_price_minor".into(), json!(0));
        fields.insert("line_total_minor".into(), json!(0));
        if let Some(item) = component["catalog_item_id"].as_str() {
            fields.insert("catalog_item_id".into(), json!(item));
            if let Ok(catalog) = load(uow, "catalog_items", item) {
                fields.insert("description".into(), catalog["name"].clone());
                fields.insert("unit".into(), catalog["unit"].clone());
            }
            snapshot_price(uow, estimate_id, &mut fields)?;
        }
        if let Some(nested) = component["nested_assembly_id"].as_str() {
            fields.insert("assembly_id".into(), json!(nested));
            fields.insert("line_kind".into(), json!("assembly"));
        }
        uow.insert_synced("estimate_lines", &id, &fields).map_err(conflict)?;
        if let Some(nested) = component["nested_assembly_id"].as_str() {
            expand_assembly_inner(uow, estimate_id, &id, nested, depth + 1, stack)?;
        }
    }
    stack.remove(assembly_id);
    Ok(())
}

fn detect_assembly_cycle(
    uow: &SqliteUnitOfWork<'_>,
    parent: &str,
    nested: &str,
    depth: usize,
) -> Result<(), CommandError> {
    if parent == nested {
        return Err(CommandError::validation(
            "nested_assembly_id",
            "assembly cycle detected",
        ));
    }
    if depth > MAX_ASSEMBLY_DEPTH {
        return Err(CommandError::validation(
            "nested_assembly_id",
            "nested assembly depth exceeds 5",
        ));
    }
    for component in rows_eq(uow, "assembly_components", "assembly_id", nested)? {
        if let Some(child) = component["nested_assembly_id"].as_str() {
            detect_assembly_cycle(uow, parent, child, depth + 1)?;
        }
    }
    Ok(())
}

fn snapshot_price(
    uow: &SqliteUnitOfWork<'_>,
    estimate_id: &str,
    fields: &mut Map<String, Value>,
) -> Result<(), CommandError> {
    let Some(item) = fields
        .get("catalog_item_id")
        .and_then(|v| v.as_str())
        .map(str::to_string)
    else {
        return Ok(());
    };
    let estimate = load(uow, "estimates", estimate_id)?;
    let Some(book) = estimate["pricebook_id"].as_str() else {
        return Ok(());
    };
    let entries = rows_eq(uow, "pricebook_entries", "pricebook_id", book)?;
    if let Some(entry) = entries.iter().rev().find(|e| e["catalog_item_id"] == item) {
        fields.insert("unit_cost_minor".into(), entry["unit_cost_minor"].clone());
        fields.insert("waste_pct".into(), entry["waste_pct"].clone());
        fields.insert("price_snapshot_at".into(), json!(uow.now_rfc3339()));
        if let Ok(catalog) = load(uow, "catalog_items", &item) {
            fields.entry("description").or_insert(catalog["name"].clone());
            fields.entry("unit").or_insert(catalog["unit"].clone());
        }
    }
    Ok(())
}

fn ensure_editable(uow: &SqliteUnitOfWork<'_>, estimate_id: &str) -> Result<(), CommandError> {
    let estimate = load(uow, "estimates", estimate_id)?;
    if estimate["status"] == "approved" {
        return Err(CommandError::forbidden(
            "approved estimates are immutable; create a revision",
        ));
    }
    Ok(())
}

fn search_catalog(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let q = input
        .get("q")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut rows = ca_storage_sqlite::list_rows(conn, scope, "catalog_items", "", &[]).map_err(conflict)?;
    if !q.is_empty() {
        rows.retain(|row| {
            row["name"].as_str().unwrap_or("").to_ascii_lowercase().contains(&q)
                || row["sku"].as_str().unwrap_or("").to_ascii_lowercase().contains(&q)
        });
    }
    Ok(Value::Array(rows))
}

fn pricebook_prices(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    let id = req(input, "id").or_else(|_| req(input, "pricebook_id"))?;
    let mut rows =
        ca_storage_sqlite::list_rows_eq(conn, scope, "pricebook_entries", "pricebook_id", id).map_err(conflict)?;
    hide_money(actor, &mut rows);
    Ok(Value::Array(rows))
}

fn get_assembly(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let id = req(input, "id")?;
    let assembly = ca_storage_sqlite::get_row(conn, scope, "assemblies", id)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found("assembly not found"))?;
    let components =
        ca_storage_sqlite::list_rows_eq(conn, scope, "assembly_components", "assembly_id", id).map_err(conflict)?;
    Ok(json!({"assembly": assembly, "components": components}))
}

fn takeoff_summary(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let rows = if let Some(sheet) = input.get("sheet_id").and_then(|v| v.as_str()) {
        ca_storage_sqlite::list_rows_eq(conn, scope, "takeoff_measurements", "sheet_id", sheet).map_err(conflict)?
    } else {
        ca_storage_sqlite::list_rows(conn, scope, "takeoff_measurements", "", &[]).map_err(conflict)?
    };
    let mut by_label: BTreeMap<String, f64> = BTreeMap::new();
    for row in &rows {
        let label = row["label"].as_str().unwrap_or("").to_string();
        let value = row["computed_value"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);
        *by_label.entry(label).or_insert(0.0) += value;
    }
    Ok(json!({"measurements": rows, "totals_by_label": by_label}))
}

fn certificates(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Value, CommandError> {
    let mut rows =
        ca_storage_sqlite::list_rows(conn, scope, "tax_exemption_certificates", "", &[]).map_err(conflict)?;
    let today = chrono::Utc::now().date_naive().to_string();
    for row in &mut rows {
        let expired = row["expires_on"].as_str().map(|d| d < today.as_str()).unwrap_or(false);
        if let Some(map) = row.as_object_mut() {
            map.insert("expired".into(), json!(expired));
            if expired {
                map.insert("warning".into(), json!("Certificate expired"));
            }
        }
    }
    Ok(Value::Array(rows))
}

fn measure(
    kind: &str,
    points: &[Value],
    holes: &[Vec<Value>],
    scale: f64,
    input: &Value,
) -> Result<(Decimal, String), CommandError> {
    let pts: Vec<Point> = points
        .iter()
        .map(|p| Point::new(p["x"].as_f64().unwrap_or(0.0), p["y"].as_f64().unwrap_or(0.0)))
        .collect();
    let hole_pts: Vec<Vec<Point>> = holes
        .iter()
        .map(|hole| {
            hole.iter()
                .map(|p| Point::new(p["x"].as_f64().unwrap_or(0.0), p["y"].as_f64().unwrap_or(0.0)))
                .collect()
        })
        .collect();
    let multiplier = f64_field(input, "multiplier").max(1.0);
    let (raw, unit) = match kind {
        "linear" => (real_length(polyline_length(&pts), scale), "ft"),
        "perimeter" => (real_length(perimeter(&pts), scale), "ft"),
        "area" => (real_area(area_minus_holes(&pts, &hole_pts), scale), "sqft"),
        "count" => (count_markers(&pts) as f64, "ea"),
        other => return Err(CommandError::validation("kind", format!("unknown kind {other}"))),
    };
    let value = Decimal::from_f64_retain(raw * multiplier).unwrap_or(Decimal::ZERO);
    Ok((value, unit.into()))
}

fn recompute_sheet(
    uow: &mut SqliteUnitOfWork<'_>,
    sheet_id: &str,
    calibration_id: &str,
    scale: f64,
) -> Result<(), CommandError> {
    for row in rows_eq(uow, "takeoff_measurements", "sheet_id", sheet_id)? {
        let geometry: Value = serde_json::from_str(row["geometry_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
        let points = geometry["points"].as_array().cloned().unwrap_or_default();
        let holes = geometry["holes"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|h| h.as_array().cloned().unwrap_or_default())
            .collect::<Vec<_>>();
        let (value, unit) = measure(row["kind"].as_str().unwrap_or("linear"), &points, &holes, scale, &row)?;
        let mut fields = Map::new();
        fields.insert("computed_value".into(), json!(value.to_string()));
        fields.insert("unit".into(), json!(unit));
        fields.insert("calibration_id".into(), json!(calibration_id));
        uow.update_synced("takeoff_measurements", row["id"].as_str().unwrap_or(""), &fields)
            .map_err(conflict)?;
        if let Some(line_id) = row["estimate_line_id"].as_str() {
            refresh_linked_line(uow, line_id, row["id"].as_str().unwrap_or(""))?;
        }
    }
    Ok(())
}

fn refresh_linked_line(
    uow: &mut SqliteUnitOfWork<'_>,
    line_id: &str,
    measurement_id: &str,
) -> Result<(), CommandError> {
    let measurement = load(uow, "takeoff_measurements", measurement_id)?;
    let line = load(uow, "estimate_lines", line_id)?;
    let estimate_id = line["estimate_id"].as_str().unwrap_or("");
    if load(uow, "estimates", estimate_id)?["status"] == "approved" {
        return Ok(());
    }
    let mut fields = Map::new();
    fields.insert("quantity".into(), measurement["computed_value"].clone());
    uow.update_synced("estimate_lines", line_id, &fields)
        .map_err(conflict)?;
    recalc(uow, estimate_id)
}

fn latest_calibration(uow: &SqliteUnitOfWork<'_>, sheet_id: &str) -> Result<Option<Value>, CommandError> {
    let mut rows = rows_eq(uow, "takeoff_calibrations", "sheet_id", sheet_id)?;
    Ok(rows.pop())
}

fn list(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, table: &str) -> Result<Value, CommandError> {
    Ok(Value::Array(
        ca_storage_sqlite::list_rows(conn, scope, table, "", &[]).map_err(conflict)?,
    ))
}

fn list_eq(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    input: &Value,
    column: &str,
) -> Result<Value, CommandError> {
    if let Some(value) = input.get(column).and_then(|v| v.as_str()) {
        Ok(Value::Array(
            ca_storage_sqlite::list_rows_eq(conn, scope, table, column, value).map_err(conflict)?,
        ))
    } else {
        list(conn, scope, table)
    }
}

fn hide_money(actor: &ca_core_domain::ActorContext, rows: &mut [Value]) {
    for row in rows {
        hide_money_row(actor, row.as_object_mut());
    }
}

fn hide_money_row(actor: &ca_core_domain::ActorContext, map: Option<&mut Map<String, Value>>) {
    let Some(map) = map else {
        return;
    };
    if actor.actor_type != ActorType::Agent {
        return;
    }
    let hidden_cost = actor.scopes.deny.iter().any(|s| s == "cost" || s == "estimates.cost")
        || !actor
            .scopes
            .allow
            .iter()
            .any(|s| s == "*" || s == "estimates.cost" || s == "cost");
    let hidden_margin =
        actor.scopes.deny.iter().any(|s| s == "margin") || actor.scopes.allow.iter().any(|s| s == "hide.margin");
    if hidden_cost {
        for key in [
            "unit_cost_minor",
            "extended_cost_minor",
            "default_markup_pct",
            "default_margin_pct",
        ] {
            map.remove(key);
        }
    }
    if hidden_margin {
        map.remove("default_margin_pct");
        map.remove("margin_pct");
    }
}

fn load(uow: &SqliteUnitOfWork<'_>, table: &str, id: &str) -> Result<Value, CommandError> {
    uow.load_synced(table, id)
        .map_err(conflict)?
        .map(Value::Object)
        .ok_or_else(|| CommandError::not_found(format!("{table} not found")))
}

fn rows_eq(uow: &SqliteUnitOfWork<'_>, table: &str, column: &str, value: &str) -> Result<Vec<Value>, CommandError> {
    let scope = CompanyScope::new(uow.actor().company_id.to_canonical()).map_err(conflict)?;
    ca_storage_sqlite::list_rows_eq(uow.tx(), &scope, table, column, value).map_err(conflict)
}

fn emit(uow: &mut SqliteUnitOfWork<'_>, name: &str, table: &str, id: &str) -> Result<(), CommandError> {
    uow.emit_event(name, table, id, &json!({"id": id})).map_err(conflict)?;
    Ok(())
}

fn copy_fields(input: &Value, fields: &mut Map<String, Value>) {
    if let Some(map) = input.as_object() {
        for (key, value) in map {
            if matches!(
                key.as_str(),
                "id" | "lines"
                    | "options"
                    | "dry_run"
                    | "idempotency_key"
                    | "geometry"
                    | "points"
                    | "holes"
                    | "toggle"
                    | "token"
            ) {
                continue;
            }
            fields.insert(key.clone(), value.clone());
        }
    }
}

fn copy_row(row: &Value, fields: &mut Map<String, Value>) {
    if let Some(map) = row.as_object() {
        for (key, value) in map {
            if matches!(
                key.as_str(),
                "id" | "company_id"
                    | "device_id"
                    | "hlc_ts"
                    | "row_version"
                    | "created_at"
                    | "updated_at"
                    | "deleted_at"
                    | "created_by"
                    | "updated_by"
                    | "actor_type"
                    | "actor_id"
                    | "approval_status"
                    | "proposal_id"
            ) {
                continue;
            }
            fields.insert(key.clone(), value.clone());
        }
    }
}

fn parse_points(value: Option<&Value>) -> Vec<Value> {
    match value {
        Some(Value::Array(items)) => items.clone(),
        Some(Value::Object(map)) => map
            .get("points")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default(),
        Some(Value::String(text)) => serde_json::from_str::<Value>(text)
            .ok()
            .and_then(|v| v["points"].as_array().cloned().or_else(|| v.as_array().cloned()))
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn parse_holes(value: Option<&Value>) -> Vec<Vec<Value>> {
    value
        .and_then(|v| v.as_array())
        .map(|holes| {
            holes
                .iter()
                .map(|h| h.as_array().cloned().unwrap_or_default())
                .collect()
        })
        .unwrap_or_default()
}

fn req<'a>(input: &'a Value, key: &str) -> Result<&'a str, CommandError> {
    input
        .get(key)
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| CommandError::validation(key, format!("{key} is required")))
}

fn id_or_new(uow: &SqliteUnitOfWork<'_>, input: &Value) -> String {
    input
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| new_id(uow))
}

fn new_id(uow: &SqliteUnitOfWork<'_>) -> String {
    let mut ids = ca_core_domain::SystemIdGen;
    let now = chrono::DateTime::parse_from_rfc3339(&uow.now_rfc3339())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or(0);
    ca_core_domain::IdGen::next_v7(&mut ids, now).to_canonical()
}

fn decimal_field(input: &Value, key: &str, default: Decimal) -> Decimal {
    input.get(key).map(decimal_from_value).unwrap_or(default)
}

fn decimal_from_value(value: &Value) -> Decimal {
    match value {
        Value::String(text) => decimal_from_str(text),
        Value::Number(n) => decimal_from_str(&n.to_string()),
        _ => Decimal::ZERO,
    }
}

fn decimal_from_str(text: &str) -> Decimal {
    Decimal::from_str_exact(text).unwrap_or(Decimal::ZERO)
}

fn f64_field(input: &Value, key: &str) -> f64 {
    input
        .get(key)
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(0.0)
}

fn change(table: &str, id: &str, column: &str, before: Option<&str>, after: Option<&str>) -> FieldChange {
    FieldChange {
        table: table.into(),
        row_id: id.into(),
        column: column.into(),
        before: before.map(str::to_string),
        after: after.map(str::to_string),
    }
}

fn conflict(err: impl ToString) -> CommandError {
    CommandError::conflict(err.to_string())
}

fn invalid(err: impl ToString) -> CommandError {
    CommandError::validation("input", err.to_string())
}
