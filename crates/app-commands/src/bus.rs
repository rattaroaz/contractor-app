use ca_core_domain::{ActorContext, ActorType, ApprovalStatus};
use ca_storage_core::{Clock, UnitOfWork};
use ca_storage_sqlite::{CompanyRow, SqliteUnitOfWork};
use ca_sync_protocol::content_hash;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::foundation::{CompanyUpdate, CreateCompany, FinancialPriceEdit, GetCompany, validate_company};
use crate::policy::{PolicyDecision, authorize_command, authorize_query, classify};
use crate::proposals::stage_proposal;
use crate::traits::{Command, Query, find_command, find_query};
use crate::{AppEngine, CommandError};

/// Field-level preview change.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FieldChange {
    /// Table.
    pub table: String,
    /// Row id.
    pub row_id: String,
    /// Column.
    pub column: String,
    /// Before.
    pub before: Option<String>,
    /// After.
    pub after: Option<String>,
}

/// Dry-run preview.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preview {
    /// Field changes.
    pub changes: Vec<FieldChange>,
    /// Computed totals.
    pub computed_totals: Value,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Policy outcome.
    pub policy_outcome: String,
    /// Always true after a dry run rolls back.
    pub rollback_confirmed: bool,
}

/// Command result.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommandOutcome {
    /// Applied data, when committed.
    pub data: Option<Value>,
    /// Dry-run preview.
    pub preview: Option<Preview>,
    /// Staged proposal.
    pub proposal: Option<Value>,
}

/// Command bus.
pub struct CommandBus;

impl CommandBus {
    /// Create the bus.
    pub fn new() -> Self {
        Self
    }

    /// Run one named command.
    pub fn execute(
        &self,
        engine: &mut AppEngine<'_>,
        actor: &ActorContext,
        name: &str,
        input: &Value,
    ) -> Result<CommandOutcome, CommandError> {
        let started = std::time::Instant::now();
        let result = self.execute_inner(engine, actor, name, input);
        audit_agent_call(
            engine,
            actor,
            name,
            input,
            &result,
            started.elapsed().as_millis() as i64,
        );
        result
    }

    fn execute_inner(
        &self,
        engine: &mut AppEngine<'_>,
        actor: &ActorContext,
        name: &str,
        input: &Value,
    ) -> Result<CommandOutcome, CommandError> {
        let (decision, risk) = classify(actor, name);
        if decision == PolicyDecision::Denied {
            return Err(CommandError::forbidden(format!("{name} is not allowed for this actor")));
        }
        let command = find_command(name).ok_or_else(|| CommandError::not_found(format!("unknown command {name}")))?;
        command.validate(input)?;
        command.authorize(actor)?;
        authorize_command(actor, name)?;
        if let Some(key) = &actor.idempotency_key
            && !actor.dry_run
            && let Some(stored) = lookup_idempotency(engine, actor, name, key, input)?
        {
            return Ok(stored);
        }
        if actor.actor_type == ActorType::Agent {
            enforce_limits(engine, actor, input)?;
        }

        let preview = simulate(engine, actor, name, input, decision)?;
        if actor.dry_run {
            return Ok(CommandOutcome {
                data: None,
                preview: Some(preview),
                proposal: None,
            });
        }
        if decision == PolicyDecision::RequiresApproval {
            if actor.actor_type == ActorType::Agent {
                enforce_proposal_limits(engine, actor, input)?;
            }
            let proposal_id = stage_proposal(engine, actor, name, input, &preview, risk)?;
            let outcome = CommandOutcome {
                data: None,
                preview: Some(preview),
                proposal: Some(json!({"proposal_id": proposal_id, "status": "pending_approval"})),
            };
            return Ok(outcome);
        }
        let mut uow = SqliteUnitOfWork::begin(engine.db.conn_mut(), actor.clone(), engine.clock)
            .map_err(|e| CommandError::conflict(e.to_string()))?;
        let changes = apply_in_uow(&mut uow, name, input)?;
        emit_for_command(&mut uow, name, input)?;
        let outcome = CommandOutcome {
            data: Some(json!({"changes": changes})),
            preview: None,
            proposal: None,
        };
        store_idempotency_in(&uow, actor, name, input, &outcome)?;
        uow.commit_owned().map_err(|e| CommandError::conflict(e.to_string()))?;
        Ok(outcome)
    }

