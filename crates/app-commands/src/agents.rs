//! Human-admin agent principal management.

use ca_core_domain::ActorType;
use ca_storage_sqlite::SqliteUnitOfWork;
use serde_json::{Value, json};

use crate::{AppEngine, CommandError};

/// Apply an agent-management command.
pub fn apply(
    uow: &mut SqliteUnitOfWork<'_>,
    name: &str,
    input: &Value,
) -> Result<Vec<crate::bus::FieldChange>, CommandError> {
    if uow.actor().actor_type != ActorType::Human {
        return Err(CommandError::forbidden("only human admins can manage agents"));
    }
    match name {
        "agent.create" => {
            let id = req(input, "id")?;
            let agent_name = req(input, "name")?;
            let description = input.get("description").and_then(|v| v.as_str()).unwrap_or("");
            let token_hash = req(input, "token_hash")?;
            let credential_id = req(input, "credential_id")?;
            let scope_id = req(input, "scope_id")?;
            let limits_id = req(input, "limits_id")?;
            ca_storage_sqlite::insert_agent(
                uow,
                id,
                agent_name,
                description,
                token_hash,
                credential_id,
                scope_id,
                limits_id,
            )
            .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![change("agent_principals", id, "name", None, Some(agent_name))])
        }
        "agent.disable" => set_status(uow, input, "disabled"),
        "agent.enable" => set_status(uow, input, "active"),
        "agent.revoke" => set_status(uow, input, "revoked"),
        "agent.rotate" => {
            let id = req(input, "id")?;
            let token_hash = req(input, "token_hash")?;
            let credential_id = req(input, "credential_id")?;
            ca_storage_sqlite::rotate_agent_token(uow, id, credential_id, token_hash)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![change(
                "agent_credentials",
                id,
                "token_hash",
                None,
                Some("rotated"),
            )])
        }
        "agent.scopes_update" => {
            let id = req(input, "id")?;
            let allow = scope_keys(input);
            ca_storage_sqlite::replace_scopes(uow, id, &allow).map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![change("agent_scopes", id, "scope_key", None, Some("updated"))])
        }
        "agent.limits_update" => {
            let id = req(input, "id")?;
            ca_storage_sqlite::update_limits(
                uow,
                id,
                input.get("max_amount_per_proposal_minor").and_then(|v| v.as_i64()),
                input.get("max_amount_per_day_minor").and_then(|v| v.as_i64()),
                input.get("max_calls_per_minute").and_then(|v| v.as_i64()).unwrap_or(60),
                input.get("max_calls_per_day").and_then(|v| v.as_i64()).unwrap_or(1000),
                input
                    .get("max_proposals_per_day")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(100),
            )
            .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![change(
                "agent_limits",
                id,
                "max_calls_per_minute",
                None,
                Some("updated"),
            )])
        }
        other => Err(CommandError::not_found(format!("unknown command {other}"))),
    }
}

