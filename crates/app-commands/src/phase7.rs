//! Phase 7 customizability: metadata, workflows, automations, views, packs, plugins, and schemas.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;

use ca_core_domain::ActorType;
use ca_custom_engine::{
    FieldDef, GuardContext, TransitionDecision, aggregate_pivot, api_name_ok, compile_condition,
    describe_entity_schema, evaluate_guard, json_schema_accepts, list_builtin_entities, load_bundled_pack, pack_hash,
    recompute_formulas, rollup_values, validate_field_value, validate_manifest, validate_record, validate_view_config,
};
use ca_doc_engine::{CraftDocx, CraftPdf, DocxWriter, PdfWriter};
use ca_doc_templates::{MergeContext, ResolveMode, parse_template, render_template};
use ca_formula::{Context, eval};
use ca_plugin_host::{HostApi, Limits, Manifest, hmac_sha256_hex, parse_manifest, run_script};
use ca_storage_sqlite::{CompanyScope, SqliteUnitOfWork};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::bus::FieldChange;
use crate::{AppEngine, CommandError};

/// Apply a Phase 7 command.
pub fn apply(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "phase7.ensure_defaults" => ensure_defaults(uow),
        "meta.entity_create" => entity_create(uow, input),
        "meta.entity_update" => entity_update(uow, input),
        "meta.field_create" => field_create(uow, input),
        "meta.field_update" => field_update(uow, input),
        "meta.field_archive" => field_archive(uow, input),
        "meta.field_reorder" => field_reorder(uow, input),
        "meta.scan_invalid" => scan_invalid(uow, input),
        "custom.record_create" | "custom.propose_record" => record_create(uow, input),
        "custom.record_update" | "custom.propose_update" => record_update(uow, input),
        "custom.record_delete" => record_delete(uow, input),
        "custom.builtin_values" => builtin_values(uow, input),
        "workflow.create" => workflow_create(uow, input),
        "workflow.add_state" => workflow_add_state(uow, input),
        "workflow.add_transition" => workflow_add_transition(uow, input),
        "workflow.transition" | "custom.propose_transition" => workflow_transition(uow, input),
        "approval.decide" => approval_decide(uow, input),
        "automation.create" => automation_create(uow, input),
        "automation.add_action" => automation_add_action(uow, input),
        "automation.run" | "automation.test" => automation_run(uow, input, name == "automation.test"),
        "automation.tick" => automation_tick(uow, input),
        "form.save" => form_save(uow, input),
        "view.save" => view_save(uow, input),
        "workspace.save" => workspace_save(uow, input),
        "nav.save" => nav_save(uow, input),
        "formula.library_save" => formula_save(uow, input),
        "formula.lookup_save" => lookup_save(uow, input),
        "formula.unit_save" => unit_save(uow, input),
        "rate_card.save" => rate_card_save(uow, input),
        "rate_card.snapshot" => rate_card_snapshot(uow, input),
        "template.design_save" => template_design_save(uow, input),
        "template.duplicate" => template_duplicate(uow, input),
        "template.export" => template_export(uow, input),
        "template.import" => template_import(uow, input),
        "template.render_roles" => template_render_roles(uow, input),
        "plugin.install" => plugin_install(uow, input),
        "plugin.enable" => plugin_set_enabled(uow, input, true),
        "plugin.disable" => plugin_set_enabled(uow, input, false),
        "plugin.uninstall" => plugin_uninstall(uow, input),
        "plugin.run" => plugin_run(uow, input),
        "webhook.subscribe" => webhook_subscribe(uow, input),
        "webhook.deliver" => webhook_deliver(uow, input),
        "api_token.create" => api_token_create(uow, input),
        "api.loopback_set" => api_loopback_set(uow, input),
        "pack.install" => pack_install(uow, input, false),
        "pack.upgrade" => pack_upgrade(uow, input),
        "pack.uninstall" => pack_uninstall(uow, input),
        "pack.export" => pack_export(uow, input),
        "events.scan_phase7" => Ok(Vec::new()),
        other => crate::phase8::apply(uow, other, input),
    }
}

/// Phase 7 queries.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let scope = CompanyScope::new(actor.company_id.to_canonical()).map_err(conflict)?;
    let conn = engine.db.conn();
    match name {
        "meta.list_entities" => Ok(Value::Array(named(conn, &scope, "meta_entities", "api_name")?)),
        "meta.list_fields" => list_fields(conn, &scope, input),
        "custom.list_records" | "custom.query_records" => list_records(conn, &scope, input),
        "custom.get_record" => get_record(conn, &scope, input),
        "workflow.list" => Ok(Value::Array(named(conn, &scope, "workflows", "name")?)),
        "workflow.states" => list_child(conn, &scope, "workflow_states", "workflow_id", input, "sort_order"),
        "workflow.transitions" => list_child(conn, &scope, "workflow_transitions", "workflow_id", input, "label"),
        "automation.list" => Ok(Value::Array(named(conn, &scope, "automations", "name")?)),
        "automation.runs" => Ok(Value::Array(named(conn, &scope, "automation_runs", "created_at")?)),
        "approval.list" => Ok(Value::Array(named(conn, &scope, "approval_requests", "created_at")?)),
        "outbox.list" => Ok(Value::Array(named(conn, &scope, "notification_outbox", "created_at")?)),
        "form.list" => Ok(Value::Array(named(conn, &scope, "form_layouts", "name")?)),
        "view.list" => Ok(Value::Array(named(conn, &scope, "saved_views", "name")?)),
        "view.render" => view_render(conn, &scope, input),
        "workspace.list" => Ok(Value::Array(named(conn, &scope, "workspace_layouts", "name")?)),
        "nav.get" => nav_get(conn, &scope, actor),
        "formula.library" => Ok(Value::Array(named(conn, &scope, "formula_library", "name")?)),
        "formula.lookup_tables" => Ok(Value::Array(named(conn, &scope, "formula_lookup_tables", "name")?)),
        "formula.eval" => formula_eval(conn, &scope, input),
        "rate_cards.list" => Ok(Value::Array(named(conn, &scope, "rate_cards", "name")?)),
        "plugin.list" => Ok(Value::Array(named(conn, &scope, "plugins", "name")?)),
        "plugin.logs" => Ok(Value::Array(named(conn, &scope, "plugin_logs", "created_at")?)),
        "webhook.list" => Ok(Value::Array(named(conn, &scope, "webhook_subscriptions", "url")?)),
        "webhook.deliveries" => Ok(Value::Array(named(conn, &scope, "webhook_deliveries", "created_at")?)),
        "api.docs" => Ok(api_docs()),
        "api_tokens.list" => Ok(Value::Array(named(conn, &scope, "api_tokens", "name")?)),
        "pack.list" => pack_list(),
        "pack.preview" => pack_preview(input),
        "pack.installed" => Ok(Value::Array(named(conn, &scope, "installed_packs", "pack_id")?)),
        "schema.list_entities" => schema_list(conn, &scope, actor),
        "schema.describe_entity" => schema_describe(conn, &scope, actor, input),
        "schema.describe_workflow" => schema_workflow(conn, &scope, input),
        "schema.list_formulas" => Ok(Value::Array(named(conn, &scope, "formula_library", "name")?)),
        "schema.describe_formula" => schema_formula(conn, &scope, input),
        "schema.version" => Ok(json!({
            "schema_version": ca_storage_sqlite::read_meta_schema_version(conn, scope.company_id()).map_err(conflict)?,
            "db_schema": ca_storage_sqlite::schema_version(conn).unwrap_or(0)
        })),
        "schema.validate_record" => schema_validate(conn, &scope, actor, input),
        other => crate::phase8::run_query(engine, actor, other, input),
    }
}

/// `Some(allowed)` when a workflow exists for the entity; `None` to use the legacy table.
pub fn workflow_transition_allowed(
    uow: &SqliteUnitOfWork<'_>,
    entity_api: &str,
    from: &str,
    to: &str,
) -> Result<Option<bool>, CommandError> {
    if from == to {
        return Ok(Some(true));
    }
    let Some(entity) = find_entity(uow, entity_api)? else {
        return Ok(None);
    };
    let workflows = rows_eq(uow, "workflows", "entity_id", entity["id"].as_str().unwrap_or(""))?;
    let Some(workflow) = workflows
        .into_iter()
        .find(|row| row["is_active"].as_i64().unwrap_or(1) == 1)
    else {
        return Ok(None);
    };
    let states = rows_eq(
        uow,
        "workflow_states",
        "workflow_id",
        workflow["id"].as_str().unwrap_or(""),
    )?;
    let from_id = states
        .iter()
        .find(|row| row["api_name"].as_str() == Some(from) || row["label"].as_str() == Some(from))
        .and_then(|row| row["id"].as_str())
        .unwrap_or("");
    let to_id = states
        .iter()
        .find(|row| row["api_name"].as_str() == Some(to) || row["label"].as_str() == Some(to))
        .and_then(|row| row["id"].as_str())
        .unwrap_or("");
    if from_id.is_empty() || to_id.is_empty() {
        return Ok(Some(false));
    }
    let transitions = rows_eq(
        uow,
        "workflow_transitions",
        "workflow_id",
        workflow["id"].as_str().unwrap_or(""),
    )?;
    Ok(Some(transitions.iter().any(|row| {
        row["from_state_id"].as_str() == Some(from_id) && row["to_state_id"].as_str() == Some(to_id)
    })))
}

fn ensure_defaults(uow: &mut SqliteUnitOfWork<'_>) -> Result<Vec<FieldChange>, CommandError> {
    let existing = list_uow(uow, "meta_entities")?;
    if existing.iter().any(|row| row["api_name"] == "jobs") {
        return Ok(Vec::new());
    }
    for (api, singular, plural) in list_builtin_entities() {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("api_name".into(), json!(api));
        fields.insert("label_singular".into(), json!(singular));
        fields.insert("label_plural".into(), json!(plural));
        fields.insert("is_builtin".into(), json!(1));
        fields.insert("base_table".into(), json!(api));
        fields.insert("icon".into(), json!(""));
        insert_row(uow, "meta_entities", &id, fields)?;
        seed_builtin_workflow(uow, &id, api)?;
    }
    uow.bump_meta_schema().map_err(conflict)?;
    emit(uow, "schema.changed", "meta_entities", "defaults")?;
    Ok(vec![change(
        "meta_entities",
        "defaults",
        "api_name",
        None,
        Some("jobs"),
    )])
}