    /// Run a batch in one transaction. Any failure rolls every command back.
    pub fn execute_batch(
        &self,
        engine: &mut AppEngine<'_>,
        actor: &ActorContext,
        commands: &[(String, Value)],
    ) -> Result<Vec<CommandOutcome>, CommandError> {
        if actor.dry_run {
            let mut out = Vec::new();
            for (name, input) in commands {
                out.push(self.execute(engine, actor, name, input)?);
            }
            return Ok(out);
        }
        let mut uow = SqliteUnitOfWork::begin(engine.db.conn_mut(), actor.clone(), engine.clock)
            .map_err(|e| CommandError::conflict(e.to_string()))?;
        let mut results = Vec::new();
        for (name, input) in commands {
            let command =
                find_command(name).ok_or_else(|| CommandError::not_found(format!("unknown command {name}")))?;
            command.validate(input)?;
            command.authorize(actor)?;
            let (decision, _) = classify(actor, name);
            if decision != PolicyDecision::Direct {
                uow.rollback().map_err(|e| CommandError::conflict(e.to_string()))?;
                return Err(CommandError::forbidden(format!(
                    "{name} cannot run inside a direct batch"
                )));
            }
            match apply_in_uow(&mut uow, name, input) {
                Ok(changes) => {
                    emit_for_command(&mut uow, name, input)?;
                    results.push(CommandOutcome {
                        data: Some(json!({"changes": changes})),
                        preview: None,
                        proposal: None,
                    });
                }
                Err(err) => {
                    uow.rollback().map_err(|e| CommandError::conflict(e.to_string()))?;
                    return Err(err);
                }
            }
        }
        uow.commit_owned().map_err(|e| CommandError::conflict(e.to_string()))?;
        Ok(results)
    }
}

impl Default for CommandBus {
    fn default() -> Self {
        Self::new()
    }
}

/// Query bus.
pub struct QueryBus;

impl QueryBus {
    /// Run a named query.
    pub fn execute(
        engine: &AppEngine<'_>,
        actor: &ActorContext,
        name: &str,
        input: &Value,
    ) -> Result<Value, CommandError> {
        let started = std::time::Instant::now();
        let result = (|| {
            let query = find_query(name).ok_or_else(|| CommandError::not_found(format!("unknown query {name}")))?;
            query.authorize(actor)?;
            authorize_query(actor, name)?;
            query.execute(engine, actor, input.clone())
        })();
        if actor.actor_type == ActorType::Agent {
            let outcome = match &result {
                Ok(_) => "ok",
                Err(err) if err.code == crate::ErrorCode::Forbidden => "denied",
                Err(_) => "error",
            };
            let _ = record_tool_call(
                engine.db,
                engine.clock,
                actor,
                name,
                input,
                outcome,
                result.as_ref().err(),
                None,
                started.elapsed().as_millis() as i64,
            );
        }
        result
    }
}

/// Query implementation used by the query registry.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    match name {
        "company.get" => {
            let q: GetCompany =
                serde_json::from_value(input.clone()).map_err(|e| CommandError::validation("id", e.to_string()))?;
            let row = ca_storage_sqlite::get_live_company(engine.db.conn(), &actor.company_id.to_canonical(), &q.id)
                .map_err(|e| CommandError::conflict(e.to_string()))?
                .ok_or_else(|| CommandError::not_found("company not found"))?;
            Ok(crate::phase1::tag_untrusted(row))
        }
        "finance.totals" => {
            let (estimates, invoices) = crate::financial_totals_query(engine.db, &actor.company_id.to_canonical())?;
            Ok(json!({"estimates_minor": estimates, "invoices_minor": invoices}))
        }
        "events.list" => {
            let after = input.get("after_seq").and_then(|v| v.as_i64()).unwrap_or(0);
            let rows = ca_storage_sqlite::list_events(engine.db.conn(), &actor.company_id.to_canonical(), after)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(crate::phase1::tag_untrusted(Value::Array(rows)))
        }
        other => crate::phase1::run_query(engine, actor, other, input),
    }
}

fn simulate(
    engine: &mut AppEngine<'_>,
    actor: &ActorContext,
    name: &str,
    input: &Value,
    decision: PolicyDecision,
) -> Result<Preview, CommandError> {
    let before = logical_snapshot(engine)?;
    let (changes, computed_totals) = preview_apply(engine, actor, name, input)?;
    let after = logical_snapshot(engine)?;
    if before != after {
        return Err(CommandError::conflict("dry-run simulation leaked writes"));
    }
    Ok(Preview {
        changes,
        computed_totals,
        warnings: crate::phase2::preview_warnings(engine, actor, name, input),
        policy_outcome: match decision {
            PolicyDecision::Direct => "allowed".into(),
            PolicyDecision::RequiresApproval => "requires_approval".into(),
            PolicyDecision::Denied => "denied".into(),
        },
        rollback_confirmed: true,
    })
}