/// Reverse an applied proposal when the domain allows it.
pub fn undo(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<crate::bus::FieldChange>, CommandError> {
    if uow.actor().actor_type != ActorType::Human {
        return Err(CommandError::forbidden("only humans can undo"));
    }
    let id = req(input, "proposal_id")?;
    let row = ca_storage_sqlite::load_proposal(uow.tx(), &uow.actor().company_id.to_canonical(), id)
        .map_err(|e| CommandError::conflict(e.to_string()))?
        .ok_or_else(|| CommandError::not_found("proposal not found"))?;
    if row.status != "applied" {
        return Err(CommandError::conflict("only applied proposals can be undone"));
    }
    if row.command_name != "company.update" {
        return Err(CommandError::conflict("this proposal is irreversible"));
    }
    let changes =
        ca_storage_sqlite::change_log_for_proposal(uow.tx(), id).map_err(|e| CommandError::conflict(e.to_string()))?;
    let current = uow
        .get_company(&uow.actor().company_id.to_canonical())
        .map_err(|e| CommandError::conflict(e.to_string()))?
        .ok_or_else(|| CommandError::not_found("company not found"))?;
    let mut name = current.name.clone();
    let mut time_zone = current.time_zone.clone();
    for change in changes {
        if change["column_name"] == "name"
            && let Some(old) = change["old_value"].as_str()
        {
            name = old.to_string();
        }
        if change["column_name"] == "time_zone"
            && let Some(old) = change["old_value"].as_str()
        {
            time_zone = old.to_string();
        }
    }
    uow.update_company(&current.id, &name, &time_zone)
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(vec![crate::bus::FieldChange {
        table: "companies".into(),
        row_id: current.id,
        column: "name".into(),
        before: Some(current.name),
        after: Some(name),
    }])
}

/// Read the persisted scope matrix for one agent.
pub fn scopes_get(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    if actor.actor_type != ActorType::Human {
        return Err(CommandError::forbidden("only human admins can read agent scopes"));
    }
    let id = req(input, "id")?;
    let (allow, deny) = ca_storage_sqlite::load_agent_scopes(engine.db.conn(), id, &actor.company_id.to_canonical())
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(matrix_from_keys(&allow, &deny))
}

fn scope_keys(input: &Value) -> Vec<String> {
    let mut allow = input
        .get("allow")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if let Some(entities) = input.get("entities").and_then(|v| v.as_object()) {
        for (entity, perms) in entities {
            for perm in ["read", "propose", "draft"] {
                if perms.get(perm).and_then(|v| v.as_bool()) == Some(true) {
                    allow.push(format!("{entity}:{perm}"));
                    allow.push(scope_domain(entity).to_string());
                }
            }
        }
    }
    if let Some(fields) = input.get("hidden_fields").and_then(|v| v.as_array()) {
        for field in fields {
            if let Some(name) = field.as_str() {
                allow.push(format!("field:hide:{name}"));
            }
        }
    }
    if let Some(company) = input.get("company_id").and_then(|v| v.as_str()) {
        allow.push(format!("company:{company}"));
    }
    if let Some(branches) = input.get("branch_ids").and_then(|v| v.as_array()) {
        for branch in branches {
            if let Some(id) = branch.as_str() {
                allow.push(format!("branch:{id}"));
            }
        }
    }
    allow.sort();
    allow.dedup();
    allow
}

fn scope_domain(entity: &str) -> &str {
    match entity {
        "companies" => "company",
        "branches" => "branch",
        "local_users" => "local_user",
        other => other,
    }
}

fn matrix_from_keys(allow: &[String], deny: &[String]) -> Value {
    let mut entities = serde_json::Map::new();
    let mut hidden = Vec::new();
    let mut branches = Vec::new();
    let mut company = Value::Null;
    for key in allow {
        if let Some(field) = key.strip_prefix("field:hide:") {
            hidden.push(field.to_string());
        } else if let Some(branch) = key.strip_prefix("branch:") {
            branches.push(branch.to_string());
        } else if let Some(id) = key.strip_prefix("company:") {
            company = json!(id);
        } else if let Some((entity, perm)) = key.split_once(':') {
            let entry = entities
                .entry(entity.to_string())
                .or_insert_with(|| json!({"read": false, "propose": false, "draft": false}));
            entry[perm] = json!(true);
        }
    }
    json!({
        "entities": entities,
        "hidden_fields": hidden,
        "company_id": company,
        "branch_ids": branches,
        "allow": allow,
        "deny": deny
    })
}

/// List agents.
pub fn list(engine: &AppEngine<'_>, actor: &ca_core_domain::ActorContext) -> Result<Value, CommandError> {
    if actor.actor_type != ActorType::Human {
        return Err(CommandError::forbidden("only human admins can list agents"));
    }
    let rows = ca_storage_sqlite::list_agents(engine.db.conn(), &actor.company_id.to_canonical())
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(Value::Array(rows))
}

/// Activity log.
pub fn activity(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    if actor.actor_type != ActorType::Human {
        return Err(CommandError::forbidden("only human admins can read agent activity"));
    }
    let agent = input.get("agent_id").and_then(|v| v.as_str());
    let rows = ca_storage_sqlite::list_activity(engine.db.conn(), &actor.company_id.to_canonical(), agent)
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(json!({"rows": rows}))
}

fn set_status(
    uow: &mut SqliteUnitOfWork<'_>,
    input: &Value,
    status: &str,
) -> Result<Vec<crate::bus::FieldChange>, CommandError> {
    let id = req(input, "id")?;
    ca_storage_sqlite::set_agent_status(uow, id, status).map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(vec![change("agent_principals", id, "status", None, Some(status))])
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
