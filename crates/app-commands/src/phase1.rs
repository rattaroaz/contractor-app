//! Phase 1 commands and queries: first-run, branch, local user, settings, schema.

use ca_core_domain::{ActorType, ApprovalStatus};
use ca_storage_sqlite::{CompanyRow, SqliteUnitOfWork};
use serde_json::{Value, json};

use crate::foundation::validate_company;
use crate::{AppEngine, CommandError};

/// Apply a Phase 1 command inside an open unit of work.
pub fn apply(
    uow: &mut SqliteUnitOfWork<'_>,
    name: &str,
    input: &Value,
) -> Result<Vec<crate::bus::FieldChange>, CommandError> {
    match name {
        "install.first_run" => first_run(uow, input),
        "branch.create" => {
            require_human(uow)?;
            let id = req(input, "id")?;
            let name = req(input, "name")?;
            ca_storage_sqlite::insert_branch(uow, id, name).map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![change("branches", id, "name", None, Some(name))])
        }
        "branch.update" => {
            require_human(uow)?;
            let id = req(input, "id")?;
            let name = req(input, "name")?;
            ca_storage_sqlite::update_branch(uow, id, name).map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![change("branches", id, "name", None, Some(name))])
        }
        "local_user.create" => {
            require_human(uow)?;
            let id = req(input, "id")?;
            let display = req(input, "display_name")?;
            let role = input.get("role").and_then(|v| v.as_str()).unwrap_or("office");
            ca_storage_sqlite::insert_local_user(uow, id, display, role)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![change("local_users", id, "display_name", None, Some(display))])
        }
        "local_user.update" => {
            require_human(uow)?;
            let id = req(input, "id")?;
            let display = req(input, "display_name")?;
            ca_storage_sqlite::update_local_user(uow, id, display)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![change("local_users", id, "display_name", None, Some(display))])
        }
        "settings.update" => {
            require_human(uow)?;
            let key = req(input, "key")?;
            let value = req(input, "value")?;
            ca_storage_sqlite::upsert_setting(uow.tx(), key, value)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![change("app_meta", key, "value", None, Some(value))])
        }
        "agent.create"
        | "agent.disable"
        | "agent.enable"
        | "agent.rotate"
        | "agent.revoke"
        | "agent.scopes_update"
        | "agent.limits_update" => crate::agents::apply(uow, name, input),
        "agent_proposal.undo" => crate::agents::undo(uow, input),
        other => crate::phase2::apply(uow, other, input),
    }
}

/// Phase 1 queries.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    match name {
        "system.describe" => Ok(json!({
            "app_version": env!("CARGO_PKG_VERSION"),
            "schema_version": ca_storage_sqlite::schema_version(engine.db.conn()).unwrap_or(0),
            "capabilities": ["stdio", "ipc", "review_queue"],
            "protocol": "mcp"
        })),
        "schema.list_entities"
        | "schema.describe_entity"
        | "schema.describe_workflow"
        | "schema.list_formulas"
        | "schema.describe_formula"
        | "schema.version" => crate::phase7::run_query(engine, actor, name, input),
        "agent_proposal.list" | "agent_proposal.list_mine" => list_proposals(engine, actor, name, input),
        "agent_proposal.get" => get_proposal(engine, actor, input),
        "agent_proposal.history" => {
            let id = input.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let events = ca_storage_sqlite::list_proposal_events(engine.db.conn(), id)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            let changes = ca_storage_sqlite::change_log_for_proposal(engine.db.conn(), id)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(json!({"events": events, "change_log": changes}))
        }
        "changes.preview" => preview_change(engine, actor, input),
        "agent.list" => crate::agents::list(engine, actor),
        "agent.scopes_get" => crate::agents::scopes_get(engine, actor, input),
        "agent.activity" => crate::agents::activity(engine, actor, input),
        "settings.get" => {
            let key = input.get("key").and_then(|v| v.as_str()).unwrap_or("");
            let value = ca_storage_sqlite::get_setting(engine.db.conn(), key)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(json!({"key": key, "value": value}))
        }
        other => crate::phase2::run_query(engine, actor, other, input),
    }
}

/// Mark free-text fields as untrusted content (G-25).
pub fn tag_untrusted(mut value: Value) -> Value {
    match &mut value {
        Value::Object(map) => {
            map.insert("untrusted_content".into(), json!(true));
            if let Some(name) = map.get("name").cloned()
                && name.is_string()
            {
                map.insert("name".into(), json!({"text": name, "untrusted": true}));
            }
            if let Some(payload) = map.get("payload_json").cloned() {
                map.insert("payload_json".into(), json!({"text": payload, "untrusted": true}));
            }
        }
        Value::Array(items) => {
            for item in items {
                *item = tag_untrusted(item.take());
            }
        }
        _ => {}
    }
    value
}