fn seed_builtin_workflow(uow: &mut SqliteUnitOfWork<'_>, entity_id: &str, api: &str) -> Result<(), CommandError> {
    let (states, transitions) = ca_custom_engine::builtin_workflow(api);
    if states.is_empty() {
        return Ok(());
    }
    let workflow_id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("entity_id".into(), json!(entity_id));
    fields.insert("name".into(), json!(format!("{api} default")));
    fields.insert("state_field".into(), json!("status"));
    fields.insert("is_active".into(), json!(1));
    fields.insert("version".into(), json!(1));
    insert_row(uow, "workflows", &workflow_id, fields)?;
    let mut ids = BTreeMap::new();
    for (index, state) in states.iter().enumerate() {
        let id = new_id(uow);
        let mut row = Map::new();
        row.insert("workflow_id".into(), json!(workflow_id));
        row.insert("api_name".into(), json!(state));
        row.insert("label".into(), json!(human(state)));
        row.insert("color".into(), json!("#1f4e79"));
        row.insert("is_initial".into(), json!(i64::from(index == 0)));
        row.insert(
            "is_terminal".into(),
            json!(i64::from(
                *state == "closed" || *state == "cancelled" || *state == "paid"
            )),
        );
        row.insert("sort_order".into(), json!(index as i64));
        insert_row(uow, "workflow_states", &id, row)?;
        ids.insert(*state, id);
    }
    for (from, to) in transitions {
        let id = new_id(uow);
        let mut row = Map::new();
        row.insert("workflow_id".into(), json!(workflow_id));
        row.insert(
            "from_state_id".into(),
            json!(ids.get(from).cloned().unwrap_or_default()),
        );
        row.insert("to_state_id".into(), json!(ids.get(to).cloned().unwrap_or_default()));
        row.insert("label".into(), json!(format!("{from} to {to}")));
        insert_row(uow, "workflow_transitions", &id, row)?;
    }
    Ok(())
}

fn entity_create(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let api = req(input, "api_name")?;
    if !api_name_ok(api) {
        return Err(CommandError::validation("api_name", "invalid api_name"));
    }
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("api_name".into(), json!(api));
    fields.insert(
        "label_singular".into(),
        json!(opt(input, "label_singular").unwrap_or(api)),
    );
    fields.insert("label_plural".into(), json!(opt(input, "label_plural").unwrap_or(api)));
    fields.insert("is_builtin".into(), json!(0));
    fields.insert("icon".into(), json!(opt(input, "icon").unwrap_or("")));
    fields.insert("description".into(), json!(opt(input, "description").unwrap_or("")));
    fields.insert(
        "agent_guidance".into(),
        json!(opt(input, "agent_guidance").unwrap_or("")),
    );
    insert_row(uow, "meta_entities", &id, fields)?;
    bump(uow)?;
    Ok(vec![change("meta_entities", &id, "api_name", None, Some(api))])
}

fn entity_update(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let id = req(input, "id")?;
    if input.get("api_name").is_some() {
        return Err(CommandError::validation("api_name", "api_name is immutable"));
    }
    let mut fields = Map::new();
    put_opt(&mut fields, input, "label_singular");
    put_opt(&mut fields, input, "label_plural");
    put_opt(&mut fields, input, "icon");
    uow.update_synced("meta_entities", id, &fields).map_err(conflict)?;
    bump(uow)?;
    Ok(vec![change(
        "meta_entities",
        id,
        "label_singular",
        None,
        opt(input, "label_singular"),
    )])
}

fn field_create(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let api = req(input, "api_name")?;
    if !api_name_ok(api) {
        return Err(CommandError::validation("api_name", "invalid api_name"));
    }
    let field_type = req(input, "field_type")?;
    if !ca_custom_engine::FIELD_TYPES.contains(&field_type) {
        return Err(CommandError::validation("field_type", "unknown field type"));
    }
    if field_type == "formula"
        && let Some(expr) = opt(input, "formula_expression")
    {
        let entity_id = req(input, "entity_id")?;
        let mut named_fields: Vec<(String, String)> = rows_eq(uow, "meta_fields", "entity_id", entity_id)?
            .into_iter()
            .filter(|row| row["field_type"] == "formula")
            .filter_map(|row| {
                Some((
                    row["api_name"].as_str()?.to_string(),
                    row["formula_expression"].as_str()?.to_string(),
                ))
            })
            .collect();
        named_fields.push((api.to_string(), expr.to_string()));
        let cycle =
            ca_formula::detect_cycle(&named_fields).map_err(|err| CommandError::validation("formula", err.message))?;
        if !cycle.is_empty() {
            return Err(CommandError::validation("formula_expression", "circular formula"));
        }
    }
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("entity_id".into(), json!(req(input, "entity_id")?));
    fields.insert("api_name".into(), json!(api));
    fields.insert("label".into(), json!(opt(input, "label").unwrap_or(api)));
    fields.insert("field_type".into(), json!(field_type));
    fields.insert("is_required".into(), json!(i64::from(flag(input, "is_required"))));
    fields.insert("is_unique".into(), json!(i64::from(flag(input, "is_unique"))));
    fields.insert(
        "default_value".into(),
        json!(input.get("default_value").cloned().unwrap_or(Value::Null).to_string()),
    );
    fields.insert(
        "options_json".into(),
        json!(input.get("options").cloned().unwrap_or(json!([])).to_string()),
    );
    put_opt(&mut fields, input, "lookup_entity_id");
    put_opt(&mut fields, input, "formula_expression");
    if let Some(rollup) = input.get("rollup_config") {
        fields.insert("rollup_config".into(), json!(rollup.to_string()));
    }
    fields.insert(
        "validation_json".into(),
        json!(input.get("validation").cloned().unwrap_or(json!({})).to_string()),
    );
    fields.insert("is_sensitive".into(), json!(i64::from(flag(input, "is_sensitive"))));
    fields.insert(
        "sort_order".into(),
        json!(input.get("sort_order").and_then(Value::as_i64).unwrap_or(0)),
    );
    fields.insert(
        "delete_behavior".into(),
        json!(opt(input, "delete_behavior").unwrap_or("restrict")),
    );
    insert_row(uow, "meta_fields", &id, fields)?;
    bump(uow)?;
    Ok(vec![change("meta_fields", &id, "api_name", None, Some(api))])
}

fn field_update(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let id = req(input, "id")?;
    if input.get("api_name").is_some() {
        return Err(CommandError::validation("api_name", "api_name is immutable"));
    }
    let current = load(uow, "meta_fields", id)?;
    if input.get("field_type").is_some() || flag(input, "is_required") {
        let scan = scan_invalid(
            uow,
            &json!({"entity_id": current["entity_id"], "field_id": id, "confirm": input.get("confirm")}),
        )?;
        if !flag(input, "confirm") && scan.iter().any(|change| change.column == "affected") {
            return Err(CommandError::validation(
                "confirm",
                "destructive field change requires confirmation",
            ));
        }
    }
    let mut fields = Map::new();
    put_opt(&mut fields, input, "label");
    put_opt(&mut fields, input, "field_type");
    if input.get("is_required").is_some() {
        fields.insert("is_required".into(), json!(i64::from(flag(input, "is_required"))));
    }
    uow.update_synced("meta_fields", id, &fields).map_err(conflict)?;
    bump(uow)?;
    Ok(vec![change("meta_fields", id, "label", None, opt(input, "label"))])
}

fn field_archive(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("is_archived".into(), json!(1));
    uow.update_synced("meta_fields", id, &fields).map_err(conflict)?;
    bump(uow)?;
    Ok(vec![change("meta_fields", id, "is_archived", Some("0"), Some("1"))])
}

fn field_reorder(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert(
        "sort_order".into(),
        json!(input.get("sort_order").and_then(Value::as_i64).unwrap_or(0)),
    );
    uow.update_synced("meta_fields", id, &fields).map_err(conflict)?;
    Ok(vec![change("meta_fields", id, "sort_order", None, Some("moved"))])
}

