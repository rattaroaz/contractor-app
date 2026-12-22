use ca_core_domain::{ActorContext, ActorId, ActorLimits, ActorType, CompanyId, DeviceId, ScopeSet};

use ca_storage_sqlite::Db;

use crate::CommandError;

/// Resolve a verified token hash to an agent actor. Unknown, inactive, revoked, or expired agents are rejected.
/// Local MCP agents inherit the installation `app_meta.device_id`.
pub fn actor_from_token_hash(db: &Db, token_hash: &str, request_id: &str) -> Result<ActorContext, CommandError> {
    actor_from_token_hash_at(db, token_hash, request_id, &now_rfc3339())
}

/// Resolve a token at a specific RFC 3339 instant (tests inject time).
pub fn actor_from_token_hash_at(
    db: &Db,
    token_hash: &str,
    request_id: &str,
    now: &str,
) -> Result<ActorContext, CommandError> {
    let (agent_id, company_id) = ca_storage_sqlite::resolve_agent(db.conn(), token_hash, now)
        .map_err(|e| CommandError::conflict(e.to_string()))?
        .ok_or_else(|| CommandError::forbidden("unknown, inactive, revoked, or expired agent token"))?;
    let device_text =
        ca_storage_sqlite::install_device_id(db.conn()).map_err(|e| CommandError::conflict(e.to_string()))?;
    let device_id = DeviceId::parse(&device_text).map_err(|e| CommandError::validation("device_id", e.to_string()))?;
    let (allow, deny) = ca_storage_sqlite::load_agent_scopes(db.conn(), &agent_id, &company_id)
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    let limits = ca_storage_sqlite::load_agent_limits(db.conn(), &agent_id, &company_id)
        .map_err(|e| CommandError::conflict(e.to_string()))?
        .map(|row| ActorLimits {
            max_amount_per_proposal_minor: row.0,
            max_amount_per_day_minor: row.1,
            max_calls_per_minute: u32::try_from(row.2).ok(),
            max_calls_per_day: u32::try_from(row.3).ok(),
            max_proposals_per_day: u32::try_from(row.4).ok(),
        })
        .unwrap_or_default();
    Ok(ActorContext {
        actor_type: ActorType::Agent,
        actor_id: ActorId::parse(&agent_id).map_err(|e| CommandError::validation("agent_id", e.to_string()))?,
        company_id: CompanyId::parse(&company_id).map_err(|e| CommandError::validation("company_id", e.to_string()))?,
        device_id,
        scopes: ScopeSet { allow, deny },
        limits,
        dry_run: false,
        idempotency_key: None,
        request_id: request_id.into(),
    })
}

fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
