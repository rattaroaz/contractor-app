//! Phase 8 local RBAC, users, roles, and audit queries for standalone desktop.

use ca_core_domain::ActorType;
use ca_storage_sqlite::SqliteUnitOfWork;
use serde_json::Value;

use crate::bus::FieldChange;
use crate::{AppEngine, CommandError};

/// Apply a Phase 8 command.
pub fn apply(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "phase8.ensure_defaults" => ensure_defaults(uow),
        "role.permission_set" => permission_set(uow, input),
        "user.invite" => user_invite(uow, input),
        other => crate::phase9::apply(uow, other, input),
    }
}

/// Phase 8 queries.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let company = actor.company_id.to_canonical();
    let conn = engine.db.conn();
    match name {
        "role.list" => Ok(Value::Array(
            ca_storage_sqlite::list_roles(conn, &company).map_err(conflict)?,
        )),
        "role.permissions" => Ok(Value::Array(
            ca_storage_sqlite::list_role_permissions(conn, &company).map_err(conflict)?,
        )),
        "user.list" => Ok(Value::Array(
            ca_storage_sqlite::list_users(conn, &company).map_err(conflict)?,
        )),
        "audit.list" => Ok(Value::Array(
            ca_storage_sqlite::list_audit(conn, &company).map_err(conflict)?,
        )),
        "audit.change_log" => Ok(Value::Array(
            ca_storage_sqlite::list_change_log(conn, &company).map_err(conflict)?,
        )),
        other => crate::phase9::run_query(engine, actor, other, input),
    }
}

fn ensure_defaults(uow: &mut SqliteUnitOfWork<'_>) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden("agents cannot seed roles"));
    }
    ca_storage_sqlite::seed_roles(uow, ca_security::role_names(), ca_security::permissions_for_role)
        .map_err(conflict)?;
    Ok(vec![FieldChange {
        table: "roles".into(),
        row_id: uow.actor().company_id.to_canonical(),
        column: "name".into(),
        before: None,
        after: Some("Owner/Admin".into()),
    }])
}

fn permission_set(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden("agents cannot change permissions"));
    }
    let role_id = input.get("role_id").and_then(|v| v.as_str()).unwrap_or("");
    let key = input.get("permission_key").and_then(|v| v.as_str()).unwrap_or("");
    ca_storage_sqlite::add_permission(uow, role_id, key).map_err(conflict)?;
    Ok(vec![FieldChange {
        table: "role_permissions".into(),
        row_id: role_id.into(),
        column: "permission_key".into(),
        before: None,
        after: Some(key.into()),
    }])
}

fn user_invite(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden("agents cannot invite users"));
    }
    let email = input
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let name = input.get("display_name").and_then(|v| v.as_str()).unwrap_or("User");
    let role_name = input.get("role").and_then(|v| v.as_str()).unwrap_or("Read-only");
    if email.is_empty() {
        return Err(CommandError::validation("email", "email is required"));
    }
    let hash = ca_security::hash_password("ChangeMeNow1", &ca_security::PasswordPolicy::default())
        .map_err(|e| CommandError::validation("password", e.to_string()))?;
    let user_id = ca_storage_sqlite::invite_user(uow, &email, name, role_name, &hash).map_err(conflict)?;
    Ok(vec![FieldChange {
        table: "users".into(),
        row_id: user_id,
        column: "email_normalized".into(),
        before: None,
        after: Some(email),
    }])
}

fn conflict(err: impl ToString) -> CommandError {
    CommandError::conflict(err.to_string())
}