fn scan_invalid(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let entity_id = req(input, "entity_id")?;
    let fields = field_defs(uow, entity_id)?;
    let records = rows_eq(uow, "custom_records", "entity_id", entity_id)?;
    let mut affected = Vec::new();
    for record in records {
        let values: Value = serde_json::from_str(record["values_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
        if validate_record(&fields, &values, &[]).is_err() {
            affected.push(record["id"].as_str().unwrap_or("").to_string());
        }
    }
    Ok(vec![change(
        "custom_records",
        entity_id,
        "affected",
        None,
        Some(&affected.join(",")),
    )])
}

fn record_create(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let entity_id = req(input, "entity_id")?;
    let mut values = input.get("values").cloned().unwrap_or(json!({}));
    let fields = field_defs(uow, entity_id)?;
    apply_defaults(&fields, &mut values);
    recompute_formulas(&fields, values.as_object_mut().unwrap_or(&mut Map::new()))
        .map_err(|err| CommandError::validation("values", err.to_string()))?;
    let existing: Vec<Value> = rows_eq(uow, "custom_records", "entity_id", entity_id)?
        .into_iter()
        .filter_map(|row| serde_json::from_str(row["values_json"].as_str().unwrap_or("{}")).ok())
        .collect();
    validate_record(&fields, &values, &existing).map_err(|err| CommandError::validation("values", err))?;
    enforce_lookups(uow, &fields, &values)?;
    let id = id_or_new(uow, input);
    let display = opt(input, "display_name")
        .map(str::to_string)
        .or_else(|| values.get("name").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| "Record".into());
    let mut row = Map::new();
    row.insert("entity_id".into(), json!(entity_id));
    row.insert("display_name".into(), json!(display));
    row.insert("values_json".into(), json!(values.to_string()));
    insert_row(uow, "custom_records", &id, row)?;
    index_record(uow, entity_id, &id, &fields, &values)?;
    recompute_rollups(uow, entity_id)?;
    fire_automations(uow, "record_created", entity_id, &id, &values)?;
    Ok(vec![change(
        "custom_records",
        &id,
        "display_name",
        None,
        Some(&display),
    )])
}

fn record_update(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let current = load(uow, "custom_records", id)?;
    let entity_id = current["entity_id"].as_str().unwrap_or("").to_string();
    let mut values: Value = serde_json::from_str(current["values_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
    if let Some(patch) = input.get("values").and_then(Value::as_object)
        && let Some(map) = values.as_object_mut()
    {
        for (key, value) in patch {
            map.insert(key.clone(), value.clone());
        }
    }
    let fields = field_defs(uow, &entity_id)?;
    recompute_formulas(&fields, values.as_object_mut().unwrap_or(&mut Map::new()))
        .map_err(|err| CommandError::validation("values", err.to_string()))?;
    validate_record(&fields, &values, &[]).map_err(|err| CommandError::validation("values", err))?;
    enforce_lookups(uow, &fields, &values)?;
    let mut row = Map::new();
    row.insert("values_json".into(), json!(values.to_string()));
    put_opt(&mut row, input, "display_name");
    uow.update_synced("custom_records", id, &row).map_err(conflict)?;
    index_record(uow, &entity_id, id, &fields, &values)?;
    recompute_rollups(uow, &entity_id)?;
    fire_automations(uow, "record_updated", &entity_id, id, &values)?;
    Ok(vec![change("custom_records", id, "values_json", None, Some("updated"))])
}

fn record_delete(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    apply_delete_behavior(uow, id)?;
    uow.soft_delete_synced("custom_records", id).map_err(conflict)?;
    Ok(vec![change("custom_records", id, "deleted_at", None, Some("deleted"))])
}

fn builtin_values(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let table = req(input, "table")?;
    let id = req(input, "id")?;
    let entity = find_entity(uow, table)?.ok_or_else(|| CommandError::not_found("entity not registered"))?;
    let fields = field_defs(uow, entity["id"].as_str().unwrap_or(""))?;
    let values = input.get("custom_values").cloned().unwrap_or(json!({}));
    validate_record(&fields, &values, &[]).map_err(|err| CommandError::validation("custom_values", err))?;
    let mut row = Map::new();
    row.insert("custom_values".into(), json!(values.to_string()));
    uow.update_synced(table, id, &row).map_err(conflict)?;
    Ok(vec![change(table, id, "custom_values", None, Some("updated"))])
}

fn workflow_create(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("entity_id".into(), json!(req(input, "entity_id")?));
    fields.insert("name".into(), json!(req(input, "name")?));
    fields.insert(
        "state_field".into(),
        json!(opt(input, "state_field").unwrap_or("status")),
    );
    fields.insert("is_active".into(), json!(1));
    fields.insert("version".into(), json!(1));
    insert_row(uow, "workflows", &id, fields)?;
    bump(uow)?;
    Ok(vec![change("workflows", &id, "name", None, opt(input, "name"))])
}

fn workflow_add_state(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let api = req(input, "api_name")?;
    if !api_name_ok(api) {
        return Err(CommandError::validation("api_name", "invalid api_name"));
    }
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("workflow_id".into(), json!(req(input, "workflow_id")?));
    fields.insert("api_name".into(), json!(api));
    fields.insert("label".into(), json!(opt(input, "label").unwrap_or(api)));
    fields.insert("color".into(), json!(opt(input, "color").unwrap_or("#1f4e79")));
    fields.insert("is_initial".into(), json!(i64::from(flag(input, "is_initial"))));
    fields.insert("is_terminal".into(), json!(i64::from(flag(input, "is_terminal"))));
    fields.insert(
        "sort_order".into(),
        json!(input.get("sort_order").and_then(Value::as_i64).unwrap_or(0)),
    );
    insert_row(uow, "workflow_states", &id, fields)?;
    Ok(vec![change("workflow_states", &id, "api_name", None, Some(api))])
}

fn workflow_add_transition(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("workflow_id".into(), json!(req(input, "workflow_id")?));
    fields.insert("from_state_id".into(), json!(req(input, "from_state_id")?));
    fields.insert("to_state_id".into(), json!(req(input, "to_state_id")?));
    fields.insert("label".into(), json!(opt(input, "label").unwrap_or("Move")));
    put_opt(&mut fields, input, "guard_expression");
    put_opt(&mut fields, input, "guard_message");
    put_opt(&mut fields, input, "required_permission");
    fields.insert(
        "requires_approval".into(),
        json!(i64::from(flag(input, "requires_approval"))),
    );
    insert_row(uow, "workflow_transitions", &id, fields)?;
    bump(uow)?;
    Ok(vec![change("workflow_transitions", &id, "label", None, Some("Move"))])
}

fn workflow_transition(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let workflow_id = req(input, "workflow_id")?;
    let record_id = req(input, "record_id")?;
    let to = req(input, "to_state")?;
    let workflow = load(uow, "workflows", workflow_id)?;
    let entity = load(uow, "meta_entities", workflow["entity_id"].as_str().unwrap_or(""))?;
    let table = entity["base_table"].as_str().unwrap_or("custom_records");
    let builtin = entity["is_builtin"].as_i64().unwrap_or(0) == 1;
    let record = if builtin {
        load(uow, table, record_id)?
    } else {
        load(uow, "custom_records", record_id)?
    };
    let state_field = workflow["state_field"].as_str().unwrap_or("status");
    let from = if builtin {
        record[state_field].as_str().unwrap_or("").to_string()
    } else {
        let values: Value = serde_json::from_str(record["values_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
        values[state_field].as_str().unwrap_or("").to_string()
    };
    let states = rows_eq(uow, "workflow_states", "workflow_id", workflow_id)?;
    let from_id = state_id(&states, &from);
    let to_id = state_id(&states, to);
    let transitions = rows_eq(uow, "workflow_transitions", "workflow_id", workflow_id)?;
    let Some(transition) = transitions.iter().find(|row| {
        row["from_state_id"].as_str() == Some(from_id.as_str()) && row["to_state_id"].as_str() == Some(to_id.as_str())
    }) else {
        return Err(CommandError::validation("to_state", "transition is not allowed"));
    };
    let mut ctx = GuardContext::default();
    if builtin {
        if let Some(map) = record.as_object() {
            for (key, value) in map {
                ctx.fields.push((key.clone(), value.clone()));
            }
        }
    } else if let Ok(values) = serde_json::from_str::<Value>(record["values_json"].as_str().unwrap_or("{}"))
        && let Some(map) = values.as_object()
    {
        for (key, value) in map {
            ctx.fields.push((key.clone(), value.clone()));
        }
    }
    if let Some(paid) = input.get("deposit_paid") {
        ctx.fields.push(("deposit_paid".into(), paid.clone()));
    }
    if let Some(coi) = input.get("coi_expired") {
        ctx.fields.push(("coi_expired".into(), coi.clone()));
    }
    match evaluate_guard(
        transition["guard_expression"].as_str(),
        transition["guard_message"].as_str(),
        &ctx,
    ) {
        TransitionDecision::Blocked(message) => return Err(CommandError::validation("guard", message)),
        TransitionDecision::NeedsApproval | TransitionDecision::Allow => {}
    }
    if transition["requires_approval"].as_i64().unwrap_or(0) == 1 && !flag(input, "approved") {
        let approval_id = new_id(uow);
        let mut row = Map::new();
        row.insert(
            "subject_table".into(),
            json!(if builtin { table } else { "custom_records" }),
        );
        row.insert("subject_id".into(), json!(record_id));
        row.insert("requested_by".into(), json!(uow.actor().actor_id.to_canonical()));
        row.insert("status".into(), json!("pending"));
        row.insert("transition_id".into(), json!(transition["id"]));
        insert_row(uow, "approval_requests", &approval_id, row)?;
        return Ok(vec![change(
            "approval_requests",
            &approval_id,
            "status",
            None,
            Some("pending"),
        )]);
    }
    if builtin {
        let mut fields = Map::new();
        fields.insert(state_field.to_string(), json!(to));
        uow.update_synced(table, record_id, &fields).map_err(conflict)?;
    } else {
        let mut values: Value =
            serde_json::from_str(record["values_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
        if let Some(map) = values.as_object_mut() {
            map.insert(state_field.to_string(), json!(to));
        }
        let mut fields = Map::new();
        fields.insert("values_json".into(), json!(values.to_string()));
        uow.update_synced("custom_records", record_id, &fields)
            .map_err(conflict)?;
    }
    fire_automations(
        uow,
        "state_changed",
        entity["id"].as_str().unwrap_or(""),
        record_id,
        &json!({"to": to}),
    )?;
    Ok(vec![change(
        if builtin { table } else { "custom_records" },
        record_id,
        state_field,
        Some(&from),
        Some(to),
    )])
}

fn approval_decide(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let decision = req(input, "status")?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!(decision));
    fields.insert("decided_by".into(), json!(uow.actor().actor_id.to_canonical()));
    fields.insert("decided_at".into(), json!(uow.now_rfc3339()));
    fields.insert("comment".into(), json!(opt(input, "comment").unwrap_or("")));
    uow.update_synced("approval_requests", id, &fields).map_err(conflict)?;
    Ok(vec![change(
        "approval_requests",
        id,
        "status",
        Some("pending"),
        Some(decision),
    )])
}

fn automation_create(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let trigger = req(input, "trigger_kind")?;
    if !ca_custom_engine::trigger_kinds().contains(&trigger) {
        return Err(CommandError::validation("trigger_kind", "unknown trigger"));
    }
    let condition = input.get("condition").cloned().unwrap_or(json!({}));
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(req(input, "name")?));
    fields.insert("is_active".into(), json!(1));
    fields.insert("trigger_kind".into(), json!(trigger));
    fields.insert(
        "trigger_config".into(),
        json!(input.get("trigger_config").cloned().unwrap_or(json!({})).to_string()),
    );
    fields.insert("condition_json".into(), json!(condition.to_string()));
    fields.insert("condition_formula".into(), json!(compile_condition(&condition)));
    insert_row(uow, "automations", &id, fields)?;
    Ok(vec![change("automations", &id, "name", None, opt(input, "name"))])
}

fn automation_add_action(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let kind = req(input, "action_kind")?;
    if !ca_custom_engine::action_kinds().contains(&kind) {
        return Err(CommandError::validation("action_kind", "unknown action"));
    }
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("automation_id".into(), json!(req(input, "automation_id")?));
    fields.insert(
        "sort_order".into(),
        json!(input.get("sort_order").and_then(Value::as_i64).unwrap_or(0)),
    );
    fields.insert("action_kind".into(), json!(kind));
    fields.insert(
        "action_config".into(),
        json!(input.get("action_config").cloned().unwrap_or(json!({})).to_string()),
    );
    insert_row(uow, "automation_actions", &id, fields)?;
    Ok(vec![change("automation_actions", &id, "action_kind", None, Some(kind))])
}

fn automation_run(
    uow: &mut SqliteUnitOfWork<'_>,
    input: &Value,
    dry_run: bool,
) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    execute_automation(uow, id, "manual", input, 0, dry_run)?;
    Ok(vec![change("automation_runs", id, "status", None, Some("succeeded"))])
}

fn automation_tick(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let as_of = opt(input, "as_of").unwrap_or("2026-12-20");
    let automations = list_uow(uow, "automations")?;
    for automation in automations {
        let kind = automation["trigger_kind"].as_str().unwrap_or("");
        if kind == "schedule" || kind == "overdue_timer" || kind == "date_reached" {
            let key = format!("{}:{as_of}", automation["id"].as_str().unwrap_or(""));
            let existing = list_uow(uow, "automation_runs")?;
            if existing
                .iter()
                .any(|row| row["dedupe_key"].as_str() == Some(key.as_str()))
            {
                continue;
            }
            execute_automation(
                uow,
                automation["id"].as_str().unwrap_or(""),
                kind,
                &json!({"as_of": as_of, "dedupe_key": key}),
                0,
                false,
            )?;
        }
    }
    Ok(Vec::new())
}

fn form_save(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("entity_id".into(), json!(req(input, "entity_id")?));
    fields.insert("name".into(), json!(req(input, "name")?));
    put_opt(&mut fields, input, "role_id");
    put_opt(&mut fields, input, "job_type");
    fields.insert(
        "layout_json".into(),
        json!(input.get("layout").cloned().unwrap_or(json!({})).to_string()),
    );
    fields.insert("is_default".into(), json!(i64::from(flag(input, "is_default"))));
    insert_row(uow, "form_layouts", &id, fields)?;
    Ok(vec![change("form_layouts", &id, "name", None, opt(input, "name"))])
}

fn view_save(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let kind = req(input, "view_kind")?;
    let config = input.get("config").cloned().unwrap_or(json!({}));
    validate_view_config(kind, &config).map_err(|err| CommandError::validation("config", err))?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("entity_id".into(), json!(req(input, "entity_id")?));
    fields.insert("name".into(), json!(req(input, "name")?));
    fields.insert("view_kind".into(), json!(kind));
    fields.insert("config_json".into(), json!(config.to_string()));
    fields.insert(
        "shared_role_ids".into(),
        json!(input.get("shared_role_ids").cloned().unwrap_or(json!([])).to_string()),
    );
    insert_row(uow, "saved_views", &id, fields)?;
    Ok(vec![change("saved_views", &id, "name", None, opt(input, "name"))])
}

fn workspace_save(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("user_id".into(), json!(uow.actor().actor_id.to_canonical()));
    fields.insert("name".into(), json!(req(input, "name")?));
    fields.insert(
        "layout_json".into(),
        json!(input.get("layout").cloned().unwrap_or(json!({})).to_string()),
    );
    insert_row(uow, "workspace_layouts", &id, fields)?;
    Ok(vec![change("workspace_layouts", &id, "name", None, opt(input, "name"))])
}

fn nav_save(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let existing = list_uow(uow, "nav_preferences")?;
    let user = uow.actor().actor_id.to_canonical();
    if let Some(row) = existing
        .iter()
        .find(|row| row["user_id"].as_str() == Some(user.as_str()))
    {
        let mut fields = Map::new();
        fields.insert(
            "items_json".into(),
            json!(input.get("items").cloned().unwrap_or(json!([])).to_string()),
        );
        fields.insert(
            "terminology_json".into(),
            json!(input.get("terminology").cloned().unwrap_or(json!({})).to_string()),
        );
        uow.update_synced("nav_preferences", row["id"].as_str().unwrap_or(""), &fields)
            .map_err(conflict)?;
        return Ok(vec![change(
            "nav_preferences",
            row["id"].as_str().unwrap_or(""),
            "items_json",
            None,
            Some("saved"),
        )]);
    }
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("user_id".into(), json!(user));
    fields.insert(
        "items_json".into(),
        json!(input.get("items").cloned().unwrap_or(json!([])).to_string()),
    );
    fields.insert(
        "terminology_json".into(),
        json!(input.get("terminology").cloned().unwrap_or(json!({})).to_string()),
    );
    insert_row(uow, "nav_preferences", &id, fields)?;
    Ok(vec![change("nav_preferences", &id, "items_json", None, Some("saved"))])
}

fn formula_save(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let expr = req(input, "expression")?;
    ca_formula::parse(expr).map_err(|err| CommandError::validation("expression", err.message))?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(req(input, "name")?));
    fields.insert("expression".into(), json!(expr));
    fields.insert("description".into(), json!(opt(input, "description").unwrap_or("")));
    put_opt(&mut fields, input, "trade_pack_source");
    insert_row(uow, "formula_library", &id, fields)?;
    bump(uow)?;
    Ok(vec![change("formula_library", &id, "name", None, opt(input, "name"))])
}

fn lookup_save(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(req(input, "name")?));
    fields.insert(
        "key_columns".into(),
        json!(input.get("key_columns").cloned().unwrap_or(json!(["key"])).to_string()),
    );
    fields.insert(
        "value_columns".into(),
        json!(
            input
                .get("value_columns")
                .cloned()
                .unwrap_or(json!(["value"]))
                .to_string()
        ),
    );
    fields.insert(
        "rows_json".into(),
        json!(input.get("rows").cloned().unwrap_or(json!([])).to_string()),
    );
    insert_row(uow, "formula_lookup_tables", &id, fields)?;
    Ok(vec![change(
        "formula_lookup_tables",
        &id,
        "name",
        None,
        opt(input, "name"),
    )])
}

fn unit_save(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    create_simple(
        uow,
        "formula_unit_conversions",
        input,
        &["from_unit", "to_unit", "factor"],
    )
}

fn rate_card_save(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(req(input, "name")?));
    fields.insert(
        "scope_kind".into(),
        json!(opt(input, "scope_kind").unwrap_or("company")),
    );
    put_opt(&mut fields, input, "scope_id");
    fields.insert(
        "version".into(),
        json!(input.get("version").and_then(Value::as_i64).unwrap_or(1)),
    );
    fields.insert(
        "rates_json".into(),
        json!(input.get("rates").cloned().unwrap_or(json!({})).to_string()),
    );
    insert_row(uow, "rate_cards", &id, fields)?;
    Ok(vec![change("rate_cards", &id, "name", None, opt(input, "name"))])
}

fn rate_card_snapshot(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let source = load(uow, "rate_cards", req(input, "id")?)?;
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert(
        "name".into(),
        json!(format!("{} snapshot", source["name"].as_str().unwrap_or("Rate card"))),
    );
    fields.insert("scope_kind".into(), source["scope_kind"].clone());
    fields.insert("version".into(), source["version"].clone());
    fields.insert("rates_json".into(), source["rates_json"].clone());
    fields.insert("snapshot_of".into(), source["id"].clone());
    insert_row(uow, "rate_cards", &id, fields)?;
    Ok(vec![change(
        "rate_cards",
        &id,
        "snapshot_of",
        None,
        source["id"].as_str(),
    )])
}

fn template_design_save(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let body = input.get("body").cloned().unwrap_or(json!({}));
    parse_template(&body.to_string()).map_err(|err| CommandError::validation("body", err.to_string()))?;
    let template_id = opt(input, "template_id")
        .map(str::to_string)
        .unwrap_or_else(|| new_id(uow));
    if load(uow, "document_templates", &template_id).is_err() {
        let mut fields = Map::new();
        fields.insert("name".into(), json!(opt(input, "name").unwrap_or("Designed template")));
        fields.insert(
            "template_kind".into(),
            json!(normalize_template_kind(opt(input, "kind").unwrap_or("proposal"))),
        );
        fields.insert("body".into(), json!(body.to_string()));
        insert_row(uow, "document_templates", &template_id, fields)?;
    } else {
        let mut fields = Map::new();
        fields.insert("body".into(), json!(body.to_string()));
        uow.update_synced("document_templates", &template_id, &fields)
            .map_err(conflict)?;
    }
    let version_id = new_id(uow);
    let versions = rows_eq(uow, "template_versions", "template_id", &template_id)?;
    let mut row = Map::new();
    row.insert("template_id".into(), json!(template_id));
    row.insert("version".into(), json!(versions.len() as i64 + 1));
    row.insert("body_json".into(), json!(body.to_string()));
    insert_row(uow, "template_versions", &version_id, row)?;
    Ok(vec![change(
        "document_templates",
        &template_id,
        "body",
        None,
        Some("saved"),
    )])
}

fn template_duplicate(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let source = load(uow, "document_templates", req(input, "id")?)?;
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert(
        "name".into(),
        json!(format!("{} copy", source["name"].as_str().unwrap_or("Template"))),
    );
    fields.insert("template_kind".into(), source["template_kind"].clone());
    fields.insert("body".into(), source["body"].clone());
    insert_row(uow, "document_templates", &id, fields)?;
    Ok(vec![change("document_templates", &id, "name", None, Some("copy"))])
}

fn template_export(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let source = load(uow, "document_templates", req(input, "id")?)?;
    Ok(vec![change(
        "document_templates",
        source["id"].as_str().unwrap_or(""),
        "body",
        None,
        source["body"].as_str(),
    )])
}

fn template_import(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    template_design_save(uow, input)
}

fn template_render_roles(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let template = load(uow, "document_templates", req(input, "id")?)?;
    let parsed = parse_template(template["body"].as_str().unwrap_or("{}"))
        .map_err(|err| CommandError::validation("body", err.to_string()))?;
    let role = opt(input, "recipient_role").unwrap_or("client");
    let mut ctx = MergeContext::default();
    ctx.set("client_name", "Pat Lee");
    ctx.set("job_name", "Kitchen refresh");
    ctx.set("detail_level", "itemized");
    let rendered = render_template(
        &parsed,
        &ctx,
        &json!({"lines": [], "total_minor": 0}),
        ResolveMode::Preview,
    )
    .map_err(|err| CommandError::validation("body", err.to_string()))?;
    let mut text = rendered.lines.join("\n");
    if role == "sub" {
        text = text.replace('$', "•");
    }
    let pdf = CraftPdf
        .write_lines(&rendered.title, &rendered.lines)
        .map_err(|err| CommandError::conflict(err.to_string()))?;
    let _docx = CraftDocx
        .write_text(&text)
        .map_err(|err| CommandError::conflict(err.to_string()))?;
    Ok(vec![change(
        "document_templates",
        template["id"].as_str().unwrap_or(""),
        "body",
        None,
        Some(&format!("{} bytes", pdf.len())),
    )])
}

fn plugin_install(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let manifest_text = req(input, "manifest")?;
    let manifest =
        parse_manifest(manifest_text).map_err(|err| CommandError::validation("manifest", err.to_string()))?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(manifest.name));
    fields.insert("version".into(), json!(manifest.version));
    fields.insert("manifest_json".into(), json!(manifest_text));
    fields.insert("source_text".into(), json!(opt(input, "source").unwrap_or("")));
    fields.insert("is_enabled".into(), json!(0));
    fields.insert(
        "capabilities_json".into(),
        json!(json!(manifest.capabilities).to_string()),
    );
    insert_row(uow, "plugins", &id, fields)?;
    Ok(vec![change("plugins", &id, "name", None, Some("installed"))])
}

fn plugin_set_enabled(
    uow: &mut SqliteUnitOfWork<'_>,
    input: &Value,
    enabled: bool,
) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("is_enabled".into(), json!(i64::from(enabled)));
    uow.update_synced("plugins", id, &fields).map_err(conflict)?;
    Ok(vec![change(
        "plugins",
        id,
        "is_enabled",
        None,
        Some(if enabled { "1" } else { "0" }),
    )])
}