fn preview_apply(
    engine: &mut AppEngine<'_>,
    actor: &ActorContext,
    name: &str,
    input: &Value,
) -> Result<(Vec<FieldChange>, Value), CommandError> {
    let mut uow = SqliteUnitOfWork::begin(engine.db.conn_mut(), actor.clone(), engine.clock)
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    let changes = apply_in_uow(&mut uow, name, input)?;
    let mut totals = crate::phase3::preview_totals_in_uow(&uow, input);
    if totals.as_object().is_none_or(|map| map.is_empty()) {
        totals = crate::phase4::preview_totals_in_uow(&uow, input);
    }
    if totals.as_object().is_none_or(|map| map.is_empty()) {
        totals = crate::phase5::preview_totals_in_uow(&uow, input);
    }
    if totals.as_object().is_none_or(|map| map.is_empty()) {
        totals = crate::phase6::preview_totals_in_uow(&uow, input);
    }
    uow.rollback().map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok((changes, totals))
}

/// Apply a command inside an open unit of work.
pub fn apply_in_uow(
    uow: &mut SqliteUnitOfWork<'_>,
    name: &str,
    input: &Value,
) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "company.create" => {
            let cmd: CreateCompany =
                serde_json::from_value(input.clone()).map_err(|e| CommandError::validation("input", e.to_string()))?;
            validate_company(&cmd.name, &cmd.time_zone)?;
            if uow.actor().actor_type == ActorType::Agent && cmd.id != uow.actor().company_id.to_canonical() {
                return Err(CommandError::forbidden(
                    "company.create is limited to the actor company",
                ));
            }
            uow.insert_company(&CompanyRow {
                id: cmd.id.clone(),
                name: cmd.name.clone(),
                legal_name: None,
                default_currency: "USD".into(),
                time_zone: cmd.time_zone.clone(),
                row_version: 1,
                hlc_ts: String::new(),
                deleted_at: None,
                approval_status: ApprovalStatus::Approved.as_str().into(),
            })
            .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![FieldChange {
                table: "companies".into(),
                row_id: cmd.id,
                column: "name".into(),
                before: None,
                after: Some(cmd.name),
            }])
        }
        "company.update" => {
            let cmd: CompanyUpdate =
                serde_json::from_value(input.clone()).map_err(|e| CommandError::validation("input", e.to_string()))?;
            validate_company(&cmd.name, &cmd.time_zone)?;
            require_actor_company(uow, &cmd.id)?;
            let before = uow
                .get_company(&cmd.id)
                .map_err(|e| CommandError::conflict(e.to_string()))?
                .ok_or_else(|| CommandError::not_found("company not found"))?;
            uow.update_company(&cmd.id, &cmd.name, &cmd.time_zone)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![
                FieldChange {
                    table: "companies".into(),
                    row_id: cmd.id.clone(),
                    column: "name".into(),
                    before: Some(before.name),
                    after: Some(cmd.name),
                },
                FieldChange {
                    table: "companies".into(),
                    row_id: cmd.id,
                    column: "time_zone".into(),
                    before: Some(before.time_zone),
                    after: Some(cmd.time_zone),
                },
            ])
        }
        "company.delete" => {
            let id = input
                .get("id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CommandError::validation("id", "id is required"))?;
            require_actor_company(uow, id)?;
            let before = uow
                .get_company(id)
                .map_err(|e| CommandError::conflict(e.to_string()))?
                .ok_or_else(|| CommandError::not_found("company not found"))?;
            uow.soft_delete_company(id)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![FieldChange {
                table: "companies".into(),
                row_id: id.into(),
                column: "deleted_at".into(),
                before: before.deleted_at,
                after: Some("set".into()),
            }])
        }
        "estimate.propose_price" | "invoice.propose_price" => {
            let table = table_for_command(name)?;
            let cmd = price_edit(name, input)?;
            let before = financial_total(uow, table, &cmd.id)?;
            uow.update_financial_total(table, &cmd.id, cmd.total_minor)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Ok(vec![FieldChange {
                table: table.into(),
                row_id: cmd.id,
                column: "total_minor".into(),
                before: Some(before.to_string()),
                after: Some(cmd.total_minor.to_string()),
            }])
        }
        "test.fail_after_write" => {
            let cmd: CompanyUpdate =
                serde_json::from_value(input.clone()).map_err(|e| CommandError::validation("input", e.to_string()))?;
            uow.update_company(&cmd.id, &cmd.name, &cmd.time_zone)
                .map_err(|e| CommandError::conflict(e.to_string()))?;
            Err(CommandError::conflict("forced failure after partial writes"))
        }
        other => crate::phase1::apply(uow, other, input),
    }
}

