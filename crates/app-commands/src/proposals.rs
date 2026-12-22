use ca_core_domain::{ActorContext, ActorType};
use ca_storage_sqlite::{SqliteUnitOfWork, insert_proposal, load_proposal, mark_proposal, row_hlc};
use serde_json::{Value, json};

use crate::bus::{Preview, apply_in_uow, price_edit, table_for_command};
use crate::{AppEngine, CommandError};

/// One row a proposal read or will write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetRow {
    /// Table.
    pub table: String,
    /// Row id.
    pub id: String,
}

/// Rows targeted by a command. Create commands have no existing row.
pub fn targets_for(command: &str, input: &Value) -> Result<Vec<TargetRow>, CommandError> {
    match command {
        "custom.propose_update" | "custom.record_update" | "custom.record_delete" => {
            let id = input
                .get("id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CommandError::validation("id", "id is required"))?;
            Ok(vec![TargetRow {
                table: "custom_records".into(),
                id: id.into(),
            }])
        }
        "custom.propose_transition" | "workflow.transition" => {
            let id = input
                .get("record_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CommandError::validation("record_id", "record_id is required"))?;
            Ok(vec![TargetRow {
                table: "custom_records".into(),
                id: id.into(),
            }])
        }
        "company.create"
        | "crm.propose_account"
        | "account.create"
        | "crm.propose_contact"
        | "contact.create"
        | "crm.propose_site"
        | "site.create"
        | "crm.propose_lead"
        | "lead.create"
        | "crm.propose_task"
        | "task.create"
        | "crm.appointment_create"
        | "crm.propose_log_communication"
        | "communication.log"
        | "crm.draft_follow_up"
        | "jobs.propose_create"
        | "job.create"
        | "crm.lead_source_create"
        | "crm.site_contact_link"
        | "jobs.contact_link"
        | "jobs.team_link"
        | "search.rebuild"
        | "crm.stale_check"
        | "import.commit"
        | "company.create_additional"
        | "catalog.create"
        | "vendor.create"
        | "pricebook.create"
        | "pricebook.add_entry"
        | "labor_rate.create"
        | "assembly.create"
        | "assembly.add_component"
        | "estimate.create"
        | "estimate.add_section"
        | "estimate.add_line"
        | "estimate.update_line"
        | "estimate.draft_lines"
        | "estimate.set_parameter"
        | "estimate.add_option_group"
        | "estimate.propose_option_group"
        | "estimate.select_option"
        | "estimate.propose_markup"
        | "estimate.revise"
        | "estimate.propose_revision"
        | "estimate.approve"
        | "estimate.convert"
        | "estimates.propose_convert"
        | "estimate.save_template"
        | "estimate.from_template"
        | "estimate.import_lines"
        | "estimate.set_tax"
        | "tax_certificate.create"
        | "takeoff.add_document"
        | "takeoff.calibrate"
        | "takeoff.add_measurement"
        | "takeoff.propose_measurement"
        | "takeoff.update_measurement"
        | "takeoff.delete_measurement"
        | "documents.ensure_defaults"
        | "documents.folder_create"
        | "documents.add"
        | "documents.upload"
        | "documents.add_version"
        | "documents.replace_version"
        | "documents.lock_version"
        | "branding.update"
        | "templates.update"
        | "templates.update_branding"
        | "proposal.create_from_estimate"
        | "proposal.draft_from_estimate"
        | "proposal.update"
        | "proposal.draft_text"
        | "proposal.refresh_from_estimate"
        | "proposal.draft_revision"
        | "proposal.add_option"
        | "proposal.add_allowance"
        | "proposal.add_exclusion"
        | "proposal.set_milestones"
        | "proposal.select_option"
        | "proposal.send"
        | "proposal.mark_accepted"
        | "proposal.mark_declined"
        | "proposal.expire"
        | "proposal.propose_send"
        | "proposal.propose_mark_accepted"
        | "proposal.render_preview"
        | "proposal.export"
        | "contract.create_from_proposal"
        | "contract.draft_from_proposal"
        | "contract.clause_create"
        | "contract.include_clause"
        | "signature.request"
        | "signature.capture"
        | "signature.sign"
        | "signature.decline"
        | "signature.void"
        | "print.enqueue"
        | "print.run"
        | "execution.ensure_defaults"
        | "phase.create"
        | "phase.update"
        | "checklist.template_create"
        | "checklist.item_create"
        | "checklist.item_toggle"
        | "daily_log.create"
        | "daily_log.draft"
        | "daily_log.attach_photo"
        | "weather.lookup"
        | "change_order.create"
        | "change_order.propose"
        | "change_order.add_line"
        | "change_order.submit"
        | "change_order.approve"
        | "change_order.void"
        | "change_order.reject"
        | "change_order.generate_document"
        | "punch.create"
        | "punch_item.propose"
        | "punch.update"
        | "warranty.create"
        | "rfi.create"
        | "rfi.draft"
        | "rfi.answer"
        | "submittal.create"
        | "submittal.update"
        | "note.create"
        | "color.create"
        | "closeout.generate"
        | "resource.create"
        | "crew.create"
        | "crew.add_member"
        | "schedule.task_create"
        | "schedule.dependency_create"
        | "schedule.assign"
        | "schedule.propose_assignment"
        | "schedule.exception_create"
        | "schedule.save_baseline"
        | "schedule.export_ics"
        | "schedule.import_ics"
        | "notice.send"
        | "sub.create"
        | "sub.update"
        | "sub.rate_create"
        | "compliance.upsert"
        | "sub.propose_compliance_update"
        | "compliance.override"
        | "compliance.remind"
        | "work_order.create"
        | "work_order.draft"
        | "work_order.from_estimate"
        | "work_order.issue"
        | "work_order.export_pdf"
        | "bid.package_create"
        | "bid.invite"
        | "bid.submit"
        | "bid.award"
        | "lien.create"
        | "lien.batch_print"
        | "notice.preliminary_create"
        | "pay_app.create"
        | "pay_run.create"
        | "pay_run.draft"
        | "pay_run.approve"
        | "pay_run.mark_paid"
        | "pay_run.release"
        | "annotation.create"
        | "annotation.comment"
        | "annotation.resolve"
        | "annotation.reopen"
        | "photo.pair"
        | "annotation.export"
        | "events.scan"
        | "phase6.ensure_defaults"
        | "employee.create"
        | "overtime.upsert"
        | "prevailing.upsert"
        | "time.entry_create"
        | "time.propose_entries"
        | "time.submit"
        | "time.approve"
        | "time.unapprove"
        | "time.reject"
        | "time.certified_export"
        | "equipment.create"
        | "equipment.checkout"
        | "equipment.checkin"
        | "equipment.maintenance_create"
        | "po.create"
        | "po.draft"
        | "po.add_line"
        | "po.issue"
        | "po.from_estimate"
        | "receiving.create"
        | "po.match_receipt"
        | "bill.create"
        | "bill.draft"
        | "bill.add_line"
        | "bill.match"
        | "bill.approve"
        | "bill.attach"
        | "ocr.stage_receipt"
        | "expense.create"
        | "expense.approve"
        | "job_cost.forecast"
        | "job_cost.propose_forecast_adjustment"
        | "job_cost.snapshot"
        | "job_cost.export"
        | "job_cost.post_budget"
        | "invoice.create"
        | "billing.draft_invoice"
        | "invoice.add_line"
        | "invoice.post"
        | "invoice.void"
        | "invoice.pdf"
        | "payment.record"
        | "sov.create"
        | "sov.add_line"
        | "progress.create"
        | "billing.draft_progress_application"
        | "progress.approve"
        | "credit.create"
        | "billing.draft_credit_memo"
        | "retainage.release"
        | "reminder.generate"
        | "billing.milestone_draft"
        | "billing.deposit_realize"
        | "billing.tm_draft"
        | "billing.progress_draw"
        | "finance.recompute"
        | "events.scan_phase6"
        | "phase7.ensure_defaults"
        | "meta.entity_create"
        | "meta.entity_update"
        | "meta.field_create"
        | "meta.field_update"
        | "meta.field_archive"
        | "meta.field_reorder"
        | "meta.scan_invalid"
        | "custom.record_create"
        | "custom.propose_record"
        | "custom.builtin_values"
        | "workflow.create"
        | "workflow.add_state"
        | "workflow.add_transition"
        | "approval.decide"
        | "automation.create"
        | "automation.add_action"
        | "automation.run"
        | "automation.test"
        | "automation.tick"
        | "form.save"
        | "view.save"
        | "workspace.save"
        | "nav.save"
        | "formula.library_save"
        | "formula.lookup_save"
        | "formula.unit_save"
        | "rate_card.save"
        | "rate_card.snapshot"
        | "template.design_save"
        | "template.duplicate"
        | "template.export"
        | "template.import"
        | "template.render_roles"
        | "plugin.install"
        | "plugin.enable"
        | "plugin.disable"
        | "plugin.uninstall"
        | "plugin.run"
        | "webhook.subscribe"
        | "webhook.deliver"
        | "api_token.create"
        | "api.loopback_set"
        | "pack.install"
        | "pack.upgrade"
        | "pack.uninstall"
        | "pack.export"
        | "events.scan_phase7"
        | "comms.draft_email"
        | "comms.draft_sms"
        | "billing.propose_payment_reminder"
        | "comms.propose_file_to_job"
        | "accounting.propose_conflict_resolution" => Ok(Vec::new()),
        "schedule.task_move" | "schedule.propose_reschedule" => {
            let id = input
                .get("id")
                .or_else(|| input.get("task_id"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| CommandError::validation("id", "id is required"))?;
            Ok(vec![TargetRow {
                table: "schedule_tasks".into(),
                id: id.into(),
            }])
        }
        "takeoff.bind_area" => {
            let id = input
                .get("measurement_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CommandError::validation("measurement_id", "measurement_id is required"))?;
            Ok(vec![TargetRow {
                table: "takeoff_measurements".into(),
                id: id.into(),
            }])
        }
        "crm.update_account" | "crm.delete_account" | "account.delete" | "crm.restore_account" => {
            target(input, "accounts")
        }
        "crm.update_contact" | "crm.delete_contact" | "crm.restore_contact" => target(input, "contacts"),
        "crm.update_site" | "crm.delete_site" | "crm.restore_site" => target(input, "sites"),
        "crm.update_lead"
        | "crm.propose_stage_change"
        | "lead.stage_change"
        | "leads.propose_convert_to_job"
        | "lead.convert_to_job" => target(input, "leads"),
        "crm.complete_task" => target(input, "tasks"),
        "jobs.update" | "jobs.propose_status_change" | "job.status_change" | "jobs.delete" | "jobs.restore" => {
            target(input, "jobs")
        }
        "crm.propose_merge" | "crm.merge" => {
            let surviving = input
                .get("surviving_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CommandError::validation("surviving_id", "surviving_id is required"))?;
            let duplicate = input
                .get("duplicate_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CommandError::validation("duplicate_id", "duplicate_id is required"))?;
            Ok(vec![
                TargetRow {
                    table: "accounts".into(),
                    id: surviving.into(),
                },
                TargetRow {
                    table: "accounts".into(),
                    id: duplicate.into(),
                },
            ])
        }
        "import.rollback" => target(input, "import_batches"),
        "company.update" | "company.delete" => {
            let id = input
                .get("id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CommandError::validation("id", "id is required"))?;
            Ok(vec![TargetRow {
                table: "companies".into(),
                id: id.into(),
            }])
        }
        "estimate.propose_price" | "invoice.propose_price" => {
            let edit = price_edit(command, input)?;
            let mut rows = vec![TargetRow {
                table: table_for_command(command)?.into(),
                id: edit.id,
            }];
            if let (Some(table), Some(id)) = (edit.secondary_table, edit.secondary_id) {
                if table != "estimates" && table != "invoices" {
                    return Err(CommandError::validation(
                        "secondary_table",
                        "unsupported secondary table",
                    ));
                }
                rows.push(TargetRow { table, id });
            }
            Ok(rows)
        }
        other => Err(CommandError::validation("command", format!("cannot stage {other}"))),
    }
}

/// Stage a proposal without changing the target row.
pub fn stage_proposal(
    engine: &mut AppEngine<'_>,
    actor: &ActorContext,
    command: &str,
    input: &Value,
    preview: &Preview,
    risk: crate::RiskClass,
) -> Result<String, CommandError> {
    let targets = targets_for(command, input)?;
    if !create_like(command) && targets.is_empty() {
        return Err(CommandError::validation(
            "base_versions",
            "mutating proposal has no target row",
        ));
    }
    let proposal_id = new_id(engine);
    let mut uow = SqliteUnitOfWork::begin(engine.db.conn_mut(), actor.clone(), engine.clock)
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    let mut versions = Vec::new();
    for target in &targets {
        let (hlc, hash, version) = uow
            .row_version_stamp(&target.table, &target.id)
            .map_err(|e| CommandError::not_found(e.to_string()))?;
        versions.push(json!({
            "table": target.table,
            "row_id": target.id,
            "hlc_ts": hlc,
            "content_hash": hash,
            "row_version": version,
        }));
    }
    if !create_like(command) && versions.is_empty() {
        return Err(CommandError::validation(
            "base_versions_json",
            "non-create proposal requires base versions",
        ));
    }
    let now = uow.now_rfc3339();
    let hlc = uow.tick().map_err(|e| CommandError::conflict(e.to_string()))?;
    let amount = input.get("total_minor").and_then(|v| v.as_i64());
    if let Some(key) = &actor.idempotency_key {
        let outcome = crate::CommandOutcome {
            data: None,
            preview: Some(preview.clone()),
            proposal: Some(json!({"proposal_id": proposal_id, "status": "pending_approval"})),
        };
        let hash = ca_sync_protocol::content_hash(format!("{command}\n{input}").as_bytes());
        let result = serde_json::to_string(&outcome).map_err(|e| CommandError::conflict(e.to_string()))?;
        ca_storage_sqlite::store_idempotency(
            uow.tx(),
            &actor.company_id.to_canonical(),
            &actor.actor_id.to_canonical(),
            key,
            &hash,
            &result,
            &now,
        )
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    }
    insert_proposal(
        &uow,
        &proposal_id,
        &actor.company_id.to_canonical(),
        &actor.actor_id.to_canonical(),
        command,
        &input.to_string(),
        &serde_json::to_string(preview).unwrap_or_else(|_| "{}".into()),
        targets.first().map(|t| t.table.as_str()),
        targets.first().map(|t| t.id.as_str()),
        &Value::Array(versions).to_string(),
        amount,
        risk.as_str(),
        &actor.device_id.to_canonical(),
        &hlc.encode(),
        &now,
        &expires_at_from(&now, 14),
        &provenance_for(command, input),
        untrusted_for(command, input),
        reversible_for(command),
    )
    .map_err(|e| CommandError::conflict(e.to_string()))?;
    uow.commit_owned().map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(proposal_id)
}

fn new_id(engine: &AppEngine<'_>) -> String {
    let mut ids = ca_core_domain::SystemIdGen;
    ca_core_domain::IdGen::next_v7(&mut ids, engine.clock.now_ms()).to_canonical()
}

fn expires_at_from(now: &str, days: i64) -> String {
    // submitted_at is RFC 3339 UTC. Add `days` by parsing the date prefix when possible.
    if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(now) {
        return (parsed + chrono::Duration::days(days))
            .with_timezone(&chrono::Utc)
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    }
    now.to_string()
}

fn provenance_for(command: &str, input: &Value) -> String {
    let id = input.get("id").and_then(|v| v.as_str()).unwrap_or("");
    json!([{
        "kind": "record",
        "command": command,
        "id": id,
        "untrusted": true
    }])
    .to_string()
}

fn create_like(command: &str) -> bool {
    matches!(
        command,
        "company.create"
            | "crm.propose_account"
            | "account.create"
            | "crm.propose_contact"
            | "contact.create"
            | "crm.propose_site"
            | "site.create"
            | "crm.propose_lead"
            | "lead.create"
            | "crm.propose_task"
            | "task.create"
            | "crm.appointment_create"
            | "crm.propose_log_communication"
            | "communication.log"
            | "crm.draft_follow_up"
            | "jobs.propose_create"
            | "job.create"
            | "crm.lead_source_create"
            | "crm.site_contact_link"
            | "jobs.contact_link"
            | "jobs.team_link"
            | "search.rebuild"
            | "crm.stale_check"
            | "import.commit"
            | "company.create_additional"
            | "catalog.create"
            | "vendor.create"
            | "pricebook.create"
            | "estimate.create"
            | "takeoff.add_document"
            | "takeoff.propose_measurement"
            | "estimate.draft_lines"
            | "proposal.draft_from_estimate"
            | "proposal.create_from_estimate"
            | "contract.draft_from_proposal"
            | "documents.add"
            | "execution.ensure_defaults"
            | "phase.create"
            | "custom.propose_record"
            | "custom.record_create"
            | "checklist.template_create"
            | "checklist.item_create"
            | "daily_log.create"
            | "daily_log.draft"
            | "daily_log.attach_photo"
            | "change_order.create"
            | "change_order.propose"
            | "change_order.add_line"
            | "punch.create"
            | "punch_item.propose"
            | "warranty.create"
            | "rfi.create"
            | "rfi.draft"
            | "submittal.create"
            | "note.create"
            | "color.create"
            | "resource.create"
            | "crew.create"
            | "crew.add_member"
            | "schedule.task_create"
            | "schedule.dependency_create"
            | "schedule.assign"
            | "schedule.propose_assignment"
            | "comms.draft_email"
            | "comms.draft_sms"
            | "billing.propose_payment_reminder"
            | "comms.propose_file_to_job"
            | "accounting.propose_conflict_resolution"
            | "schedule.exception_create"
            | "schedule.save_baseline"
            | "schedule.import_ics"
            | "sub.create"
            | "sub.rate_create"
            | "compliance.upsert"
            | "sub.propose_compliance_update"
            | "work_order.create"
            | "work_order.draft"
            | "work_order.from_estimate"
            | "bid.package_create"
            | "bid.invite"
            | "bid.submit"
            | "lien.create"
            | "notice.preliminary_create"
            | "pay_app.create"
            | "pay_run.create"
            | "pay_run.draft"
            | "annotation.create"
            | "annotation.comment"
            | "photo.pair"
            | "phase6.ensure_defaults"
            | "employee.create"
            | "overtime.upsert"
            | "prevailing.upsert"
            | "time.entry_create"
            | "time.propose_entries"
            | "equipment.create"
            | "equipment.checkout"
            | "equipment.maintenance_create"
            | "po.create"
            | "po.draft"
            | "po.add_line"
            | "po.from_estimate"
            | "receiving.create"
            | "bill.create"
            | "bill.draft"
            | "bill.add_line"
            | "ocr.stage_receipt"
            | "expense.create"
            | "invoice.create"
            | "billing.draft_invoice"
            | "invoice.add_line"
            | "sov.create"
            | "sov.add_line"
            | "progress.create"
            | "billing.draft_progress_application"
            | "credit.create"
            | "billing.draft_credit_memo"
            | "reminder.generate"
            | "billing.milestone_draft"
            | "billing.deposit_realize"
            | "billing.tm_draft"
            | "billing.progress_draw"
            | "job_cost.snapshot"
            | "job_cost.forecast"
            | "job_cost.propose_forecast_adjustment"
    )
}

fn target(input: &Value, table: &str) -> Result<Vec<TargetRow>, CommandError> {
    let id = input
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| CommandError::validation("id", "id is required"))?;
    Ok(vec![TargetRow {
        table: table.into(),
        id: id.into(),
    }])
}

fn untrusted_for(command: &str, input: &Value) -> bool {
    let _ = (command, input);
    true
}

fn reversible_for(command: &str) -> bool {
    !command.contains("delete")
}

/// Human approval. Agents are refused.
pub fn approve_proposal(
    engine: &mut AppEngine<'_>,
    actor: &ActorContext,
    proposal_id: &str,
) -> Result<Value, CommandError> {
    decide(engine, actor, proposal_id, None, false)
}

/// Human rejection.
pub fn reject_proposal(
    engine: &mut AppEngine<'_>,
    actor: &ActorContext,
    proposal_id: &str,
    note: &str,
) -> Result<Value, CommandError> {
    if actor.actor_type != ActorType::Human {
        return Err(CommandError::forbidden("agents cannot reject proposals"));
    }
    let uow = SqliteUnitOfWork::begin(engine.db.conn_mut(), actor.clone(), engine.clock)
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    let row = load_proposal(uow.tx(), &actor.company_id.to_canonical(), proposal_id)
        .map_err(|e| CommandError::conflict(e.to_string()))?
        .ok_or_else(|| CommandError::not_found("proposal not found"))?;
    if row.status != "pending_approval" {
        return Err(CommandError::conflict("proposal is not pending"));
    }
    let risk = ca_storage_sqlite::proposal_risk(uow.tx(), proposal_id).ok().flatten();
    if matches!(
        risk.as_deref(),
        Some("money" | "destructive" | "outbound_message" | "permission")
    ) && note.trim().is_empty()
    {
        return Err(CommandError::validation(
            "note",
            "a note is required for this risk class",
        ));
    }
    let now = uow.now_rfc3339();
    mark_proposal(
        &uow,
        proposal_id,
        &actor.company_id.to_canonical(),
        "rejected",
        actor.actor_type.as_str(),
        &actor.actor_id.to_canonical(),
        Some(note),
        &now,
    )
    .map_err(|e| CommandError::conflict(e.to_string()))?;
    uow.commit_owned().map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(json!({"proposal_id": proposal_id, "status": "rejected"}))
}

/// Human edits the input, then applies.
pub fn edit_and_approve(
    engine: &mut AppEngine<'_>,
    actor: &ActorContext,
    proposal_id: &str,
    new_input: &Value,
) -> Result<Value, CommandError> {
    decide(engine, actor, proposal_id, Some(new_input), true)
}

fn decide(
    engine: &mut AppEngine<'_>,
    actor: &ActorContext,
    proposal_id: &str,
    edited: Option<&Value>,
    require_preview: bool,
) -> Result<Value, CommandError> {
    if actor.actor_type != ActorType::Human {
        return Err(CommandError::forbidden("agents cannot approve proposals"));
    }
    let company = actor.company_id.to_canonical();
    if require_preview {
        let preview_row = load_proposal(engine.db.conn(), &company, proposal_id)
            .map_err(|e| CommandError::conflict(e.to_string()))?
            .ok_or_else(|| CommandError::not_found("proposal not found"))?;
        let parsed: Value = serde_json::from_str(&preview_row.command_input_json).unwrap_or(Value::Null);
        let preview_input = edited.unwrap_or(&parsed);
        if targets_for(&preview_row.command_name, &parsed)? != targets_for(&preview_row.command_name, preview_input)? {
            return Err(CommandError::validation(
                "input",
                "edited approval must target the same rows",
            ));
        }
        let mut dry = actor.clone();
        dry.dry_run = true;
        crate::CommandBus::new().execute(engine, &dry, &preview_row.command_name, preview_input)?;
    }
    let mut uow = SqliteUnitOfWork::begin(engine.db.conn_mut(), actor.clone(), engine.clock)
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    let row = load_proposal(uow.tx(), &company, proposal_id)
        .map_err(|e| CommandError::conflict(e.to_string()))?
        .ok_or_else(|| CommandError::not_found("proposal not found"))?;
    if row.status != "pending_approval" {
        return Err(CommandError::conflict("proposal is not pending"));
    }
    let original: Value = serde_json::from_str(&row.command_input_json)
        .map_err(|e| CommandError::validation("command_input_json", e.to_string()))?;
    let owned_input = edited.cloned().unwrap_or(original.clone());
    let input = &owned_input;
    let original_targets = targets_for(&row.command_name, &original)?;
    let next_targets = targets_for(&row.command_name, input)?;
    if original_targets != next_targets {
        return Err(CommandError::validation(
            "input",
            "edited approval must target the same rows",
        ));
    }
    if !create_like(&row.command_name) && row.base_versions_json.trim() == "[]" {
        return Err(CommandError::conflict("proposal is missing base versions"));
    }
    if stale_on(&uow, &company, &row.base_versions_json)? {
        let now = uow.now_rfc3339();
        mark_proposal(
            &uow,
            proposal_id,
            &company,
            "superseded",
            actor.actor_type.as_str(),
            &actor.actor_id.to_canonical(),
            None,
            &now,
        )
        .map_err(|e| CommandError::conflict(e.to_string()))?;
        uow.commit_owned().map_err(|e| CommandError::conflict(e.to_string()))?;
        return Err(CommandError::conflict("proposal superseded"));
    }
    let now = uow.now_rfc3339();
    uow.set_approval_audit(proposal_id, &actor.actor_id.to_canonical(), &now);
    apply_in_uow(&mut uow, &row.command_name, input)?;
    mark_proposal(
        &uow,
        proposal_id,
        &company,
        "applied",
        actor.actor_type.as_str(),
        &actor.actor_id.to_canonical(),
        if edited.is_some() {
            Some("edited_by_human")
        } else {
            None
        },
        &now,
    )
    .map_err(|e| CommandError::conflict(e.to_string()))?;
    uow.emit_event(
        "agent_proposal.applied",
        "agent_proposals",
        proposal_id,
        &json!({"command": row.command_name}),
    )
    .map_err(|e| CommandError::conflict(e.to_string()))?;
    uow.commit_owned().map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(json!({"proposal_id": proposal_id, "status": "applied"}))
}

fn stale_on(uow: &SqliteUnitOfWork<'_>, company_id: &str, base_versions_json: &str) -> Result<bool, CommandError> {
    let versions: Vec<Value> = serde_json::from_str(base_versions_json)
        .map_err(|e| CommandError::validation("base_versions_json", e.to_string()))?;
    for item in versions {
        let table = item["table"].as_str().unwrap_or("");
        let row_id = item["row_id"].as_str().unwrap_or("");
        let base_hash = item["content_hash"].as_str().unwrap_or("");
        let base_hlc = item["hlc_ts"].as_str().unwrap_or("");
        let current_hash = ca_storage_sqlite::content_hash_row(uow.tx(), table, row_id)
            .map_err(|e| CommandError::conflict(e.to_string()))?;
        let current_hlc =
            row_hlc(uow.tx(), company_id, table, row_id).map_err(|e| CommandError::conflict(e.to_string()))?;
        if current_hash != base_hash || current_hlc != base_hlc {
            return Ok(true);
        }
    }
    Ok(false)
}