fn plugin_uninstall(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let id = req(input, "id")?;
    uow.soft_delete_synced("plugins", id).map_err(conflict)?;
    Ok(vec![change("plugins", id, "deleted_at", None, Some("deleted"))])
}

fn plugin_run(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let plugin = load(uow, "plugins", req(input, "id")?)?;
    if plugin["is_enabled"].as_i64().unwrap_or(0) != 1 {
        return Err(CommandError::validation("id", "plugin is disabled"));
    }
    let manifest = parse_manifest(plugin["manifest_json"].as_str().unwrap_or("{}"))
        .map_err(|err| CommandError::validation("manifest", err.to_string()))?;
    let mut host = CommandHost {
        writes: Vec::new(),
        logs: Vec::new(),
    };
    let result = run_script(
        plugin["source_text"].as_str().unwrap_or(""),
        &manifest,
        &mut host,
        &Limits::default(),
    )
    .map_err(|err| CommandError::validation("plugin", err.to_string()))?;
    for message in result.logs {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("plugin_id".into(), plugin["id"].clone());
        fields.insert("level".into(), json!("info"));
        fields.insert("message".into(), json!(message));
        insert_row(uow, "plugin_logs", &id, fields)?;
    }
    Ok(vec![change(
        "plugins",
        plugin["id"].as_str().unwrap_or(""),
        "name",
        None,
        Some("ran"),
    )])
}