/// Table owned by a command. Caller-supplied table names are not trusted.
pub fn table_for_command(name: &str) -> Result<&'static str, CommandError> {
    match name {
        "company.create" | "company.update" | "company.delete" => Ok("companies"),
        "estimate.propose_price" => Ok("estimates"),
        "invoice.propose_price" => Ok("invoices"),
        other => Err(CommandError::validation(
            "command",
            format!("no target table for {other}"),
        )),
    }
}

/// Parse a price edit and reject a table that does not match the command.
pub fn price_edit(name: &str, input: &Value) -> Result<FinancialPriceEdit, CommandError> {
    let mut cmd: FinancialPriceEdit =
        serde_json::from_value(input.clone()).map_err(|e| CommandError::validation("input", e.to_string()))?;
    let table = table_for_command(name)?;
    if !cmd.table.is_empty() && cmd.table != table {
        return Err(CommandError::validation(
            "table",
            format!("{name} can only change {table}"),
        ));
    }
    cmd.table = table.into();
    Ok(cmd)
}

fn require_actor_company(uow: &SqliteUnitOfWork<'_>, id: &str) -> Result<(), CommandError> {
    if id != uow.actor().company_id.to_canonical() {
        return Err(CommandError::forbidden("row is outside the actor company"));
    }
    Ok(())
}

fn financial_total(uow: &SqliteUnitOfWork<'_>, table: &str, id: &str) -> Result<i64, CommandError> {
    ca_storage_sqlite::financial_total(uow.tx(), &uow.actor().company_id.to_canonical(), table, id)
        .map_err(|e| CommandError::not_found(e.to_string()))
}