fn first_run(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<crate::bus::FieldChange>, CommandError> {
    require_human(uow)?;
    let company_id = req(input, "company_id")?;
    let user_id = req(input, "user_id")?;
    let name = req(input, "company_name")?;
    let time_zone = req(input, "time_zone")?;
    let currency = input.get("currency").and_then(|v| v.as_str()).unwrap_or("USD");
    let admin = req(input, "admin_display_name")?;
    validate_company(name, time_zone)?;
    if company_id != uow.actor().company_id.to_canonical() {
        return Err(CommandError::forbidden(
            "first-run company must match the actor company",
        ));
    }
    uow.insert_company(&CompanyRow {
        id: company_id.into(),
        name: name.into(),
        legal_name: None,
        default_currency: currency.into(),
        time_zone: time_zone.into(),
        row_version: 1,
        hlc_ts: String::new(),
        deleted_at: None,
        approval_status: ApprovalStatus::Approved.as_str().into(),
    })
    .map_err(|e| CommandError::conflict(e.to_string()))?;
    ca_storage_sqlite::insert_local_user(uow, user_id, admin, "admin")
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    ca_storage_sqlite::seed_default_sequences(uow, company_id).map_err(|e| CommandError::conflict(e.to_string()))?;
    let mut n = 0u32;
    let clock_ms = chrono::Utc::now().timestamp_millis();
    let mut ids = || {
        n += 1;
        let mut ids_gen = ca_core_domain::SystemIdGen;
        let _ = (n, clock_ms);
        ca_core_domain::IdGen::next_v7(&mut ids_gen, clock_ms).to_canonical()
    };
    ca_storage_sqlite::seed_company_defaults(uow, &mut ids).map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(vec![change("companies", company_id, "name", None, Some(name))])
}

fn list_proposals(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let status = input.get("status").and_then(|v| v.as_str());
    let agent = if name == "agent_proposal.list_mine" {
        Some(actor.actor_id.to_canonical())
    } else {
        None
    };
    let rows = ca_storage_sqlite::list_proposals(
        engine.db.conn(),
        &actor.company_id.to_canonical(),
        agent.as_deref(),
        status,
    )
    .map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(tag_untrusted(Value::Array(rows)))
}

fn preview_change(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    let _ = (engine, actor, input);
    Err(CommandError::validation(
        "command",
        "changes.preview is dispatched by MCP as a dry-run command",
    ))
}

fn get_proposal(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    let id = req(input, "id")?;
    let row = ca_storage_sqlite::load_proposal(engine.db.conn(), &actor.company_id.to_canonical(), id)
        .map_err(|e| CommandError::conflict(e.to_string()))?
        .ok_or_else(|| CommandError::not_found("proposal not found"))?;
    Ok(tag_untrusted(json!({
        "id": id,
        "status": row.status,
        "command_name": row.command_name,
        "command_input_json": row.command_input_json,
        "base_versions_json": row.base_versions_json,
    })))
}

pub(crate) fn describe_entity(entity: &str) -> Value {
    match entity {
        "companies" => json!({"entity": "companies", "fields": [
            {"name": "id", "type": "uuid"},
            {"name": "name", "type": "string"},
            {"name": "time_zone", "type": "iana"},
            {"name": "default_currency", "type": "iso4217"}
        ]}),
        "agent_proposals" => json!({"entity": "agent_proposals", "fields": [
            {"name": "id", "type": "uuid"},
            {"name": "status", "type": "enum", "allowed": ["pending_approval", "applied", "rejected", "expired", "superseded"]}
        ]}),
        other => json!({"entity": other, "fields": []}),
    }
}

fn require_human(uow: &SqliteUnitOfWork<'_>) -> Result<(), CommandError> {
    if uow.actor().actor_type != ActorType::Human {
        return Err(CommandError::forbidden("human admin required"));
    }
    Ok(())
}

fn req<'a>(input: &'a Value, field: &str) -> Result<&'a str, CommandError> {
    input
        .get(field)
        .and_then(|v| v.as_str())
        .ok_or_else(|| CommandError::validation(field, format!("{field} is required")))
}

fn change(
    table: &str,
    row_id: &str,
    column: &str,
    before: Option<&str>,
    after: Option<&str>,
) -> crate::bus::FieldChange {
    crate::bus::FieldChange {
        table: table.into(),
        row_id: row_id.into(),
        column: column.into(),
        before: before.map(str::to_string),
        after: after.map(str::to_string),
    }
}