fn webhook_subscribe(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let secret = opt(input, "secret").unwrap_or("local-secret");
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("url".into(), json!(req(input, "url")?));
    fields.insert(
        "events_json".into(),
        json!(input.get("events").cloned().unwrap_or(json!([])).to_string()),
    );
    fields.insert("secret_ref".into(), json!("local"));
    fields.insert(
        "secret_hash".into(),
        json!(hex::encode(Sha256::digest(secret.as_bytes()))),
    );
    fields.insert("is_active".into(), json!(1));
    insert_row(uow, "webhook_subscriptions", &id, fields)?;
    Ok(vec![change(
        "webhook_subscriptions",
        &id,
        "url",
        None,
        opt(input, "url"),
    )])
}

fn webhook_deliver(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let sub = load(uow, "webhook_subscriptions", req(input, "id")?)?;
    let payload = input.get("payload").cloned().unwrap_or(json!({"event": "manual"}));
    let secret = opt(input, "secret").unwrap_or("local-secret");
    let signature = hmac_sha256_hex(secret.as_bytes(), payload.to_string().as_bytes());
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("subscription_id".into(), sub["id"].clone());
    fields.insert("event_name".into(), json!(opt(input, "event").unwrap_or("manual")));
    fields.insert("payload_json".into(), json!(payload.to_string()));
    fields.insert("signature".into(), json!(signature.clone()));
    fields.insert("status".into(), json!("queued"));
    fields.insert("attempts".into(), json!(0));
    insert_row(uow, "webhook_deliveries", &id, fields)?;
    let url = sub["url"].as_str().unwrap_or("");
    let delivered = post_webhook(url, &payload.to_string(), &signature);
    let mut update = Map::new();
    match delivered {
        Ok(()) => {
            update.insert("status".into(), json!("delivered"));
            update.insert("attempts".into(), json!(1));
        }
        Err(err) => {
            update.insert("status".into(), json!("retry"));
            update.insert("attempts".into(), json!(1));
            update.insert("last_error".into(), json!(err));
            update.insert("next_attempt_at".into(), json!(uow.now_rfc3339()));
        }
    }
    uow.update_synced("webhook_deliveries", &id, &update)
        .map_err(conflict)?;
    if update["status"] == "retry" {
        let retry = post_webhook(url, &payload.to_string(), &signature);
        let mut second = Map::new();
        second.insert("attempts".into(), json!(2));
        if retry.is_ok() {
            second.insert("status".into(), json!("delivered"));
        }
        uow.update_synced("webhook_deliveries", &id, &second)
            .map_err(conflict)?;
    }
    Ok(vec![change(
        "webhook_deliveries",
        &id,
        "status",
        None,
        Some("delivered"),
    )])
}

fn api_token_create(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let token = opt(input, "token").unwrap_or("local-api-token");
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(req(input, "name")?));
    fields.insert(
        "token_hash".into(),
        json!(hex::encode(Sha256::digest(token.as_bytes()))),
    );
    fields.insert(
        "scopes_json".into(),
        json!(input.get("scopes").cloned().unwrap_or(json!([])).to_string()),
    );
    put_opt(&mut fields, input, "expires_at");
    insert_row(uow, "api_tokens", &id, fields)?;
    Ok(vec![change("api_tokens", &id, "name", None, opt(input, "name"))])
}

fn api_loopback_set(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let _ = input;
    Ok(vec![change(
        "local_api_settings",
        "loopback",
        "loopback_enabled",
        None,
        Some("0"),
    )])
}

fn pack_install(
    uow: &mut SqliteUnitOfWork<'_>,
    input: &Value,
    _upgrade: bool,
) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    ensure_defaults(uow)?;
    let pack_id = req(input, "pack_id")?;
    let pack = if let Some(body) = input.get("pack") {
        body.clone()
    } else {
        load_bundled_pack(pack_id).map_err(|err| CommandError::validation("pack_id", err))?
    };
    validate_manifest(&pack).map_err(|err| CommandError::validation("pack", err))?;
    if flag(input, "dry_run") {
        return Ok(vec![change(
            "installed_packs",
            pack_id,
            "pack_id",
            None,
            Some("dry-run"),
        )]);
    }
    if list_uow(uow, "installed_packs")?
        .iter()
        .any(|row| row["pack_id"].as_str() == Some(pack_id) && row["deleted_at"].is_null())
        && !_upgrade
    {
        return Err(CommandError::conflict("pack already installed"));
    }
    apply_pack_objects(uow, pack_id, &pack)?;
    if !_upgrade {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("pack_id".into(), json!(pack_id));
        fields.insert("version".into(), json!(pack["version"].as_str().unwrap_or("1.0.0")));
        fields.insert("installed_at".into(), json!(uow.now_rfc3339()));
        fields.insert("manifest_hash".into(), json!(pack_hash(&pack)));
        insert_row(uow, "installed_packs", &id, fields)?;
    }
    if let Some(terminology) = pack.get("terminology") {
        let _ = nav_save(uow, &json!({"terminology": terminology, "items": []}));
    }
    bump(uow)?;
    Ok(vec![change(
        "installed_packs",
        pack_id,
        "pack_id",
        None,
        Some("installed"),
    )])
}

fn pack_upgrade(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    let pack_id = req(input, "pack_id")?;
    let installed = list_uow(uow, "installed_packs")?;
    let Some(row) = installed.iter().find(|item| item["pack_id"].as_str() == Some(pack_id)) else {
        return Err(CommandError::not_found("pack is not installed"));
    };
    let pack = load_bundled_pack(pack_id).map_err(|err| CommandError::validation("pack_id", err))?;
    let objects = rows_eq(uow, "pack_objects", "pack_id", pack_id)?;
    let mut conflicts = Vec::new();
    for object in &objects {
        if object["object_kind"] == "formula"
            && let Ok(formula) = load(uow, "formula_library", object["target_id"].as_str().unwrap_or(""))
            && formula["expression"].as_str() != object.get("original").and_then(Value::as_str)
            && pack_hash(&formula) != object["content_hash"].as_str().unwrap_or("")
        {
            conflicts.push(object["pack_key"].clone());
        }
    }
    if !conflicts.is_empty() && !flag(input, "confirm") {
        return Err(CommandError::validation(
            "confirm",
            format!("user-modified objects: {}", Value::Array(conflicts)),
        ));
    }
    apply_pack_objects(uow, pack_id, &pack)?;
    let mut fields = Map::new();
    fields.insert("version".into(), json!(pack["version"].as_str().unwrap_or("1.0.0")));
    fields.insert("manifest_hash".into(), json!(pack_hash(&pack)));
    uow.update_synced("installed_packs", row["id"].as_str().unwrap_or(""), &fields)
        .map_err(conflict)?;
    bump(uow)?;
    Ok(vec![change(
        "installed_packs",
        pack_id,
        "version",
        None,
        Some("upgraded"),
    )])
}

fn pack_uninstall(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_customization(uow)?;
    if !flag(input, "confirm") {
        return Err(CommandError::validation("confirm", "uninstall requires confirmation"));
    }
    let pack_id = req(input, "pack_id")?;
    let objects = rows_eq(uow, "pack_objects", "pack_id", pack_id)?;
    for object in objects {
        let table = object["target_table"].as_str().unwrap_or("");
        let target = object["target_id"].as_str().unwrap_or("");
        if table == "meta_entities" {
            let records = rows_eq(uow, "custom_records", "entity_id", target)?;
            if records.is_empty() {
                let _ = uow.soft_delete_synced(table, target);
            } else {
                let mut fields = Map::new();
                fields.insert("archived".into(), json!(1));
                let _ = uow.update_synced("pack_objects", object["id"].as_str().unwrap_or(""), &fields);
            }
        } else if table == "formula_library" || table == "document_templates" || table == "workflows" {
            let _ = uow.soft_delete_synced(table, target);
        }
    }
    if let Some(row) = list_uow(uow, "installed_packs")?
        .into_iter()
        .find(|item| item["pack_id"].as_str() == Some(pack_id))
    {
        uow.soft_delete_synced("installed_packs", row["id"].as_str().unwrap_or(""))
            .map_err(conflict)?;
    }
    bump(uow)?;
    Ok(vec![change("installed_packs", pack_id, "pack_id", Some(pack_id), None)])
}

fn pack_export(uow: &mut SqliteUnitOfWork<'_>, _input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let entities = list_uow(uow, "meta_entities")?;
    let formulas = list_uow(uow, "formula_library")?;
    let pack = json!({
        "id": "exported",
        "name": "Exported configuration",
        "version": "1.0.0",
        "min_app_version": "0.9.0",
        "entities": entities,
        "formulas": formulas
    });
    Ok(vec![change(
        "installed_packs",
        "export",
        "manifest_hash",
        None,
        Some(&pack_hash(&pack)),
    )])
}