fn emit_for_command(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<(), CommandError> {
    let id = input.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let table = table_for_command(name).unwrap_or("companies");
    uow.emit_event(name, table, id, &json!({"command": name}))
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(())
}

fn logical_snapshot(engine: &AppEngine<'_>) -> Result<String, CommandError> {
    ca_storage_sqlite::logical_snapshot(engine.db.conn()).map_err(|e| CommandError::conflict(e.to_string()))
}

fn request_hash(name: &str, input: &Value) -> String {
    content_hash(format!("{name}\n{input}").as_bytes())
}

fn lookup_idempotency(
    engine: &AppEngine<'_>,
    actor: &ActorContext,
    name: &str,
    key: &str,
    input: &Value,
) -> Result<Option<CommandOutcome>, CommandError> {
    let hash = request_hash(name, input);
    match ca_storage_sqlite::lookup_idempotency(
        engine.db.conn(),
        &actor.company_id.to_canonical(),
        &actor.actor_id.to_canonical(),
        key,
    )
    .map_err(|e| CommandError::conflict(e.to_string()))?
    {
        Some((stored_hash, result)) => {
            if stored_hash != hash {
                Err(CommandError::conflict(
                    "idempotency key reused with a different payload",
                ))
            } else {
                let outcome = serde_json::from_str(&result).map_err(|e| CommandError::conflict(e.to_string()))?;
                Ok(Some(outcome))
            }
        }
        None => Ok(None),
    }
}

fn store_idempotency_in(
    uow: &SqliteUnitOfWork<'_>,
    actor: &ActorContext,
    name: &str,
    input: &Value,
    outcome: &CommandOutcome,
) -> Result<(), CommandError> {
    let Some(key) = &actor.idempotency_key else {
        return Ok(());
    };
    if actor.dry_run {
        return Ok(());
    }
    let hash = request_hash(name, input);
    let result = serde_json::to_string(outcome).map_err(|e| CommandError::conflict(e.to_string()))?;
    ca_storage_sqlite::store_idempotency(
        uow.tx(),
        &actor.company_id.to_canonical(),
        &actor.actor_id.to_canonical(),
        key,
        &hash,
        &result,
        &uow.now_rfc3339(),
    )
    .map_err(|e| CommandError::conflict(e.to_string()))
}

fn enforce_limits(engine: &AppEngine<'_>, actor: &ActorContext, input: &Value) -> Result<(), CommandError> {
    if let Some(max) = actor.limits.max_amount_per_proposal_minor
        && let Some(amount) = input.get("total_minor").and_then(|v| v.as_i64())
        && amount > max
    {
        return Err(CommandError::limit(format!(
            "amount {amount} exceeds per-proposal limit {max}"
        )));
    }
    let now = engine.clock.now_ms();
    if let Some(max) = actor.limits.max_calls_per_minute {
        let since = rfc3339(now - 60_000);
        let count = ca_storage_sqlite::count_recent_calls(engine.db.conn(), &actor.actor_id.to_canonical(), &since)
            .map_err(|e| CommandError::conflict(e.to_string()))?;
        if count >= i64::from(max) {
            return Err(CommandError::limit("rate limit exceeded"));
        }
    }
    if let Some(max) = actor.limits.max_calls_per_day {
        let since = rfc3339(now - 86_400_000);
        let count = ca_storage_sqlite::count_calls_since(engine.db.conn(), &actor.actor_id.to_canonical(), &since)
            .map_err(|e| CommandError::conflict(e.to_string()))?;
        if count >= i64::from(max) {
            return Err(CommandError::limit("daily call limit exceeded"));
        }
    }
    Ok(())
}

fn enforce_proposal_limits(engine: &AppEngine<'_>, actor: &ActorContext, input: &Value) -> Result<(), CommandError> {
    let now = engine.clock.now_ms();
    let since = rfc3339(now - 86_400_000);
    let company = actor.company_id.to_canonical();
    let agent = actor.actor_id.to_canonical();
    if let Some(max) = actor.limits.max_proposals_per_day {
        let count = ca_storage_sqlite::count_proposals_since(engine.db.conn(), &company, &agent, &since)
            .map_err(|e| CommandError::conflict(e.to_string()))?;
        if count >= i64::from(max) {
            return Err(CommandError::limit("daily proposal limit exceeded"));
        }
    }
    if let Some(max) = actor.limits.max_amount_per_day_minor
        && let Some(amount) = input.get("total_minor").and_then(|v| v.as_i64())
    {
        let used = ca_storage_sqlite::sum_proposal_amounts_since(engine.db.conn(), &company, &agent, &since)
            .map_err(|e| CommandError::conflict(e.to_string()))?;
        if used + amount > max {
            return Err(CommandError::limit("daily amount limit exceeded"));
        }
    }
    Ok(())
}

fn audit_agent_call(
    engine: &AppEngine<'_>,
    actor: &ActorContext,
    name: &str,
    input: &Value,
    result: &Result<CommandOutcome, CommandError>,
    duration_ms: i64,
) {
    if actor.actor_type != ActorType::Agent {
        return;
    }
    let outcome = match result {
        Ok(ok) if ok.proposal.is_some() => "proposal_staged",
        Ok(_) => "ok",
        Err(err) if err.code == crate::ErrorCode::Forbidden => "denied",
        Err(_) => "error",
    };
    let proposal_id = result
        .as_ref()
        .ok()
        .and_then(|ok| ok.proposal.as_ref())
        .and_then(|p| p.get("proposal_id"))
        .and_then(|v| v.as_str());
    let _ = record_tool_call(
        engine.db,
        engine.clock,
        actor,
        name,
        input,
        outcome,
        result.as_ref().err(),
        proposal_id,
        duration_ms,
    );
}

#[allow(clippy::too_many_arguments)]
fn record_tool_call(
    db: &ca_storage_sqlite::Db,
    clock: &dyn Clock,
    actor: &ActorContext,
    name: &str,
    input: &Value,
    outcome: &str,
    err: Option<&CommandError>,
    proposal_id: Option<&str>,
    duration_ms: i64,
) -> Result<(), CommandError> {
    let mut ids = ca_core_domain::SystemIdGen;
    let id = ca_core_domain::IdGen::next_v7(&mut ids, clock.now_ms()).to_canonical();
    ca_storage_sqlite::insert_tool_call_timed(
        db.conn(),
        &id,
        &actor.company_id.to_canonical(),
        &actor.actor_id.to_canonical(),
        name,
        &request_hash(name, input),
        actor.dry_run,
        outcome,
        err.map(|e| match e.code {
            crate::ErrorCode::Validation => "validation",
            crate::ErrorCode::Forbidden => "forbidden",
            crate::ErrorCode::Conflict => "conflict",
            crate::ErrorCode::LimitExceeded => "limit_exceeded",
            crate::ErrorCode::NotFound => "not_found",
        }),
        proposal_id,
        &actor.request_id,
        &rfc3339(clock.now_ms()),
        duration_ms,
    )
    .map_err(|e| CommandError::conflict(e.to_string()))
}

fn rfc3339(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let millis = ms.rem_euclid(1000);
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60
    )
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
}