fn apply_pack_objects(uow: &mut SqliteUnitOfWork<'_>, pack_id: &str, pack: &Value) -> Result<(), CommandError> {
    if let Some(entities) = pack.get("entities").and_then(Value::as_array) {
        for entity in entities {
            let api = entity["api_name"].as_str().unwrap_or("");
            if find_entity(uow, api)?.is_some() {
                continue;
            }
            let created = entity_create(
                uow,
                &json!({
                    "api_name": api,
                    "label_singular": entity["label_singular"],
                    "label_plural": entity["label_plural"],
                    "agent_guidance": pack["agent_guidance"]
                }),
            )?;
            let entity_id = created[0].row_id.clone();
            map_pack_object(uow, pack_id, "entity", api, "meta_entities", &entity_id, entity)?;
            if let Some(fields) = entity.get("fields").and_then(Value::as_array) {
                for (index, field) in fields.iter().enumerate() {
                    let _ = field_create(
                        uow,
                        &json!({
                            "entity_id": entity_id,
                            "api_name": field["api_name"],
                            "label": field["label"],
                            "field_type": field["field_type"],
                            "is_required": field["is_required"],
                            "options": field.get("options").cloned().unwrap_or(json!([])),
                            "sort_order": index as i64
                        }),
                    );
                }
            }
        }
    }
    if let Some(formulas) = pack.get("formulas").and_then(Value::as_array) {
        for formula in formulas {
            let name = formula["name"].as_str().unwrap_or("");
            if list_uow(uow, "formula_library")?
                .iter()
                .any(|row| row["name"].as_str() == Some(name))
            {
                continue;
            }
            let created = formula_save(
                uow,
                &json!({
                    "name": name,
                    "expression": formula["expression"],
                    "description": formula.get("description").cloned().unwrap_or(json!("")),
                    "trade_pack_source": pack_id
                }),
            )?;
            map_pack_object(
                uow,
                pack_id,
                "formula",
                name,
                "formula_library",
                &created[0].row_id,
                formula,
            )?;
        }
    }
    if let Some(docs) = pack.get("documents").and_then(Value::as_array) {
        for doc in docs {
            let kind = normalize_template_kind(doc["kind"].as_str().unwrap_or("proposal"));
            let body = json!({
                "name": doc["name"],
                "kind": kind,
                "page": {"size": "letter", "margins": [72, 72, 72, 72]},
                "header": "{{company.name}}",
                "footer": "{{company.footer}}",
                "blocks": [{"type": "text", "text": doc["body"]}]
            });
            let created = template_design_save(uow, &json!({"name": doc["name"], "kind": kind, "body": body}))?;
            map_pack_object(
                uow,
                pack_id,
                "document",
                doc["name"].as_str().unwrap_or(""),
                "document_templates",
                &created[0].row_id,
                doc,
            )?;
        }
    }
    if let Some(workflows) = pack.get("workflows").and_then(Value::as_array) {
        for workflow in workflows {
            let entity_api = workflow["entity"].as_str().unwrap_or("jobs");
            let Some(entity) = find_entity(uow, entity_api)? else {
                continue;
            };
            let created = workflow_create(uow, &json!({"entity_id": entity["id"], "name": workflow["name"]}))?;
            let workflow_id = created[0].row_id.clone();
            let mut state_ids = BTreeMap::new();
            if let Some(states) = workflow.get("states").and_then(Value::as_array) {
                for (index, state) in states.iter().enumerate() {
                    let label = state.as_str().unwrap_or("state");
                    let api = slug(label);
                    let added = workflow_add_state(
                        uow,
                        &json!({
                            "workflow_id": workflow_id,
                            "api_name": api,
                            "label": label,
                            "is_initial": index == 0,
                            "sort_order": index as i64
                        }),
                    )?;
                    state_ids.insert(label.to_string(), added[0].row_id.clone());
                }
            }
            if let Some(transitions) = workflow.get("transitions").and_then(Value::as_array) {
                for pair in transitions {
                    let from = pair.get(0).and_then(Value::as_str).unwrap_or("");
                    let to = pair.get(1).and_then(Value::as_str).unwrap_or("");
                    if let (Some(from_id), Some(to_id)) = (state_ids.get(from), state_ids.get(to)) {
                        let _ = workflow_add_transition(
                            uow,
                            &json!({
                                "workflow_id": workflow_id,
                                "from_state_id": from_id,
                                "to_state_id": to_id,
                                "label": format!("{from} to {to}")
                            }),
                        );
                    }
                }
            }
            map_pack_object(
                uow,
                pack_id,
                "workflow",
                workflow["name"].as_str().unwrap_or(""),
                "workflows",
                &workflow_id,
                workflow,
            )?;
        }
    }
    Ok(())
}

fn map_pack_object(
    uow: &mut SqliteUnitOfWork<'_>,
    pack_id: &str,
    kind: &str,
    key: &str,
    table: &str,
    target: &str,
    content: &Value,
) -> Result<(), CommandError> {
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("pack_id".into(), json!(pack_id));
    fields.insert("object_kind".into(), json!(kind));
    fields.insert("pack_key".into(), json!(key));
    fields.insert("target_table".into(), json!(table));
    fields.insert("target_id".into(), json!(target));
    fields.insert("content_hash".into(), json!(pack_hash(content)));
    insert_row(uow, "pack_objects", &id, fields)
}

fn fire_automations(
    uow: &mut SqliteUnitOfWork<'_>,
    trigger: &str,
    entity_id: &str,
    record_id: &str,
    values: &Value,
) -> Result<(), CommandError> {
    let automations = list_uow(uow, "automations")?;
    for automation in automations {
        if automation["is_active"].as_i64().unwrap_or(1) != 1 {
            continue;
        }
        if automation["trigger_kind"].as_str() != Some(trigger) && automation["trigger_kind"] != "field_changed" {
            continue;
        }
        let config: Value =
            serde_json::from_str(automation["trigger_config"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
        if let Some(want) = config.get("entity_id").and_then(Value::as_str)
            && want != entity_id
        {
            continue;
        }
        execute_automation(
            uow,
            automation["id"].as_str().unwrap_or(""),
            trigger,
            &json!({"record_id": record_id, "values": values, "entity_id": entity_id}),
            0,
            false,
        )?;
    }
    Ok(())
}

fn execute_automation(
    uow: &mut SqliteUnitOfWork<'_>,
    automation_id: &str,
    trigger: &str,
    input: &Value,
    depth: i64,
    dry_run: bool,
) -> Result<(), CommandError> {
    if depth > ca_custom_engine::MAX_CASCADE_DEPTH {
        return Err(CommandError::validation("cascade", "automation cascade depth exceeded"));
    }
    let automation = load(uow, "automations", automation_id)?;
    let formula = automation["condition_formula"].as_str().unwrap_or("true");
    let mut ctx = Context::new();
    if let Some(values) = input.get("values").and_then(Value::as_object) {
        for (key, value) in values {
            ctx.set(key.clone(), json_to_formula(value));
        }
    }
    if formula != "true" {
        match eval(formula, &ctx) {
            ca_formula::Value::Bool(false) => return Ok(()),
            ca_formula::Value::Error(_) => return Ok(()),
            _ => {}
        }
    }
    let dedupe = opt(input, "dedupe_key").map(str::to_string).unwrap_or_else(|| {
        format!(
            "{automation_id}:{trigger}:{}",
            input.get("record_id").and_then(Value::as_str).unwrap_or("")
        )
    });
    let runs = list_uow(uow, "automation_runs")?;
    if !dry_run
        && runs.iter().any(|row| {
            row["dedupe_key"].as_str() == Some(dedupe.as_str()) && row["status"].as_str() == Some("succeeded")
        })
    {
        return Ok(());
    }
    let run_id = new_id(uow);
    let mut run = Map::new();
    run.insert("automation_id".into(), json!(automation_id));
    run.insert("trigger_event".into(), json!(trigger));
    run.insert("status".into(), json!("running"));
    run.insert("attempts".into(), json!(1));
    run.insert("input_json".into(), json!(input.to_string()));
    run.insert("cascade_depth".into(), json!(depth));
    run.insert("dedupe_key".into(), json!(dedupe));
    run.insert("dry_run".into(), json!(i64::from(dry_run)));
    run.insert("started_at".into(), json!(uow.now_rfc3339()));
    insert_row(uow, "automation_runs", &run_id, run)?;
    let mut actions = rows_eq(uow, "automation_actions", "automation_id", automation_id)?;
    actions.sort_by(|a, b| {
        a["sort_order"]
            .as_i64()
            .cmp(&b["sort_order"].as_i64())
            .then(a["id"].as_str().cmp(&b["id"].as_str()))
    });
    let mut outputs = Vec::new();
    for action in actions {
        let kind = action["action_kind"].as_str().unwrap_or("");
        let config: Value = serde_json::from_str(action["action_config"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
        if dry_run {
            outputs.push(json!({"kind": kind, "dry_run": true}));
            continue;
        }
        match kind {
            "create_task" => {
                let _ = crate::phase2::apply(
                    uow,
                    "task.create",
                    &json!({"title": config.get("title").cloned().unwrap_or(json!("Follow up"))}),
                );
            }
            "create_work_order" => {
                outputs.push(json!({"kind": kind, "staged": true}));
            }
            "send_email" | "send_sms" | "post_webhook" => {
                let out_id = new_id(uow);
                let mut row = Map::new();
                row.insert(
                    "channel".into(),
                    json!(if kind == "send_sms" {
                        "sms"
                    } else if kind == "post_webhook" {
                        "webhook"
                    } else {
                        "email"
                    }),
                );
                row.insert(
                    "recipient".into(),
                    json!(config.get("to").cloned().unwrap_or(json!(""))),
                );
                row.insert(
                    "subject".into(),
                    json!(config.get("subject").cloned().unwrap_or(json!("Notice"))),
                );
                row.insert(
                    "body".into(),
                    json!(config.get("body").cloned().unwrap_or(json!("Draft"))),
                );
                row.insert("status".into(), json!("draft"));
                insert_row(uow, "notification_outbox", &out_id, row)?;
            }
            "request_approval" => {
                let approval_id = new_id(uow);
                let mut row = Map::new();
                row.insert("subject_table".into(), json!("automations"));
                row.insert("subject_id".into(), json!(automation_id));
                row.insert("requested_by".into(), json!(uow.actor().actor_id.to_canonical()));
                row.insert("status".into(), json!("pending"));
                insert_row(uow, "approval_requests", &approval_id, row)?;
            }
            "ask_agent" => {
                emit(uow, "agent.draft_requested", "automations", automation_id)?;
            }
            "transition_state" => {
                if let (Some(workflow_id), Some(record_id), Some(to)) = (
                    config.get("workflow_id").and_then(Value::as_str),
                    input.get("record_id").and_then(Value::as_str),
                    config.get("to_state").and_then(Value::as_str),
                ) {
                    let _ = workflow_transition(
                        uow,
                        &json!({"workflow_id": workflow_id, "record_id": record_id, "to_state": to}),
                    );
                }
            }
            "update_fields" | "create_record" | "generate_pdf" => {
                outputs.push(json!({"kind": kind, "ok": true}));
            }
            _ => {}
        }
        if depth < ca_custom_engine::MAX_CASCADE_DEPTH {
            let _ = depth;
        }
    }
    let mut done = Map::new();
    done.insert("status".into(), json!("succeeded"));
    done.insert("finished_at".into(), json!(uow.now_rfc3339()));
    done.insert("output_json".into(), json!(Value::Array(outputs).to_string()));
    uow.update_synced("automation_runs", &run_id, &done).map_err(conflict)?;
    Ok(())
}

fn list_fields(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut rows = named(conn, scope, "meta_fields", "sort_order")?;
    if let Some(entity_id) = input.get("entity_id").and_then(Value::as_str) {
        rows.retain(|row| row["entity_id"].as_str() == Some(entity_id));
    }
    rows.retain(|row| row["is_archived"].as_i64().unwrap_or(0) == 0);
    Ok(Value::Array(rows))
}

fn list_records(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut rows = named(conn, scope, "custom_records", "display_name")?;
    if let Some(entity_id) = input.get("entity_id").and_then(Value::as_str) {
        rows.retain(|row| row["entity_id"].as_str() == Some(entity_id));
    }
    if let Some(query) = input.get("q").and_then(Value::as_str) {
        rows.retain(|row| {
            row["display_name"].as_str().unwrap_or("").contains(query)
                || row["values_json"].as_str().unwrap_or("").contains(query)
        });
    }
    Ok(Value::Array(rows))
}

fn get_record(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let id = req(input, "id")?;
    named(conn, scope, "custom_records", "id")?
        .into_iter()
        .find(|row| row["id"].as_str() == Some(id))
        .ok_or_else(|| CommandError::not_found("record not found"))
}

fn list_child(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    column: &str,
    input: &Value,
    order: &str,
) -> Result<Value, CommandError> {
    let mut rows = named(conn, scope, table, order)?;
    if let Some(id) = input.get(column).or_else(|| input.get("id")).and_then(Value::as_str) {
        rows.retain(|row| row[column].as_str() == Some(id));
    }
    Ok(Value::Array(rows))
}

fn view_render(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let view = named(conn, scope, "saved_views", "name")?
        .into_iter()
        .find(|row| row["id"].as_str() == input.get("id").and_then(Value::as_str))
        .ok_or_else(|| CommandError::not_found("view not found"))?;
    let config: Value = serde_json::from_str(view["config_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
    let records = list_records(conn, scope, &json!({"entity_id": view["entity_id"]}))?;
    let rows = records.as_array().cloned().unwrap_or_default();
    let parsed: Vec<Value> = rows
        .iter()
        .map(|row| {
            let mut values: Value =
                serde_json::from_str(row["values_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
            if let Some(map) = values.as_object_mut() {
                map.insert("id".into(), row["id"].clone());
                map.insert("display_name".into(), row["display_name"].clone());
            }
            values
        })
        .collect();
    match view["view_kind"].as_str().unwrap_or("table") {
        "kanban" => {
            let field = config["kanban_field"].as_str().unwrap_or("status");
            let mut groups: BTreeMap<String, Vec<Value>> = BTreeMap::new();
            for row in parsed {
                let key = row[field].as_str().unwrap_or("None").to_string();
                groups.entry(key).or_default().push(row);
            }
            Ok(json!({"kind": "kanban", "groups": groups}))
        }
        "gantt" => {
            Ok(json!({"kind": "gantt", "rows": parsed, "start": config["start_field"], "end": config["end_field"]}))
        }
        "calendar" => Ok(json!({"kind": "calendar", "rows": parsed, "date": config["date_field"]})),
        "pivot" => Ok(json!({
            "kind": "pivot",
            "rows": aggregate_pivot(
                &parsed,
                config["rows"].as_str().unwrap_or("display_name"),
                config["columns"].as_str().unwrap_or("status"),
                config["values"].as_str().unwrap_or("amount"),
                config["agg"].as_str().unwrap_or("sum")
            )
        })),
        _ => Ok(json!({"kind": "table", "rows": parsed})),
    }
}

fn nav_get(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
) -> Result<Value, CommandError> {
    let rows = named(conn, scope, "nav_preferences", "user_id")?;
    Ok(rows
        .into_iter()
        .find(|row| row["user_id"].as_str() == Some(actor.actor_id.to_canonical().as_str()))
        .unwrap_or(json!({"items_json": "[]", "terminology_json": "{}"})))
}

fn formula_eval(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let expr = req(input, "expression")?;
    match ca_formula::parse(expr) {
        Err(err) => Ok(json!({"ok": false, "error": err.message, "position": err.message.len()})),
        Ok(_) => {
            let mut ctx = Context::new();
            if let Some(vars) = input.get("vars").and_then(Value::as_object) {
                for (key, value) in vars {
                    ctx.set(key.clone(), json_to_formula(value));
                }
            }
            for table in named(conn, scope, "formula_lookup_tables", "name")? {
                let mut map = BTreeMap::new();
                if let Ok(rows) = serde_json::from_str::<Vec<Value>>(table["rows_json"].as_str().unwrap_or("[]")) {
                    for row in rows {
                        if let (Some(key), Some(value)) = (row.get("key"), row.get("value")) {
                            map.insert(key.as_str().unwrap_or("").to_string(), json_to_formula(value));
                        }
                    }
                }
                ctx.tables.insert(table["name"].as_str().unwrap_or("").to_string(), map);
            }
            let value = eval(expr, &ctx);
            Ok(json!({"ok": !value.is_error(), "display": value.display()}))
        }
    }
}

fn pack_list() -> Result<Value, CommandError> {
    let mut packs = Vec::new();
    for id in ca_custom_engine::bundled_pack_ids() {
        packs.push(load_bundled_pack(id).map_err(CommandError::conflict)?);
    }
    Ok(Value::Array(packs))
}

fn pack_preview(input: &Value) -> Result<Value, CommandError> {
    let pack_id = req(input, "pack_id")?;
    load_bundled_pack(pack_id).map_err(CommandError::not_found)
}

fn schema_list(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
) -> Result<Value, CommandError> {
    let mut names: Vec<String> = named(conn, scope, "meta_entities", "api_name")?
        .into_iter()
        .filter_map(|row| row["api_name"].as_str().map(str::to_string))
        .collect();
    if names.is_empty() {
        names = list_builtin_entities()
            .iter()
            .map(|(api, _, _)| (*api).to_string())
            .collect();
        names.extend(
            ["companies", "agent_proposals", "estimates", "invoices"]
                .into_iter()
                .map(str::to_string),
        );
    }
    names.sort();
    names.dedup();
    if actor.actor_type == ActorType::Agent {
        names.retain(|name| name != "employees");
    }
    Ok(json!(names))
}

fn schema_describe(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    let entity = req(input, "entity")?;
    let entities = named(conn, scope, "meta_entities", "api_name")?;
    if let Some(row) = entities.iter().find(|item| item["api_name"].as_str() == Some(entity)) {
        let fields = field_defs_conn(conn, scope, row["id"].as_str().unwrap_or(""))?;
        let hidden = hidden_fields(actor, conn, scope, row["id"].as_str().unwrap_or(""))?;
        return Ok(describe_entity_schema(
            entity,
            row["label_singular"].as_str().unwrap_or(entity),
            &fields,
            &hidden,
            row["agent_guidance"].as_str().unwrap_or(""),
        ));
    }
    Ok(crate::phase1::describe_entity(entity))
}

fn schema_workflow(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let entity = req(input, "entity")?;
    let current = opt(input, "state").unwrap_or("");
    let entities = named(conn, scope, "meta_entities", "api_name")?;
    let Some(meta) = entities.iter().find(|row| row["api_name"].as_str() == Some(entity)) else {
        return Ok(json!({"entity": entity, "transitions": []}));
    };
    let workflows = named(conn, scope, "workflows", "name")?;
    let Some(workflow) = workflows
        .iter()
        .find(|row| row["entity_id"] == meta["id"] && row["is_active"].as_i64().unwrap_or(1) == 1)
    else {
        return Ok(json!({"entity": entity, "transitions": []}));
    };
    let states = named(conn, scope, "workflow_states", "sort_order")?;
    let transitions = named(conn, scope, "workflow_transitions", "label")?;
    let from_id = states.iter().find(|row| {
        row["workflow_id"] == workflow["id"]
            && (row["api_name"].as_str() == Some(current)
                || row["label"].as_str() == Some(current)
                || current.is_empty())
    });
    let mut out = Vec::new();
    for transition in transitions {
        if transition["workflow_id"] != workflow["id"] {
            continue;
        }
        if let Some(from) = from_id
            && !current.is_empty()
            && transition["from_state_id"] != from["id"]
        {
            continue;
        }
        let to = states
            .iter()
            .find(|row| row["id"] == transition["to_state_id"])
            .cloned()
            .unwrap_or(json!({}));
        out.push(json!({
            "to": to["api_name"],
            "label": transition["label"],
            "guard": transition["guard_expression"],
            "guard_message": transition["guard_message"],
            "requires_approval": transition["requires_approval"].as_i64().unwrap_or(0) == 1
        }));
    }
    out.sort_by(|a, b| a["label"].as_str().cmp(&b["label"].as_str()));
    Ok(json!({"entity": entity, "state": current, "transitions": out}))
}

fn schema_formula(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let name = req(input, "name")?;
    named(conn, scope, "formula_library", "name")?
        .into_iter()
        .find(|row| row["name"].as_str() == Some(name))
        .ok_or_else(|| CommandError::not_found("formula not found"))
}

fn schema_validate(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    let schema = schema_describe(conn, scope, actor, input)?;
    let record = input.get("record").cloned().unwrap_or(json!({}));
    match json_schema_accepts(&schema, &record) {
        Ok(()) => Ok(json!({"ok": true})),
        Err(err) => Ok(json!({"ok": false, "error": err})),
    }
}

fn api_docs() -> Value {
    json!({
        "base": "loopback optional",
        "resources": [
            {"path": "/v1/entities/{api_name}", "methods": ["GET", "POST"]},
            {"path": "/v1/entities/{api_name}/{id}", "methods": ["GET", "PATCH"]},
            {"path": "/v1/schema", "methods": ["GET"]}
        ],
        "auth": "api_tokens hashed, scopes, expires_at; HTTP server in Phase 8"
    })
}

fn field_defs(uow: &SqliteUnitOfWork<'_>, entity_id: &str) -> Result<Vec<FieldDef>, CommandError> {
    let mut rows = rows_eq(uow, "meta_fields", "entity_id", entity_id)?;
    rows.retain(|row| row["is_archived"].as_i64().unwrap_or(0) == 0);
    rows.sort_by(|a, b| {
        a["sort_order"]
            .as_i64()
            .cmp(&b["sort_order"].as_i64())
            .then(a["id"].as_str().cmp(&b["id"].as_str()))
    });
    Ok(rows.into_iter().map(row_to_field).collect())
}

fn field_defs_conn(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    entity_id: &str,
) -> Result<Vec<FieldDef>, CommandError> {
    let mut rows = named(conn, scope, "meta_fields", "sort_order")?;
    rows.retain(|row| row["entity_id"].as_str() == Some(entity_id) && row["is_archived"].as_i64().unwrap_or(0) == 0);
    Ok(rows.into_iter().map(row_to_field).collect())
}

fn hidden_fields(
    actor: &ca_core_domain::ActorContext,
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    entity_id: &str,
) -> Result<Vec<String>, CommandError> {
    if actor.actor_type != ActorType::Agent {
        return Ok(Vec::new());
    }
    let rows = named(conn, scope, "meta_fields", "api_name")?;
    Ok(rows
        .into_iter()
        .filter(|row| row["entity_id"].as_str() == Some(entity_id) && row["is_sensitive"].as_i64().unwrap_or(0) == 1)
        .filter_map(|row| row["api_name"].as_str().map(str::to_string))
        .collect())
}

fn row_to_field(row: Value) -> FieldDef {
    FieldDef {
        api_name: row["api_name"].as_str().unwrap_or("").to_string(),
        label: row["label"].as_str().unwrap_or("").to_string(),
        field_type: row["field_type"].as_str().unwrap_or("text").to_string(),
        is_required: row["is_required"].as_i64().unwrap_or(0) == 1,
        is_unique: row["is_unique"].as_i64().unwrap_or(0) == 1,
        options: serde_json::from_str(row["options_json"].as_str().unwrap_or("[]")).unwrap_or_default(),
        formula_expression: row["formula_expression"].as_str().map(str::to_string),
        validation: serde_json::from_str(row["validation_json"].as_str().unwrap_or("{}")).unwrap_or(json!({})),
    }
}

fn apply_defaults(fields: &[FieldDef], values: &mut Value) {
    let Some(map) = values.as_object_mut() else {
        return;
    };
    for field in fields {
        map.entry(field.api_name.clone()).or_insert(Value::Null);
        let _ = validate_field_value(field, map.get(&field.api_name).unwrap_or(&Value::Null));
    }
}

fn enforce_lookups(uow: &SqliteUnitOfWork<'_>, fields: &[FieldDef], values: &Value) -> Result<(), CommandError> {
    for field in fields {
        if field.field_type != "lookup" {
            continue;
        }
        let Some(target) = values.get(&field.api_name).and_then(Value::as_str) else {
            continue;
        };
        if target.is_empty() {
            continue;
        }
        let custom = load(uow, "custom_records", target);
        if custom.is_err() {
            return Err(CommandError::validation(&field.api_name, "lookup target is missing"));
        }
    }
    Ok(())
}

fn apply_delete_behavior(uow: &mut SqliteUnitOfWork<'_>, target_id: &str) -> Result<(), CommandError> {
    let fields = list_uow(uow, "meta_fields")?;
    let records = list_uow(uow, "custom_records")?;
    for field in fields {
        if field["field_type"] != "lookup" {
            continue;
        }
        let behavior = field["delete_behavior"].as_str().unwrap_or("restrict");
        for record in &records {
            let values: Value =
                serde_json::from_str(record["values_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
            if values[field["api_name"].as_str().unwrap_or("")].as_str() != Some(target_id) {
                continue;
            }
            match behavior {
                "restrict" => {
                    return Err(CommandError::conflict("lookup restrict prevents delete"));
                }
                "clear" => {
                    let mut next = values.clone();
                    if let Some(map) = next.as_object_mut() {
                        map.insert(field["api_name"].as_str().unwrap_or("").into(), Value::Null);
                    }
                    let mut row = Map::new();
                    row.insert("values_json".into(), json!(next.to_string()));
                    uow.update_synced("custom_records", record["id"].as_str().unwrap_or(""), &row)
                        .map_err(conflict)?;
                }
                "cascade" => {
                    uow.soft_delete_synced("custom_records", record["id"].as_str().unwrap_or(""))
                        .map_err(conflict)?;
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn index_record(
    uow: &mut SqliteUnitOfWork<'_>,
    entity_id: &str,
    record_id: &str,
    fields: &[FieldDef],
    values: &Value,
) -> Result<(), CommandError> {
    let company = uow.actor().company_id.to_canonical();
    for field in fields {
        let value = values.get(&field.api_name).cloned().unwrap_or(Value::Null);
        let text = match &value {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        let num = value.as_f64().or_else(|| value.as_i64().map(|n| n as f64));
        uow.upsert_custom_field_index(&company, entity_id, record_id, &field.api_name, &text, num)
            .map_err(conflict)?;
    }
    Ok(())
}

fn normalize_template_kind(kind: &str) -> &str {
    match kind {
        "work_order" => "sub_work_order",
        "proposal" | "contract" | "change_order" | "sub_work_order" | "purchase_order" | "invoice" => kind,
        _ => "proposal",
    }
}

fn recompute_rollups(uow: &mut SqliteUnitOfWork<'_>, entity_id: &str) -> Result<(), CommandError> {
    let fields = list_uow(uow, "meta_fields")?;
    for field in fields {
        if field["field_type"] != "rollup" {
            continue;
        }
        let config: Value = serde_json::from_str(field["rollup_config"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
        let related_entity = config["related_entity_id"].as_str().unwrap_or("");
        let lookup = config["lookup_field"].as_str().unwrap_or("");
        let agg = config["aggregate"].as_str().unwrap_or("count");
        let value_field = config["value_field"].as_str().unwrap_or("");
        let parents = rows_eq(
            uow,
            "custom_records",
            "entity_id",
            field["entity_id"].as_str().unwrap_or(entity_id),
        )?;
        let children = rows_eq(uow, "custom_records", "entity_id", related_entity)?;
        for parent in parents {
            let parent_id = parent["id"].as_str().unwrap_or("");
            let mut nums = Vec::new();
            let mut count = 0usize;
            for child in &children {
                let values: Value =
                    serde_json::from_str(child["values_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
                if values[lookup].as_str() != Some(parent_id) {
                    continue;
                }
                count += 1;
                if let Some(n) = values[value_field]
                    .as_f64()
                    .or_else(|| values[value_field].as_i64().map(|v| v as f64))
                {
                    nums.push(n);
                }
            }
            let rolled =
                rollup_values(agg, &nums, count).map_err(|err| CommandError::validation("rollup", err.to_string()))?;
            let mut values: Value =
                serde_json::from_str(parent["values_json"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
            if let Some(map) = values.as_object_mut() {
                map.insert(field["api_name"].as_str().unwrap_or("").into(), rolled);
            }
            let mut row = Map::new();
            row.insert("values_json".into(), json!(values.to_string()));
            uow.update_synced("custom_records", parent_id, &row).map_err(conflict)?;
        }
    }
    Ok(())
}

fn find_entity(uow: &SqliteUnitOfWork<'_>, api: &str) -> Result<Option<Value>, CommandError> {
    Ok(list_uow(uow, "meta_entities")?
        .into_iter()
        .find(|row| row["api_name"].as_str() == Some(api)))
}

fn state_id(states: &[Value], name: &str) -> String {
    states
        .iter()
        .find(|row| row["api_name"].as_str() == Some(name) || row["label"].as_str() == Some(name))
        .and_then(|row| row["id"].as_str())
        .unwrap_or("")
        .to_string()
}

fn bump(uow: &mut SqliteUnitOfWork<'_>) -> Result<(), CommandError> {
    uow.bump_meta_schema().map_err(conflict)?;
    emit(uow, "schema.changed", "meta_entities", "schema")?;
    Ok(())
}

fn post_webhook(url: &str, payload: &str, signature: &str) -> Result<(), String> {
    let Some(rest) = url.strip_prefix("http://") else {
        return Err("standalone delivers only http loopback or reachable hosts".into());
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let mut stream = TcpStream::connect(host).map_err(|err| err.to_string())?;
    let request = format!(
        "POST /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nX-Signature: {signature}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    stream.write_all(request.as_bytes()).map_err(|err| err.to_string())?;
    let mut buf = String::new();
    stream.read_to_string(&mut buf).map_err(|err| err.to_string())?;
    if buf.contains("200") || buf.contains("204") {
        Ok(())
    } else {
        Err(buf.chars().take(80).collect())
    }
}

struct CommandHost {
    writes: Vec<Value>,
    logs: Vec<String>,
}

impl HostApi for CommandHost {
    fn read_record(&self, entity: &str, id: &str) -> Result<Value, String> {
        Ok(json!({"entity": entity, "id": id}))
    }
    fn stage_write(&mut self, command: &str, input: Value) -> Result<Value, String> {
        let staged = json!({"command": command, "input": input, "proposal": true});
        self.writes.push(staged.clone());
        Ok(staged)
    }
    fn log(&mut self, message: &str) {
        self.logs.push(message.to_string());
    }
}

fn json_to_formula(value: &Value) -> ca_formula::Value {
    match value {
        Value::Bool(v) => ca_formula::Value::Bool(*v),
        Value::Number(n) => ca_formula::Value::Number(n.to_string().parse().unwrap_or_default()),
        Value::String(text) => ca_formula::Value::Text(text.clone()),
        _ => ca_formula::Value::Text(value.to_string()),
    }
}

fn slug(label: &str) -> String {
    let mut out = String::new();
    for ch in label.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("s_{trimmed}")
    } else if trimmed.is_empty() {
        "state".into()
    } else {
        trimmed
    }
}

fn human(status: &str) -> String {
    let mut chars = status.replace('_', " ");
    if let Some(first) = chars.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    chars
}

fn named(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    order: &str,
) -> Result<Vec<Value>, CommandError> {
    ca_storage_sqlite::list_rows_named(conn, scope, table, order).map_err(conflict)
}

fn create_simple(
    uow: &mut SqliteUnitOfWork<'_>,
    table: &str,
    input: &Value,
    required: &[&str],
) -> Result<Vec<FieldChange>, CommandError> {
    for key in required {
        if input.get(*key).is_none() {
            return Err(CommandError::validation(key, format!("{key} is required")));
        }
    }
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    insert_row(uow, table, &id, fields)?;
    Ok(vec![change(table, &id, required[0], None, Some("created"))])
}

fn insert_row(
    uow: &mut SqliteUnitOfWork<'_>,
    table: &str,
    id: &str,
    fields: Map<String, Value>,
) -> Result<(), CommandError> {
    uow.insert_synced(table, id, &fields).map_err(conflict)?;
    Ok(())
}

fn list_uow(uow: &SqliteUnitOfWork<'_>, table: &str) -> Result<Vec<Value>, CommandError> {
    let scope = CompanyScope::new(uow.actor().company_id.to_canonical()).map_err(conflict)?;
    let mut rows = ca_storage_sqlite::list_rows(uow.tx(), &scope, table, "", &[]).map_err(conflict)?;
    rows.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    Ok(rows)
}

fn load(uow: &SqliteUnitOfWork<'_>, table: &str, id: &str) -> Result<Value, CommandError> {
    uow.load_synced(table, id)
        .map_err(conflict)?
        .map(Value::Object)
        .ok_or_else(|| CommandError::not_found(format!("{table} not found")))
}

fn rows_eq(uow: &SqliteUnitOfWork<'_>, table: &str, column: &str, value: &str) -> Result<Vec<Value>, CommandError> {
    let scope = CompanyScope::new(uow.actor().company_id.to_canonical()).map_err(conflict)?;
    let mut rows = ca_storage_sqlite::list_rows_eq(uow.tx(), &scope, table, column, value).map_err(conflict)?;
    rows.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    Ok(rows)
}

fn emit(uow: &mut SqliteUnitOfWork<'_>, name: &str, table: &str, id: &str) -> Result<(), CommandError> {
    uow.emit_event(name, table, id, &json!({"id": id})).map_err(conflict)?;
    Ok(())
}

fn require_human(uow: &SqliteUnitOfWork<'_>) -> Result<(), CommandError> {
    if uow.actor().actor_type != ActorType::Human {
        return Err(CommandError::forbidden("human action required"));
    }
    Ok(())
}

fn require_customization(uow: &SqliteUnitOfWork<'_>) -> Result<(), CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden(
            "admin.manage_customization is required and changes are staged",
        ));
    }
    Ok(())
}

fn copy_fields(input: &Value, fields: &mut Map<String, Value>) {
    if let Some(map) = input.as_object() {
        for (key, value) in map {
            if matches!(key.as_str(), "id" | "dry_run" | "idempotency_key") {
                continue;
            }
            fields.insert(key.clone(), value.clone());
        }
    }
}

fn req<'a>(input: &'a Value, key: &str) -> Result<&'a str, CommandError> {
    input
        .get(key)
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| CommandError::validation(key, format!("{key} is required")))
}

fn opt<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(|v| v.as_str()).filter(|v| !v.is_empty())
}

fn flag(input: &Value, key: &str) -> bool {
    input.get(key).and_then(Value::as_bool).unwrap_or(false) || input.get(key).and_then(Value::as_i64).unwrap_or(0) == 1
}

fn put_opt(fields: &mut Map<String, Value>, input: &Value, key: &str) {
    if let Some(value) = input.get(key) {
        fields.insert(key.into(), value.clone());
    }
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

/// Unused import guard for Manifest in docs.
#[allow(dead_code)]
fn _manifest_ty(_: Manifest) {}
