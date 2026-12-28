//! Phase 5 job execution, scheduling, subcontractors, pay runs, and markup.

use std::collections::{BTreeMap, BTreeSet};

use ca_core_domain::{
    ActorType, CompanyTimeZone, ComplianceDoc, ComplianceRules, DEFAULT_1099_THRESHOLD_MINOR, EngineAssignment,
    EngineDep, EngineTask, STATUTORY_WAIVER_STATES, backup_withholding_minor, cascade, compliance_as_of, critical_path,
    detect_conflicts, detect_cycle, gate_blocks, is_1099_excluded_corp, is_overdue, parse_date, preliminary_deadline,
    retainage_minor, waiver_statute,
};
use ca_doc_engine::{CalEvent, CraftPdf, PdfReader, PdfWriter, export_ics, import_ics};
use ca_files::{decrypt_envelope, encrypt_envelope, last4};
use ca_storage_sqlite::{CompanyScope, SqliteUnitOfWork};
use chrono::{Duration, Utc};
use serde_json::{Map, Value, json};

use crate::bus::FieldChange;
use crate::{AppEngine, CommandError};

const WEATHER_PROVIDER: &str = "nws";
const WEATHER_TERMS: &str = "National Weather Service api.weather.gov; U.S. government work, public domain. Checked 2026-12-20. Offline or disabled uses manual entry.";
const IRS_1099_SOURCE: &str = "IRS Instructions for Forms 1099-MISC and 1099-NEC (Rev. December 2026) and Pub. 1099: 2026 threshold $2,000; FIRE retired; IRIS is the electronic intake system. Checked 2026-12-20.";

/// Apply a Phase 5 command.
pub fn apply(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "execution.ensure_defaults" => ensure_defaults(uow),
        "phase.create" => create_simple(uow, "job_phases", input, &["job_id", "name"]),
        "phase.update" => update_simple(uow, "job_phases", input),
        "checklist.template_create" => create_simple(uow, "checklist_templates", input, &["name"]),
        "checklist.item_create" => create_simple(uow, "job_checklist_items", input, &["job_id", "text"]),
        "checklist.item_toggle" => toggle_checklist(uow, input),
        "daily_log.create" | "daily_log.draft" => create_daily_log(uow, input),
        "daily_log.attach_photo" => attach_photo(uow, input),
        "weather.lookup" => weather_lookup_command(uow, input),
        "change_order.create" | "change_order.propose" => create_change_order(uow, input),
        "change_order.add_line" => add_co_line(uow, input),
        "change_order.submit" => set_status(uow, "change_orders", input, "pending_approval"),
        "change_order.approve" => approve_change_order(uow, input),
        "change_order.void" => void_change_order(uow, input),
        "change_order.reject" => set_status(uow, "change_orders", input, "rejected"),
        "change_order.generate_document" => generate_co_document(uow, input),
        "punch.create" | "punch_item.propose" => create_simple(uow, "punch_items", input, &["job_id", "description"]),
        "punch.update" => update_simple(uow, "punch_items", input),
        "warranty.create" => create_warranty(uow, input),
        "rfi.create" | "rfi.draft" => create_numbered(
            uow,
            "rfis",
            "rfi",
            "rfi_number",
            input,
            &["job_id", "subject", "question"],
        ),
        "rfi.answer" => answer_rfi(uow, input),
        "submittal.create" => create_numbered(
            uow,
            "submittals",
            "submittal",
            "submittal_number",
            input,
            &["job_id", "description"],
        ),
        "submittal.update" => update_simple(uow, "submittals", input),
        "note.create" => create_simple(uow, "job_notes", input, &["job_id", "title"]),
        "color.create" => create_simple(uow, "color_schedules", input, &["job_id", "area", "color_name"]),
        "closeout.generate" => generate_closeout(uow, input),
        "resource.create" => create_simple(uow, "resources", input, &["name", "resource_kind"]),
        "crew.create" => create_simple(uow, "crews", input, &["name"]),
        "crew.add_member" => create_simple(uow, "crew_members", input, &["crew_id", "resource_id"]),
        "schedule.task_create" => create_task(uow, input),
        "schedule.task_move" | "schedule.propose_reschedule" => move_task(uow, input),
        "schedule.dependency_create" => create_dependency(uow, input),
        "schedule.assign" | "schedule.propose_assignment" => assign_resource(uow, input),
        "schedule.exception_create" => {
            create_simple(uow, "calendar_exceptions", input, &["exception_date", "exception_kind"])
        }
        "schedule.save_baseline" => save_baseline(uow, input),
        "schedule.export_ics" => export_schedule_ics(uow, input),
        "schedule.import_ics" => import_schedule_ics(uow, input),
        "notice.send" => send_notice(uow, input),
        "sub.create" => create_sub(uow, input),
        "sub.update" => update_sub(uow, input),
        "sub.rate_create" => create_simple(uow, "sub_rate_cards", input, &["subcontractor_id", "trade", "unit"]),
        "compliance.upsert" | "sub.propose_compliance_update" => upsert_compliance(uow, input),
        "compliance.override" => compliance_override(uow, input),
        "compliance.remind" => remind_compliance(uow, input),
        "work_order.create" | "work_order.draft" => create_work_order(uow, input),
        "work_order.from_estimate" => work_order_from_estimate(uow, input),
        "work_order.issue" => issue_work_order(uow, input),
        "work_order.export_pdf" => export_work_order_pdf(uow, input),
        "bid.package_create" => create_simple(uow, "bid_packages", input, &["job_id", "trade", "name"]),
        "bid.invite" => create_simple(uow, "bid_invitations", input, &["package_id", "subcontractor_id"]),
        "bid.submit" => create_simple(uow, "sub_bids", input, &["bid_package_id", "subcontractor_id"]),
        "bid.award" => award_bid(uow, input),
        "lien.create" => create_lien(uow, input),
        "lien.batch_print" => batch_print_liens(uow, input),
        "notice.preliminary_create" => create_preliminary(uow, input),
        "pay_app.create" => create_pay_app(uow, input),
        "pay_run.create" | "pay_run.draft" => create_pay_run(uow, input),
        "pay_run.approve" => approve_pay_run(uow, input),
        "pay_run.mark_paid" => mark_pay_run_paid(uow, input),
        "pay_run.release" => mark_pay_run_paid(uow, input),
        "annotation.create" => create_annotation(uow, input),
        "annotation.comment" => create_simple(uow, "annotation_comments", input, &["annotation_id", "body"]),
        "annotation.resolve" => resolve_annotation(uow, input, "resolved"),
        "annotation.reopen" => resolve_annotation(uow, input, "open"),
        "photo.pair" => create_simple(
            uow,
            "photo_pairs",
            input,
            &["job_id", "before_attachment_id", "after_attachment_id"],
        ),
        "annotation.export" => export_annotations(uow, input),
        "events.scan" => scan_events(uow, input),
        other => crate::phase6::apply(uow, other, input),
    }
}

/// Phase 5 queries.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let scope = CompanyScope::new(actor.company_id.to_canonical()).map_err(conflict)?;
    let conn = engine.db.conn();
    match name {
        "jobs.get_execution_status" => execution_status(conn, &scope, input),
        "daily_logs.list" => list_job(conn, &scope, "daily_logs", input, "log_date"),
        "change_orders.list" => list_job(conn, &scope, "change_orders", input, "co_number"),
        "schedule.get" => schedule_get(conn, &scope, input),
        "schedule.list_conflicts" => Ok(json!(compute_conflicts(conn, &scope)?)),
        "subs.list" => list_subs(conn, &scope, actor, input),
        "subs.get" => get_sub(conn, &scope, actor, input),
        "subs.get_compliance" => get_compliance(conn, &scope, input),
        "work_orders.list" => list_named(conn, &scope, "work_orders", "wo_number"),
        "bids.compare" => bids_compare(conn, &scope, input),
        "pay_runs.get" => pay_run_get(conn, &scope, input),
        "pay_runs.list" => list_named(conn, &scope, "sub_pay_runs", "run_number"),
        "phases.list" => list_job(conn, &scope, "job_phases", input, "sort_order"),
        "checklists.list" => list_job(conn, &scope, "job_checklist_items", input, "sort_order"),
        "punch.list" => list_job(conn, &scope, "punch_items", input, "due_date"),
        "rfis.list" => list_job(conn, &scope, "rfis", input, "rfi_number"),
        "submittals.list" => list_job(conn, &scope, "submittals", input, "submittal_number"),
        "notes.list" => list_job(conn, &scope, "job_notes", input, "title"),
        "colors.list" => list_job(conn, &scope, "color_schedules", input, "area"),
        "warranty.list" => list_job(conn, &scope, "warranty_tickets", input, "reported_at"),
        "resources.list" => list_named(conn, &scope, "resources", "name"),
        "crews.list" => list_named(conn, &scope, "crews", "name"),
        "schedule.tasks" => list_named(conn, &scope, "schedule_tasks", "start_date"),
        "schedule.dispatch" => dispatch_board(conn, &scope, input),
        "schedule.calendar" => calendar_month(conn, &scope, input),
        "schedule.heatmap" => heatmap(conn, &scope, input),
        "schedule.notices" => list_named(conn, &scope, "shift_notices", "draft_text"),
        "schedule.overlays" => list_named(conn, &scope, "ical_overlays", "start_date"),
        "compliance.reminders" => compliance_reminders(conn, &scope, input),
        "lien.list" => list_named(conn, &scope, "lien_waivers", "through_date"),
        "notices.list" => list_named(conn, &scope, "preliminary_notices", "deadline_on"),
        "annotations.list" => list_named(conn, &scope, "annotations", "page_index"),
        "photo_pairs.list" => list_named(conn, &scope, "photo_pairs", "label"),
        "form1099.report" => form_1099(conn, &scope, input),
        "dashboard.phase5" => dashboard_phase5(conn, &scope, input),
        "change_order.dry_run" => change_order_preview(conn, &scope, input),
        "weather.provider" => Ok(json!({"provider": WEATHER_PROVIDER, "terms": WEATHER_TERMS, "enabled": false})),
        "documents.history" => document_history(conn, &scope, input),
        "rates.list" => list_named(conn, &scope, "sub_rate_cards", "trade"),
        "compliance.list" => list_named(conn, &scope, "compliance_documents", "doc_kind"),
        "bids.list" => list_named(conn, &scope, "sub_bids", "amount_minor"),
        "packages.list" => list_named(conn, &scope, "bid_packages", "name"),
        other => crate::phase6::run_query(engine, actor, other, input),
    }
}

/// Preview totals for Review Queue.
pub fn preview_totals_in_uow(uow: &SqliteUnitOfWork<'_>, input: &Value) -> Value {
    if let Some(id) = input.get("id").and_then(|v| v.as_str())
        && let Ok(co) = load(uow, "change_orders", id)
    {
        return co_impact(uow, &co);
    }
    if input.get("title").is_some() && input.get("job_id").is_some() && input.get("co_kind").is_some() {
        return json!({
            "price_impact_minor": input.get("price_impact_minor").cloned().unwrap_or(json!(0)),
            "cost_impact_minor": input.get("cost_impact_minor").cloned().unwrap_or(json!(0)),
            "schedule_impact_days": input.get("schedule_impact_days").cloned().unwrap_or(json!(0)),
            "preview_text": format!(
                "Change order impact price {} cost {} schedule {} days",
                money(input.get("price_impact_minor").and_then(|v| v.as_i64()).unwrap_or(0)),
                money(input.get("cost_impact_minor").and_then(|v| v.as_i64()).unwrap_or(0)),
                input.get("schedule_impact_days").and_then(|v| v.as_i64()).unwrap_or(0)
            )
        });
    }
    if let Some(id) = input
        .get("id")
        .or_else(|| input.get("task_id"))
        .and_then(|v| v.as_str())
        && let Ok(task) = load(uow, "schedule_tasks", id)
    {
        let start = input
            .get("start_date")
            .and_then(|v| v.as_str())
            .unwrap_or(task["start_date"].as_str().unwrap_or(""));
        return json!({
            "before_start": task["start_date"],
            "after_start": start,
            "preview_text": format!(
                "Reschedule {} to {}",
                task["name"].as_str().unwrap_or("task"),
                start
            )
        });
    }
    json!({})
}

fn ensure_defaults(uow: &mut SqliteUnitOfWork<'_>) -> Result<Vec<FieldChange>, CommandError> {
    if list_uow(uow, "company_phase5_settings")?.is_empty() {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("weather_provider".into(), json!("off"));
        fields.insert("weather_terms".into(), json!(WEATHER_TERMS));
        insert_row(uow, "company_phase5_settings", &id, fields)?;
    }
    if list_uow(uow, "checklist_templates")?.is_empty() {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("name".into(), json!("Closeout"));
        insert_row(uow, "checklist_templates", &id, fields)?;
        let item = new_id(uow);
        let mut row = Map::new();
        row.insert("template_id".into(), json!(id));
        row.insert("text".into(), json!("Final walkthrough complete"));
        row.insert("sort_order".into(), json!(1));
        insert_row(uow, "checklist_template_items", &item, row)?;
    }
    Ok(vec![change(
        "company_phase5_settings",
        "seed",
        "weather_provider",
        None,
        Some("off"),
    )])
}

fn create_daily_log(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let log_date = req(input, "log_date")?;
    let author = opt(input, "author_user_id")
        .map(str::to_string)
        .unwrap_or_else(|| uow.actor().actor_id.to_canonical());
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert("job_id".into(), json!(job_id));
    fields.insert("log_date".into(), json!(log_date));
    fields.insert("author_user_id".into(), json!(author));
    if !fields.contains_key("work_completed") {
        fields.insert("work_completed".into(), json!(""));
    }
    if let Some(weather) = try_weather(input) {
        if !fields.contains_key("weather_summary") {
            fields.insert("weather_summary".into(), json!(weather.0));
        }
        fields.insert("weather_provider".into(), json!(WEATHER_PROVIDER));
    }
    insert_row(uow, "daily_logs", &id, fields)?;
    Ok(vec![change("daily_logs", &id, "log_date", None, Some(log_date))])
}

fn try_weather(input: &Value) -> Option<(String, String, String, String)> {
    if let Some(fixture) = input.get("weather_fixture") {
        return Some((
            fixture["summary"].as_str().unwrap_or("Clear").into(),
            fixture["high"].as_str().unwrap_or("").into(),
            fixture["low"].as_str().unwrap_or("").into(),
            fixture["precip"].as_str().unwrap_or("").into(),
        ));
    }
    None
}

fn weather_lookup_command(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let _ = uow;
    let _ = lookup_weather(input);
    Ok(vec![change(
        "daily_logs",
        "weather",
        "weather_summary",
        None,
        Some("lookup"),
    )])
}

fn lookup_weather(input: &Value) -> Value {
    if let Some(fixture) = input.get("weather_fixture") {
        return fixture.clone();
    }
    let enabled = input.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
    if !enabled {
        return json!({"ok": false, "manual": true, "provider": "off", "terms": WEATHER_TERMS});
    }
    let lat = input.get("latitude").and_then(|v| v.as_str()).unwrap_or("");
    let lon = input.get("longitude").and_then(|v| v.as_str()).unwrap_or("");
    if lat.is_empty() || lon.is_empty() {
        return json!({"ok": false, "manual": true, "provider": WEATHER_PROVIDER, "terms": WEATHER_TERMS});
    }
    let url = format!("https://api.weather.gov/points/{lat},{lon}");
    let output = std::process::Command::new("curl")
        .args(["-fsS", "-m", "4", "-A", "contractor-app (local)", &url])
        .output();
    match output {
        Ok(out) if out.status.success() => {
            json!({"ok": true, "manual": false, "provider": WEATHER_PROVIDER, "terms": WEATHER_TERMS, "summary": "Forecast available"})
        }
        _ => json!({"ok": false, "manual": true, "provider": WEATHER_PROVIDER, "terms": WEATHER_TERMS}),
    }
}

fn attach_photo(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let log_id = req(input, "daily_log_id")?;
    let log = load(uow, "daily_logs", log_id)?;
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("daily_log_id".into(), json!(log_id));
    fields.insert("job_id".into(), log["job_id"].clone());
    fields.insert(
        "blob_sha256".into(),
        json!(opt(input, "blob_sha256").unwrap_or("photo")),
    );
    put_opt(&mut fields, input, "phase_id");
    fields.insert("caption".into(), json!(opt(input, "caption").unwrap_or("")));
    fields.insert(
        "file_name".into(),
        json!(opt(input, "file_name").unwrap_or("photo.png")),
    );
    insert_row(uow, "daily_log_photos", &id, fields)?;
    Ok(vec![change("daily_log_photos", &id, "caption", None, Some("photo"))])
}

fn toggle_checklist(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let row = load(uow, "job_checklist_items", id)?;
    let done = row["is_done"].as_i64().unwrap_or(0) == 0;
    let mut fields = Map::new();
    fields.insert("is_done".into(), json!(if done { 1 } else { 0 }));
    if done {
        fields.insert("done_by".into(), json!(uow.actor().actor_id.to_canonical()));
        fields.insert("done_at".into(), json!(uow.now_rfc3339()));
    }
    uow.update_synced("job_checklist_items", id, &fields)
        .map_err(conflict)?;
    Ok(vec![change(
        "job_checklist_items",
        id,
        "is_done",
        None,
        Some(if done { "1" } else { "0" }),
    )])
}

fn create_change_order(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let id = id_or_new(uow, input);
    let number = if let Some(existing) = opt(input, "co_number") {
        existing.to_string()
    } else {
        ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "change_order")
            .map_err(conflict)?
    };
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert("job_id".into(), json!(job_id));
    fields.insert("co_number".into(), json!(number.clone()));
    fields.insert("co_kind".into(), json!(opt(input, "co_kind").unwrap_or("client")));
    fields.insert("status".into(), json!("draft"));
    fields.insert("title".into(), json!(opt(input, "title").unwrap_or("Change order")));
    insert_row(uow, "change_orders", &id, fields)?;
    if uow.actor().actor_type == ActorType::Agent {
        emit(uow, "change_order.simulated", "change_orders", &id)?;
    }
    Ok(vec![change("change_orders", &id, "co_number", None, Some(&number))])
}

fn add_co_line(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let co_id = req(input, "change_order_id")?;
    let id = new_id(uow);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert("change_order_id".into(), json!(co_id));
    fields.insert("description".into(), json!(opt(input, "description").unwrap_or("Line")));
    insert_row(uow, "change_order_lines", &id, fields)?;
    recompute_co(uow, co_id)?;
    Ok(vec![change(
        "change_order_lines",
        &id,
        "description",
        None,
        Some("Line"),
    )])
}

fn recompute_co(uow: &mut SqliteUnitOfWork<'_>, co_id: &str) -> Result<(), CommandError> {
    let lines = rows_eq(uow, "change_order_lines", "change_order_id", co_id)?;
    let mut cost = 0i64;
    let mut price = 0i64;
    for line in lines {
        let qty: f64 = line["quantity"].as_str().unwrap_or("1").parse().unwrap_or(1.0);
        cost += (qty * line["unit_cost_minor"].as_i64().unwrap_or(0) as f64).round() as i64;
        price += (qty * line["unit_price_minor"].as_i64().unwrap_or(0) as f64).round() as i64;
    }
    let mut fields = Map::new();
    fields.insert("cost_impact_minor".into(), json!(cost));
    fields.insert("price_impact_minor".into(), json!(price));
    uow.update_synced("change_orders", co_id, &fields).map_err(conflict)?;
    Ok(())
}

fn approve_change_order(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let co = load(uow, "change_orders", id)?;
    apply_co_effects(uow, &co, 1)?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("approved"));
    fields.insert("approved_at".into(), json!(uow.now_rfc3339()));
    uow.update_synced("change_orders", id, &fields).map_err(conflict)?;
    crate::phase6::post_change_order(uow, &load(uow, "change_orders", id)?, 1)?;
    emit(uow, "change_order.approved", "change_orders", id)?;
    Ok(vec![change(
        "change_orders",
        id,
        "status",
        Some("draft"),
        Some("approved"),
    )])
}

fn void_change_order(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let co = load(uow, "change_orders", id)?;
    if co["status"] == "approved" {
        apply_co_effects(uow, &co, -1)?;
        set_status(uow, "change_orders", input, "void")?;
        crate::phase6::post_change_order(uow, &co, -1)?;
        return Ok(vec![change(
            "change_orders",
            id,
            "status",
            Some("approved"),
            Some("void"),
        )]);
    }
    set_status(uow, "change_orders", input, "void")
}

fn apply_co_effects(uow: &mut SqliteUnitOfWork<'_>, co: &Value, sign: i64) -> Result<(), CommandError> {
    let job_id = co["job_id"].as_str().unwrap_or("");
    let job = load(uow, "jobs", job_id)?;
    let kind = co["co_kind"].as_str().unwrap_or("client");
    if kind == "client" {
        let original = job["original_contract_value_minor"]
            .as_i64()
            .unwrap_or(job["contract_value_minor"].as_i64().unwrap_or(0));
        if job["original_contract_value_minor"].is_null() {
            let mut fields = Map::new();
            fields.insert("original_contract_value_minor".into(), json!(original));
            uow.update_synced("jobs", job_id, &fields).map_err(conflict)?;
        }
        let next =
            job["contract_value_minor"].as_i64().unwrap_or(0) + sign * co["price_impact_minor"].as_i64().unwrap_or(0);
        let mut fields = Map::new();
        fields.insert("contract_value_minor".into(), json!(next));
        uow.update_synced("jobs", job_id, &fields).map_err(conflict)?;
        if sign > 0 && co["price_impact_minor"].as_i64().unwrap_or(0) > 0 {
            add_co_milestone(uow, job_id, co)?;
        }
    }
    let lines = rows_eq(
        uow,
        "change_order_lines",
        "change_order_id",
        co["id"].as_str().unwrap_or(""),
    )?;
    for line in lines {
        apply_budget_delta(uow, job_id, line["cost_code_id"].as_str(), sign * line_cost(&line))?;
    }
    if co["shift_schedule"].as_i64().unwrap_or(0) == 1 || co["shift_schedule"] == true {
        let days = sign * co["schedule_impact_days"].as_i64().unwrap_or(0);
        shift_phases(uow, job_id, days)?;
    }
    Ok(())
}

fn line_cost(line: &Value) -> i64 {
    let qty: f64 = line["quantity"].as_str().unwrap_or("1").parse().unwrap_or(1.0);
    (qty * line["unit_cost_minor"].as_i64().unwrap_or(0) as f64).round() as i64
}

fn apply_budget_delta(
    uow: &mut SqliteUnitOfWork<'_>,
    job_id: &str,
    cost_code_id: Option<&str>,
    delta: i64,
) -> Result<(), CommandError> {
    let budgets = rows_eq(uow, "job_budgets", "job_id", job_id)?;
    if let Some(budget) = budgets
        .iter()
        .find(|row| row["cost_code_id"].as_str() == cost_code_id)
        .or(budgets.first())
    {
        let id = budget["id"].as_str().unwrap_or("");
        let mut fields = Map::new();
        fields.insert(
            "revised_budget_cost_minor".into(),
            json!(budget["original_budget_cost_minor"].as_i64().unwrap_or(0) + delta),
        );
        uow.update_synced("job_budgets", id, &fields).map_err(conflict)?;
    }
    Ok(())
}

fn add_co_milestone(uow: &mut SqliteUnitOfWork<'_>, job_id: &str, co: &Value) -> Result<(), CommandError> {
    let schedules = list_uow(uow, "payment_schedules")?;
    let Some(schedule) = schedules.iter().find(|row| {
        rows_eq(
            uow,
            "payment_milestones",
            "schedule_id",
            row["id"].as_str().unwrap_or(""),
        )
        .ok()
        .into_iter()
        .flatten()
        .any(|m| m["contract_id"].as_str().is_some() || m["proposal_id"].as_str().is_some())
    }) else {
        let _ = job_id;
        return Ok(());
    };
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("schedule_id".into(), schedule["id"].clone());
    fields.insert(
        "name".into(),
        json!(format!("Change order {}", co["co_number"].as_str().unwrap_or(""))),
    );
    fields.insert("sequence".into(), json!(99));
    fields.insert("amount_kind".into(), json!("fixed"));
    fields.insert("amount_minor".into(), co["price_impact_minor"].clone());
    fields.insert("trigger".into(), json!("on_completion"));
    insert_row(uow, "payment_milestones", &id, fields)?;
    Ok(())
}

fn shift_phases(uow: &mut SqliteUnitOfWork<'_>, job_id: &str, days: i64) -> Result<(), CommandError> {
    if days == 0 {
        return Ok(());
    }
    for phase in rows_eq(uow, "job_phases", "job_id", job_id)? {
        let mut fields = Map::new();
        if let Some(start) = phase["planned_start"].as_str().and_then(parse_date) {
            fields.insert(
                "planned_start".into(),
                json!((start + Duration::days(days)).to_string()),
            );
        }
        if let Some(end) = phase["planned_end"].as_str().and_then(parse_date) {
            fields.insert("planned_end".into(), json!((end + Duration::days(days)).to_string()));
        }
        if !fields.is_empty() {
            uow.update_synced("job_phases", phase["id"].as_str().unwrap_or(""), &fields)
                .map_err(conflict)?;
        }
    }
    for task in rows_eq(uow, "schedule_tasks", "job_id", job_id)? {
        let mut fields = Map::new();
        if let Some(start) = task["start_date"].as_str().and_then(parse_date) {
            fields.insert("start_date".into(), json!((start + Duration::days(days)).to_string()));
        }
        if let Some(end) = task["end_date"].as_str().and_then(parse_date) {
            fields.insert("end_date".into(), json!((end + Duration::days(days)).to_string()));
        }
        uow.update_synced("schedule_tasks", task["id"].as_str().unwrap_or(""), &fields)
            .map_err(conflict)?;
    }
    Ok(())
}

fn generate_co_document(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let co = load(uow, "change_orders", id)?;
    let pdf = CraftPdf
        .write_lines(
            "Change order",
            &[
                format!("Change order {}", co["co_number"].as_str().unwrap_or("")),
                co["title"].as_str().unwrap_or("").into(),
                format!("Price impact {}", money(co["price_impact_minor"].as_i64().unwrap_or(0))),
            ],
        )
        .map_err(conflict)?;
    let _ = pdf;
    Ok(vec![change(
        "change_orders",
        id,
        "proposal_document_id",
        None,
        Some("generated"),
    )])
}

fn create_warranty(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let mut input = input.clone();
    if input.get("reported_at").is_none() {
        input["reported_at"] = json!(uow.now_rfc3339());
    }
    create_simple(
        uow,
        "warranty_tickets",
        &input,
        &["job_id", "description", "reported_at"],
    )
}

fn answer_rfi(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("answer".into(), json!(req(input, "answer")?));
    fields.insert("answered_at".into(), json!(uow.now_rfc3339()));
    fields.insert("status".into(), json!("answered"));
    uow.update_synced("rfis", id, &fields).map_err(conflict)?;
    Ok(vec![change("rfis", id, "status", None, Some("answered"))])
}

fn generate_closeout(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let job = load(uow, "jobs", job_id)?;
    let mut lines = vec![
        "Table of contents".into(),
        "1. Contract".into(),
        "2. Approved change orders".into(),
        "3. Punch sign-off".into(),
        "4. Warranties".into(),
        "5. Key photos".into(),
        format!("Job {}", job["name"].as_str().unwrap_or("")),
    ];
    for co in rows_eq(uow, "change_orders", "job_id", job_id)? {
        if co["status"] == "approved" {
            lines.push(format!("Approved {}", co["co_number"].as_str().unwrap_or("")));
        }
    }
    let pdf = CraftPdf.write_lines("Closeout packet", &lines).map_err(conflict)?;
    let text = CraftPdf.extract_text(&pdf).unwrap_or_else(|_| lines.join("\n"));
    let _ = text;
    Ok(vec![change("jobs", job_id, "name", None, Some("closeout"))])
}

fn create_task(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let start = req(input, "start_date")?;
    let duration = input.get("duration_days").and_then(|v| v.as_i64()).unwrap_or(1);
    let start_d = parse_date(start).ok_or_else(|| CommandError::validation("start_date", "invalid date"))?;
    let holidays = holidays(uow)?;
    let end = ca_core_domain::end_from_duration(
        start_d,
        duration,
        input.get("is_milestone").and_then(|v| v.as_i64()) == Some(1),
        &holidays,
    );
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert("start_date".into(), json!(start));
    fields.insert("end_date".into(), json!(end.to_string()));
    fields.insert("duration_days".into(), json!(duration));
    fields.insert("name".into(), json!(opt(input, "name").unwrap_or("Task")));
    insert_row(uow, "schedule_tasks", &id, fields)?;
    Ok(vec![change("schedule_tasks", &id, "name", None, Some("Task"))])
}

fn move_task(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id").or_else(|_| req(input, "task_id"))?;
    let task = load(uow, "schedule_tasks", id)?;
    let start = req(input, "start_date")?;
    let start_d = parse_date(start).ok_or_else(|| CommandError::validation("start_date", "invalid date"))?;
    let holidays = holidays(uow)?;
    let duration = input
        .get("duration_days")
        .and_then(|v| v.as_i64())
        .unwrap_or(task["duration_days"].as_i64().unwrap_or(1));
    let end = ca_core_domain::end_from_duration(start_d, duration, task["is_milestone"].as_i64() == Some(1), &holidays);
    let mut fields = Map::new();
    fields.insert("start_date".into(), json!(start_d.to_string()));
    fields.insert("end_date".into(), json!(end.to_string()));
    fields.insert("duration_days".into(), json!(duration));
    uow.update_synced("schedule_tasks", id, &fields).map_err(conflict)?;
    cascade_job(uow, task["job_id"].as_str().unwrap_or(""))?;
    emit(uow, "schedule.task_moved", "schedule_tasks", id)?;
    create_shift_notices(uow, id)?;
    let conflicts = compute_conflicts_uow(uow)?;
    if !conflicts.is_empty() {
        emit(uow, "schedule.conflict_detected", "schedule_tasks", id)?;
    }
    Ok(vec![change(
        "schedule_tasks",
        id,
        "start_date",
        task["start_date"].as_str(),
        Some(start),
    )])
}

fn cascade_job(uow: &mut SqliteUnitOfWork<'_>, job_id: &str) -> Result<(), CommandError> {
    let holidays = holidays(uow)?;
    let tasks = engine_tasks(&rows_eq(uow, "schedule_tasks", "job_id", job_id)?);
    let deps = engine_deps(&list_uow(uow, "schedule_dependencies")?);
    let updated = cascade(&tasks, &deps, &holidays).map_err(|e| CommandError::validation("schedule", e.to_string()))?;
    for task in updated {
        let mut fields = Map::new();
        fields.insert("start_date".into(), json!(task.start.to_string()));
        fields.insert("end_date".into(), json!(task.end.to_string()));
        uow.update_synced("schedule_tasks", &task.id, &fields)
            .map_err(conflict)?;
    }
    Ok(())
}

fn create_dependency(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let mut tasks = list_uow(uow, "schedule_tasks")?;
    let mut deps = engine_deps(&list_uow(uow, "schedule_dependencies")?);
    deps.push(EngineDep {
        predecessor: req(input, "predecessor_task_id")?.into(),
        successor: req(input, "successor_task_id")?.into(),
        dep_type: opt(input, "dep_type").unwrap_or("FS").into(),
        lag_days: input.get("lag_days").and_then(|v| v.as_i64()).unwrap_or(0),
    });
    let ids: Vec<String> = tasks
        .drain(..)
        .filter_map(|t| t["id"].as_str().map(str::to_string))
        .collect();
    detect_cycle(&ids, &deps).map_err(|e| CommandError::validation("dependency", e.to_string()))?;
    create_simple(
        uow,
        "schedule_dependencies",
        input,
        &["predecessor_task_id", "successor_task_id", "dep_type"],
    )
}

fn assign_resource(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let changes = create_simple(uow, "schedule_assignments", input, &["task_id", "resource_id"])?;
    let conflicts = compute_conflicts_uow(uow)?;
    if !conflicts.is_empty() {
        emit(uow, "schedule.conflict_detected", "schedule_assignments", "scan")?;
    }
    Ok(changes)
}

fn save_baseline(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(opt(input, "name").unwrap_or("Baseline")));
    fields.insert("saved_at".into(), json!(uow.now_rfc3339()));
    put_opt(&mut fields, input, "job_id");
    insert_row(uow, "schedule_baselines", &id, fields)?;
    for task in list_uow(uow, "schedule_tasks")? {
        let mut row = Map::new();
        row.insert("baseline_start".into(), task["start_date"].clone());
        row.insert("baseline_end".into(), task["end_date"].clone());
        uow.update_synced("schedule_tasks", task["id"].as_str().unwrap_or(""), &row)
            .map_err(conflict)?;
    }
    Ok(vec![change("schedule_baselines", &id, "name", None, Some("Baseline"))])
}

fn export_schedule_ics(uow: &mut SqliteUnitOfWork<'_>, _input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let events: Vec<CalEvent> = list_uow(uow, "schedule_tasks")?
        .into_iter()
        .map(|task| CalEvent {
            uid: task["id"].as_str().unwrap_or("").into(),
            summary: task["name"].as_str().unwrap_or("").into(),
            start: task["start_date"].as_str().unwrap_or("").into(),
            end: task["end_date"].as_str().unwrap_or("").into(),
        })
        .collect();
    let ics = export_ics(&events);
    Ok(vec![change("schedule_tasks", "ics", "name", None, Some(&ics))])
}

fn import_schedule_ics(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let text = req(input, "ics")?;
    let events = import_ics(text).map_err(conflict)?;
    for event in events {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert(
            "source_name".into(),
            json!(opt(input, "source_name").unwrap_or("import")),
        );
        fields.insert("uid".into(), json!(event.uid));
        fields.insert("summary".into(), json!(event.summary));
        fields.insert("start_date".into(), json!(event.start));
        fields.insert("end_date".into(), json!(event.end));
        insert_row(uow, "ical_overlays", &id, fields)?;
    }
    Ok(vec![change(
        "ical_overlays",
        "import",
        "summary",
        None,
        Some("imported"),
    )])
}

fn create_shift_notices(uow: &mut SqliteUnitOfWork<'_>, task_id: &str) -> Result<(), CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        // Agents never send; drafts are still listed for human review.
    }
    for assignment in rows_eq(uow, "schedule_assignments", "task_id", task_id)? {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("task_id".into(), json!(task_id));
        fields.insert("resource_id".into(), assignment["resource_id"].clone());
        fields.insert("channel".into(), json!("email"));
        fields.insert(
            "draft_text".into(),
            json!("Schedule changed. Please review the updated dates."),
        );
        fields.insert("status".into(), json!("draft"));
        insert_row(uow, "shift_notices", &id, fields)?;
    }
    Ok(())
}

fn send_notice(uow: &mut SqliteUnitOfWork<'_>, _input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    Err(CommandError::forbidden("notice sending is deferred to Phase 10"))
}

fn create_sub(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert(
        "business_name".into(),
        json!(opt(input, "business_name").unwrap_or("Subcontractor")),
    );
    if let Some(tin) = opt(input, "tax_id") {
        let secret = tin_secret(uow)?;
        let envelope = encrypt_envelope(&secret, tin).map_err(conflict)?;
        fields.insert("tax_id_envelope".into(), json!(envelope));
        fields.insert("tax_id_last4".into(), json!(last4(tin)));
        fields.remove("tax_id");
    }
    insert_row(uow, "subcontractors", &id, fields)?;
    Ok(vec![change(
        "subcontractors",
        &id,
        "business_name",
        None,
        Some("Subcontractor"),
    )])
}

fn update_sub(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    if let Some(tin) = opt(input, "tax_id") {
        let secret = tin_secret(uow)?;
        fields.insert(
            "tax_id_envelope".into(),
            json!(encrypt_envelope(&secret, tin).map_err(conflict)?),
        );
        fields.insert("tax_id_last4".into(), json!(last4(tin)));
        fields.remove("tax_id");
    }
    uow.update_synced("subcontractors", id, &fields).map_err(conflict)?;
    Ok(vec![change(
        "subcontractors",
        id,
        "business_name",
        None,
        Some("updated"),
    )])
}

fn tin_secret(uow: &SqliteUnitOfWork<'_>) -> Result<String, CommandError> {
    ca_storage_sqlite::ensure_install_id(uow.tx(), &uow.actor().device_id.to_canonical()).map_err(conflict)
}

fn upsert_compliance(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    create_simple(uow, "compliance_documents", input, &["subcontractor_id", "doc_kind"])
}

fn compliance_override(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let mut fields_input = input.clone();
    fields_input["authorized_by"] = json!(uow.actor().actor_id.to_canonical());
    create_simple(
        uow,
        "compliance_overrides",
        &fields_input,
        &[
            "subcontractor_id",
            "subject_table",
            "subject_id",
            "reason",
            "authorized_by",
        ],
    )
}

fn remind_compliance(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let _ = input;
    scan_events(uow, input)
}

fn create_work_order(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = id_or_new(uow, input);
    let number = ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "work_order")
        .map_err(conflict)?;
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert("wo_number".into(), json!(number.clone()));
    fields.insert("status".into(), json!("draft"));
    fields.insert("hide_client_pricing".into(), json!(1));
    insert_row(uow, "work_orders", &id, fields)?;
    Ok(vec![change("work_orders", &id, "wo_number", None, Some(&number))])
}

fn work_order_from_estimate(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let estimate_id = req(input, "estimate_id")?;
    let drafts = rows_eq(uow, "conversion_drafts", "estimate_id", estimate_id)?;
    let draft = drafts.iter().find(|row| row["draft_kind"] == "sub_work_order").cloned();
    let mut created = input.clone();
    created["source_estimate_id"] = json!(estimate_id);
    if let Some(draft) = draft {
        created["scope_text"] = draft["body_json"].clone();
    }
    create_work_order(uow, &created)
}

fn issue_work_order(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let wo = load(uow, "work_orders", id)?;
    let sub_id = wo["subcontractor_id"].as_str().unwrap_or("");
    let status = compliance_for_sub_uow(uow, sub_id)?;
    if gate_blocks(&status) {
        if let Some(reason) = opt(input, "compliance_override_reason") {
            let mut ov = Map::new();
            ov.insert("subcontractor_id".into(), json!(sub_id));
            ov.insert("subject_table".into(), json!("work_orders"));
            ov.insert("subject_id".into(), json!(id));
            ov.insert("reason".into(), json!(reason));
            ov.insert("authorized_by".into(), json!(uow.actor().actor_id.to_canonical()));
            insert_row(uow, "compliance_overrides", &new_id(uow), ov)?;
        } else {
            return Err(CommandError::forbidden(format!(
                "compliance gate blocked: {}",
                status.status
            )));
        }
    }
    let mut fields = Map::new();
    fields.insert("status".into(), json!("issued"));
    if let Some(reason) = opt(input, "compliance_override_reason") {
        fields.insert("compliance_override_reason".into(), json!(reason));
    }
    uow.update_synced("work_orders", id, &fields).map_err(conflict)?;
    crate::phase6::post_work_order_issued(uow, id)?;
    Ok(vec![change("work_orders", id, "status", Some("draft"), Some("issued"))])
}

fn export_work_order_pdf(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let wo = load(uow, "work_orders", id)?;
    let lines = rows_eq(uow, "work_order_lines", "work_order_id", id)?;
    let mut text = vec![
        format!("Work order {}", wo["wo_number"].as_str().unwrap_or("")),
        wo["scope_text"].as_str().unwrap_or("").into(),
        "Client prices are omitted from this subcontractor copy.".into(),
        format!("Amount {}", money(wo["amount_minor"].as_i64().unwrap_or(0))),
    ];
    for line in lines {
        text.push(format!(
            "{} {} {}",
            line["description"].as_str().unwrap_or(""),
            line["quantity"].as_str().unwrap_or(""),
            money(line["unit_cost_minor"].as_i64().unwrap_or(0))
        ));
    }
    let pdf = CraftPdf.write_lines("Work order", &text).map_err(conflict)?;
    let extracted = CraftPdf.extract_text(&pdf).unwrap_or_else(|_| text.join("\n"));
    Ok(vec![change("work_orders", id, "scope_text", None, Some(&extracted))])
}

fn award_bid(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let bid_id = req(input, "id")?;
    let bid = load(uow, "sub_bids", bid_id)?;
    let package = load(uow, "bid_packages", bid["bid_package_id"].as_str().unwrap_or(""))?;
    let mut fields = Map::new();
    fields.insert("is_selected".into(), json!(1));
    uow.update_synced("sub_bids", bid_id, &fields).map_err(conflict)?;
    let mut pkg = Map::new();
    pkg.insert("status".into(), json!("awarded"));
    uow.update_synced("bid_packages", package["id"].as_str().unwrap_or(""), &pkg)
        .map_err(conflict)?;
    create_work_order(
        uow,
        &json!({
            "job_id": package["job_id"],
            "subcontractor_id": bid["subcontractor_id"],
            "amount_minor": bid["amount_minor"],
            "scope_text": bid["inclusions"]
        }),
    )
}

fn create_lien(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let state = opt(input, "jurisdiction_state").unwrap_or("AZ");
    if !STATUTORY_WAIVER_STATES.iter().any(|s| s.eq_ignore_ascii_case(state)) {
        return Err(CommandError::validation(
            "jurisdiction_state",
            "statutory state required",
        ));
    }
    let statute = waiver_statute(state).unwrap();
    let mut created = input.clone();
    created["requires_notarization"] = json!(if statute.requires_notarization { 1 } else { 0 });
    created["jurisdiction_state"] = json!(state.to_ascii_uppercase());
    create_simple(
        uow,
        "lien_waivers",
        &created,
        &["job_id", "waiver_kind", "through_date"],
    )
}

fn batch_print_liens(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let mut lines = vec!["Lien waiver batch".into()];
    for waiver in rows_eq(uow, "lien_waivers", "job_id", job_id)? {
        let state = waiver["jurisdiction_state"].as_str().unwrap_or("AZ");
        let statute = waiver_statute(state);
        let kind = waiver["waiver_kind"].as_str().unwrap_or("");
        let citation = statute.as_ref().map(|s| s.citation).unwrap_or("");
        lines.push(format!(
            "{kind} {state} {citation} {}",
            money(waiver["amount_minor"].as_i64().unwrap_or(0))
        ));
        lines.push(statutory_waiver_text(state, kind, citation));
        if statute.map(|s| s.requires_notarization).unwrap_or(false) {
            lines.push("Notarization required".into());
        }
    }
    let _ = CraftPdf.write_lines("Lien waivers", &lines).map_err(conflict)?;
    Ok(vec![change("lien_waivers", job_id, "status", None, Some("printed"))])
}

fn create_preliminary(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job = load(uow, "jobs", req(input, "job_id")?)?;
    let state = opt(input, "jurisdiction_state").unwrap_or("AZ");
    let start = job["start_date"]
        .as_str()
        .and_then(parse_date)
        .unwrap_or_else(|| Utc::now().date_naive());
    let (kind, deadline) = preliminary_deadline(state, start).unwrap_or(("other".into(), start));
    let mut created = input.clone();
    created["notice_kind"] = json!(opt(input, "notice_kind").unwrap_or(&kind));
    created["deadline_on"] = json!(deadline.to_string());
    created["jurisdiction_state"] = json!(state);
    create_simple(
        uow,
        "preliminary_notices",
        &created,
        &["job_id", "notice_kind", "jurisdiction_state", "deadline_on"],
    )
}

fn create_pay_app(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let wo = load(uow, "work_orders", req(input, "work_order_id")?)?;
    let requested = input
        .get("amount_requested_minor")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let retainage = retainage_minor(requested, wo["retainage_pct"].as_i64().unwrap_or(1000));
    let mut created = input.clone();
    created["retainage_withheld_minor"] = json!(retainage);
    created["amount_approved_minor"] = json!(requested);
    create_simple(uow, "sub_pay_applications", &created, &["work_order_id", "period_end"])
}

fn create_pay_run(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = id_or_new(uow, input);
    let number = ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "pay_run")
        .map_err(conflict)?;
    let mut fields = Map::new();
    fields.insert("run_number".into(), json!(number.clone()));
    fields.insert("pay_date".into(), json!(opt(input, "pay_date").unwrap_or("2026-12-20")));
    fields.insert("status".into(), json!("draft"));
    insert_row(uow, "sub_pay_runs", &id, fields)?;
    let settings = list_uow(uow, "company_phase5_settings")?.into_iter().next();
    let waiver_required = settings
        .as_ref()
        .and_then(|s| s["lien_waiver_required"].as_i64())
        .unwrap_or(1)
        == 1;
    let mut payable = 0i64;
    let mut blocked = 0i64;
    for wo in list_uow(uow, "work_orders")? {
        if !matches!(
            wo["status"].as_str(),
            Some("issued" | "accepted" | "in_progress" | "complete")
        ) {
            continue;
        }
        let sub_id = wo["subcontractor_id"].as_str().unwrap_or("");
        let sub = load(uow, "subcontractors", sub_id)?;
        let status = compliance_for_sub_uow(uow, sub_id)?;
        let gross = wo["amount_minor"].as_i64().unwrap_or(0);
        let retainage = retainage_minor(gross, wo["retainage_pct"].as_i64().unwrap_or(1000));
        let backup_needed = sub["backup_withholding"].as_i64() == Some(1)
            || matches!(sub["tin_verification_status"].as_str(), Some("unverified" | "mismatch"));
        let backup = backup_withholding_minor(gross, backup_needed);
        let mut reason = None;
        if gate_blocks(&status) {
            reason = Some(format!("{} COI", status.status));
        } else if waiver_required {
            let waivers = rows_eq(uow, "lien_waivers", "job_id", wo["job_id"].as_str().unwrap_or(""))?;
            let has = waivers.iter().any(|w| {
                w["subcontractor_id"] == wo["subcontractor_id"]
                    && matches!(w["status"].as_str(), Some("received" | "signed"))
            });
            if !has {
                reason = Some("missing lien waiver".into());
            }
        }
        if backup_needed && reason.is_none() && sub["tin_verification_status"] == "mismatch" {
            reason = Some("backup withholding hold".into());
        }
        let net = if reason.is_some() {
            0
        } else {
            gross - retainage - backup
        };
        if reason.is_some() {
            blocked += gross;
            emit(uow, "sub_pay_run.blocked", "sub_pay_runs", &id)?;
        } else {
            payable += net;
        }
        let item = new_id(uow);
        let mut row = Map::new();
        row.insert("pay_run_id".into(), json!(id));
        row.insert("subcontractor_id".into(), json!(sub_id));
        row.insert("work_order_id".into(), wo["id"].clone());
        row.insert("gross_minor".into(), json!(gross));
        row.insert("retainage_minor".into(), json!(retainage));
        row.insert("backup_withholding_minor".into(), json!(backup));
        row.insert("net_minor".into(), json!(net));
        if let Some(reason) = reason {
            row.insert("blocked_reason".into(), json!(reason));
        }
        row.insert(
            "payment_method".into(),
            json!(opt(input, "payment_method").unwrap_or("check")),
        );
        insert_row(uow, "sub_pay_run_items", &item, row)?;
        if retainage > 0 {
            let led = new_id(uow);
            let mut led_row = Map::new();
            led_row.insert("job_id".into(), wo["job_id"].clone());
            led_row.insert("subcontractor_id".into(), json!(sub_id));
            led_row.insert("work_order_id".into(), wo["id"].clone());
            led_row.insert("entry_kind".into(), json!("withheld"));
            led_row.insert("party_kind".into(), json!("sub"));
            led_row.insert("amount_minor".into(), json!(retainage));
            led_row.insert(
                "occurred_on".into(),
                json!(opt(input, "pay_date").unwrap_or("2026-12-20")),
            );
            insert_row(uow, "retainage_ledger", &led, led_row)?;
        }
    }
    let mut totals = Map::new();
    totals.insert("payable_minor".into(), json!(payable));
    totals.insert("blocked_minor".into(), json!(blocked));
    totals.insert("total_minor".into(), json!(payable));
    uow.update_synced("sub_pay_runs", &id, &totals).map_err(conflict)?;
    Ok(vec![change("sub_pay_runs", &id, "run_number", None, Some(&number))])
}

fn approve_pay_run(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let changes = set_status(uow, "sub_pay_runs", input, "approved")?;
    crate::phase6::post_pay_run_approved(uow, req(input, "id")?)?;
    Ok(changes)
}

fn mark_pay_run_paid(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    set_status(uow, "sub_pay_runs", input, "paid")
}

fn create_annotation(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let mut created = input.clone();
    created["author_user_id"] = json!(uow.actor().actor_id.to_canonical());
    if created.get("geometry_json").is_none() {
        created["geometry_json"] = json!("{\"x\":10,\"y\":10}");
    }
    create_simple(
        uow,
        "annotations",
        &created,
        &["document_version_id", "kind", "author_user_id"],
    )
}

fn resolve_annotation(
    uow: &mut SqliteUnitOfWork<'_>,
    input: &Value,
    status: &str,
) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!(status));
    uow.update_synced("annotations", id, &fields).map_err(conflict)?;
    Ok(vec![change("annotations", id, "status", None, Some(status))])
}

fn export_annotations(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let version = req(input, "document_version_id")?;
    let anns = rows_eq(uow, "annotations", "document_version_id", version)?;
    let mut lines = vec!["Annotated sheet".into()];
    for ann in &anns {
        lines.push(format!(
            "{} {}",
            ann["kind"].as_str().unwrap_or(""),
            ann["text"].as_str().unwrap_or("")
        ));
    }
    let pdf = CraftPdf.write_lines("Annotated export", &lines).map_err(conflict)?;
    let extracted = CraftPdf.extract_text(&pdf).unwrap_or_else(|_| lines.join("\n"));
    Ok(vec![change("annotations", version, "text", None, Some(&extracted))])
}

fn scan_events(uow: &mut SqliteUnitOfWork<'_>, _input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let tz = CompanyTimeZone::parse(&uow.company_time_zone().map_err(conflict)?)
        .map_err(|e| CommandError::validation("time_zone", e.to_string()))?;
    let today = tz.local_date(Utc::now());
    for rfi in list_uow(uow, "rfis")? {
        if let Some(due) = rfi["due_date"].as_str().and_then(parse_date)
            && is_overdue(&tz, due, Utc::now())
            && rfi["status"] != "answered"
        {
            emit(uow, "rfi.overdue", "rfis", rfi["id"].as_str().unwrap_or(""))?;
        }
    }
    for punch in list_uow(uow, "punch_items")? {
        if let Some(due) = punch["due_date"].as_str().and_then(parse_date)
            && is_overdue(&tz, due, Utc::now())
            && punch["status"] != "closed"
        {
            emit(
                uow,
                "punch_item.overdue",
                "punch_items",
                punch["id"].as_str().unwrap_or(""),
            )?;
        }
    }
    for job in list_uow(uow, "jobs")? {
        if matches!(job["status"].as_str(), Some("in_progress" | "scheduled" | "contracted")) {
            let logs = rows_eq(uow, "daily_logs", "job_id", job["id"].as_str().unwrap_or(""))?;
            if !logs.iter().any(|log| log["log_date"] == today.to_string()) {
                emit(uow, "daily_log.missing", "jobs", job["id"].as_str().unwrap_or(""))?;
            }
        }
    }
    let settings = list_uow(uow, "company_phase5_settings")?.into_iter().next();
    let window = settings
        .as_ref()
        .and_then(|s| s["compliance_expiring_days"].as_i64())
        .unwrap_or(30);
    for doc in list_uow(uow, "compliance_documents")? {
        if let Some(expires) = doc["expires_on"].as_str().and_then(parse_date) {
            let days = (expires - today).num_days();
            if days < 0 {
                emit_once(uow, "coi.expired", doc["id"].as_str().unwrap_or(""), "expired")?;
            } else if days <= window {
                emit_once(
                    uow,
                    "coi.expiring",
                    doc["id"].as_str().unwrap_or(""),
                    &format!("{window}"),
                )?;
            }
        }
    }
    for wo in list_uow(uow, "work_orders")? {
        let waivers = rows_eq(uow, "lien_waivers", "job_id", wo["job_id"].as_str().unwrap_or(""))?;
        if waivers.is_empty() {
            emit(
                uow,
                "lien_waiver.missing",
                "work_orders",
                wo["id"].as_str().unwrap_or(""),
            )?;
        }
    }
    Ok(vec![change("domain_events", "scan", "event", None, Some("scanned"))])
}

fn emit_once(uow: &mut SqliteUnitOfWork<'_>, name: &str, subject: &str, window: &str) -> Result<(), CommandError> {
    let key = format!("{name}:{subject}:{window}");
    if ca_storage_sqlite::event_exists(
        uow.tx(),
        &uow.actor().company_id.to_canonical(),
        name,
        subject,
        &format!("%{window}%"),
    )
    .map_err(conflict)?
    {
        return Ok(());
    }
    uow.emit_event(
        name,
        "compliance_documents",
        subject,
        &json!({"window": window, "key": key}),
    )
    .map_err(conflict)?;
    Ok(())
}

fn execution_status(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let job_id = req(input, "job_id").or_else(|_| req(input, "id"))?;
    Ok(json!({
        "phases": list_eq_named(conn, scope, "job_phases", "job_id", job_id, "sort_order")?,
        "checklists": list_eq_named(conn, scope, "job_checklist_items", "job_id", job_id, "sort_order")?,
        "punch": list_eq_named(conn, scope, "punch_items", "job_id", job_id, "due_date")?,
        "rfis": list_eq_named(conn, scope, "rfis", "job_id", job_id, "rfi_number")?,
        "submittals": list_eq_named(conn, scope, "submittals", "job_id", job_id, "submittal_number")?,
        "untrusted_content": true
    }))
}

fn schedule_get(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let tasks = if let Some(job) = input.get("job_id").and_then(|v| v.as_str()) {
        list_eq_named(conn, scope, "schedule_tasks", "job_id", job, "start_date")?
    } else {
        named_rows(conn, scope, "schedule_tasks", "start_date")?
    };
    let deps = named_rows(conn, scope, "schedule_dependencies", "id")?;
    let assignments = named_rows(conn, scope, "schedule_assignments", "id")?;
    let engine_tasks = engine_tasks(&tasks);
    let engine_deps = engine_deps(&deps);
    Ok(json!({
        "tasks": tasks,
        "dependencies": deps,
        "assignments": assignments,
        "conflicts": compute_conflicts(conn, scope)?,
        "critical_path": critical_path(&engine_tasks, &engine_deps)
    }))
}

fn list_subs(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut rows = named_rows(conn, scope, "subcontractors", "business_name")?;
    if let Some(trade) = input.get("trade").and_then(|v| v.as_str()) {
        rows.retain(|row| row["trades"].as_str().unwrap_or("").contains(trade));
    }
    if let Some(pref) = input.get("preferred_status").and_then(|v| v.as_str()) {
        rows.retain(|row| row["preferred_status"] == pref);
    }
    for row in &mut rows {
        mask_sub(row, actor);
        let status = compliance_for_sub(conn, scope, row["id"].as_str().unwrap_or(""))?;
        row["compliance_status"] = json!(status.status);
    }
    if let Some(status) = input.get("compliance_status").and_then(|v| v.as_str()) {
        rows.retain(|row| row["compliance_status"] == status);
    }
    Ok(Value::Array(rows))
}

fn get_sub(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut row = ca_storage_sqlite::get_row(conn, scope, "subcontractors", req(input, "id")?)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found("subcontractor not found"))?;
    mask_sub(&mut row, actor);
    Ok(row)
}

fn mask_sub(row: &mut Value, actor: &ca_core_domain::ActorContext) {
    if let Some(map) = row.as_object_mut() {
        map.remove("tax_id_envelope");
        if actor.actor_type == ActorType::Agent {
            map.insert(
                "tax_id_last4".into(),
                json!(map.get("tax_id_last4").cloned().unwrap_or(json!(""))),
            );
        }
        map.insert("untrusted_content".into(), json!(true));
    }
}

fn get_compliance(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let status = compliance_for_sub(
        conn,
        scope,
        req(input, "id").or_else(|_| req(input, "subcontractor_id"))?,
    )?;
    Ok(json!({
        "status": status.status,
        "kinds": status.kinds.iter().map(|k| json!({"doc_kind": k.doc_kind, "status": k.status, "reason": k.reason})).collect::<Vec<_>>(),
        "preview_text": format!("Compliance {}", status.status)
    }))
}

fn bids_compare(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let package_id = req(input, "package_id").or_else(|_| req(input, "id"))?;
    let mut bids =
        ca_storage_sqlite::list_rows_eq(conn, scope, "sub_bids", "bid_package_id", package_id).map_err(conflict)?;
    bids.sort_by(|a, b| {
        a["amount_minor"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&b["amount_minor"].as_i64().unwrap_or(0))
            .then(a["id"].as_str().cmp(&b["id"].as_str()))
    });
    let lowest = bids.first().and_then(|b| b["id"].as_str()).unwrap_or("").to_string();
    for bid in &mut bids {
        bid["is_lowest"] = json!(bid["id"] == lowest);
        bid["has_exclusions"] = json!(!bid["exclusions"].as_str().unwrap_or("").is_empty());
    }
    Ok(json!({"bids": bids, "lowest_id": lowest}))
}

fn pay_run_get(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let id = req(input, "id")?;
    let run = ca_storage_sqlite::get_row(conn, scope, "sub_pay_runs", id)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found("pay run not found"))?;
    let items =
        ca_storage_sqlite::list_rows_eq(conn, scope, "sub_pay_run_items", "pay_run_id", id).map_err(conflict)?;
    Ok(json!({"run": run, "items": items}))
}

fn dispatch_board(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    _input: &Value,
) -> Result<Value, CommandError> {
    Ok(json!({
        "resources": named_rows(conn, scope, "resources", "name")?,
        "assignments": named_rows(conn, scope, "schedule_assignments", "id")?,
        "tasks": named_rows(conn, scope, "schedule_tasks", "start_date")?,
        "conflicts": compute_conflicts(conn, scope)?
    }))
}

fn calendar_month(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    _input: &Value,
) -> Result<Value, CommandError> {
    Ok(json!({
        "tasks": named_rows(conn, scope, "schedule_tasks", "start_date")?,
        "appointments": named_rows(conn, scope, "appointments", "id")?,
        "overlays": named_rows(conn, scope, "ical_overlays", "start_date")?
    }))
}

fn heatmap(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, _input: &Value) -> Result<Value, CommandError> {
    let resources = named_rows(conn, scope, "resources", "name")?;
    let assignments = named_rows(conn, scope, "schedule_assignments", "id")?;
    let mut rows = Vec::new();
    for resource in resources {
        let assigned = assignments
            .iter()
            .filter(|a| a["resource_id"] == resource["id"])
            .count() as i64;
        let capacity = resource["capacity_hours_per_day"]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(8.0);
        let hours = assigned as f64 * 8.0;
        rows.push(json!({
            "name": resource["name"],
            "trade": resource["trade"],
            "assigned_hours": hours,
            "capacity_hours": capacity * 5.0,
            "ratio": if capacity == 0.0 { 0.0 } else { hours / (capacity * 5.0) },
            "over_allocated": hours > capacity * 5.0
        }));
    }
    rows.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(Value::Array(rows))
}

fn compliance_reminders(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    _input: &Value,
) -> Result<Value, CommandError> {
    let docs = named_rows(conn, scope, "compliance_documents", "expires_on")?;
    Ok(Value::Array(docs))
}

fn form_1099(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, input: &Value) -> Result<Value, CommandError> {
    let year = input.get("year").and_then(|v| v.as_i64()).unwrap_or(2026);
    let settings = named_rows(conn, scope, "company_phase5_settings", "id")?
        .into_iter()
        .next();
    let threshold = settings
        .as_ref()
        .and_then(|s| s["form_1099_threshold_minor"].as_i64())
        .unwrap_or(DEFAULT_1099_THRESHOLD_MINOR);
    let runs = named_rows(conn, scope, "sub_pay_runs", "pay_date")?;
    let paid: BTreeSet<String> = runs
        .iter()
        .filter(|r| r["status"] == "paid" && r["pay_date"].as_str().unwrap_or("").starts_with(&year.to_string()))
        .filter_map(|r| r["id"].as_str().map(str::to_string))
        .collect();
    let items = named_rows(conn, scope, "sub_pay_run_items", "id")?;
    let mut totals: BTreeMap<String, i64> = BTreeMap::new();
    let mut withheld: BTreeMap<String, i64> = BTreeMap::new();
    for item in items {
        if !paid.contains(item["pay_run_id"].as_str().unwrap_or("")) {
            continue;
        }
        if matches!(item["payment_method"].as_str(), Some("card" | "third_party")) {
            continue;
        }
        if item["blocked_reason"].as_str().is_some() {
            continue;
        }
        let sub_id = item["subcontractor_id"].as_str().unwrap_or("").to_string();
        *totals.entry(sub_id.clone()).or_insert(0) +=
            item["net_minor"].as_i64().unwrap_or(0) + item["retainage_minor"].as_i64().unwrap_or(0);
        *withheld.entry(sub_id).or_insert(0) += item["backup_withholding_minor"].as_i64().unwrap_or(0);
    }
    let mut rows = Vec::new();
    for (sub_id, amount) in totals {
        let sub = ca_storage_sqlite::get_row(conn, scope, "subcontractors", &sub_id)
            .map_err(conflict)?
            .unwrap_or(json!({}));
        if is_1099_excluded_corp(sub["tax_classification"].as_str().unwrap_or("")) {
            continue;
        }
        if sub["is_1099_eligible"].as_i64() == Some(0) {
            continue;
        }
        if amount < threshold && withheld.get(&sub_id).copied().unwrap_or(0) == 0 {
            continue;
        }
        rows.push(json!({
            "business_name": sub["business_name"],
            "tax_id_last4": sub["tax_id_last4"],
            "tax_classification": sub["tax_classification"],
            "tin_verification_status": sub["tin_verification_status"],
            "amount_minor": amount,
            "backup_withholding_minor": withheld.get(&sub_id).copied().unwrap_or(0),
            "year": year
        }));
    }
    rows.sort_by(|a, b| a["business_name"].as_str().cmp(&b["business_name"].as_str()));
    let csv = {
        let mut out = String::from("year,business_name,tax_id_last4,amount,backup_withholding,form,system\n");
        for row in &rows {
            out.push_str(&format!(
                "{},{},{},{},{},1099-NEC,IRIS\n",
                year,
                row["business_name"].as_str().unwrap_or(""),
                row["tax_id_last4"].as_str().unwrap_or(""),
                row["amount_minor"],
                row["backup_withholding_minor"]
            ));
        }
        out
    };
    Ok(json!({
        "rows": rows,
        "threshold_minor": threshold,
        "csv": csv,
        "iris": csv,
        "source": IRS_1099_SOURCE
    }))
}

fn dashboard_phase5(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    _input: &Value,
) -> Result<Value, CommandError> {
    Ok(json!({
        "compliance": named_rows(conn, scope, "compliance_documents", "expires_on")?,
        "notices": named_rows(conn, scope, "preliminary_notices", "deadline_on")?,
        "conflicts": compute_conflicts(conn, scope)?
    }))
}

fn change_order_preview(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let id = req(input, "id")?;
    let co = ca_storage_sqlite::get_row(conn, scope, "change_orders", id)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found("change order not found"))?;
    let job = ca_storage_sqlite::get_row(conn, scope, "jobs", co["job_id"].as_str().unwrap_or(""))
        .map_err(conflict)?
        .unwrap_or(json!({}));
    let price = co["price_impact_minor"].as_i64().unwrap_or(0);
    let current = job["contract_value_minor"].as_i64().unwrap_or(0);
    let next = if co["co_kind"] == "client" {
        current + price
    } else {
        current
    };
    Ok(json!({
        "contract_value_before_minor": current,
        "contract_value_after_minor": next,
        "cost_impact_minor": co["cost_impact_minor"],
        "price_impact_minor": price,
        "schedule_impact_days": co["schedule_impact_days"],
        "preview_text": format!(
            "Contract {} to {}; schedule {} days",
            money(current),
            money(next),
            co["schedule_impact_days"].as_i64().unwrap_or(0)
        )
    }))
}

fn document_history(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let id = req(input, "id")?;
    let versions =
        ca_storage_sqlite::list_rows_eq(conn, scope, "document_versions", "document_id", id).map_err(conflict)?;
    Ok(json!({
        "versions": versions,
        "immutable": versions.iter().filter(|v| v["is_immutable"].as_i64() == Some(1)).cloned().collect::<Vec<_>>()
    }))
}

fn compute_conflicts(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Vec<Value>, CommandError> {
    let tasks = engine_tasks(&named_rows(conn, scope, "schedule_tasks", "start_date")?);
    let deps = engine_deps(&named_rows(conn, scope, "schedule_dependencies", "id")?);
    let assignments = engine_assignments(conn, scope)?;
    let holidays = holiday_set_conn(conn, scope)?;
    Ok(detect_conflicts(&tasks, &deps, &assignments, &holidays)
        .into_iter()
        .map(|c| json!({"kind": c.kind, "severity": c.severity, "message": c.message, "task_id": c.task_id, "resource_id": c.resource_id}))
        .collect())
}

fn compute_conflicts_uow(uow: &SqliteUnitOfWork<'_>) -> Result<Vec<Value>, CommandError> {
    let scope = CompanyScope::new(uow.actor().company_id.to_canonical()).map_err(conflict)?;
    compute_conflicts(uow.tx(), &scope)
}

fn engine_assignments(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
) -> Result<Vec<EngineAssignment>, CommandError> {
    let tasks = named_rows(conn, scope, "schedule_tasks", "id")?;
    let resources = named_rows(conn, scope, "resources", "id")?;
    let mut out = Vec::new();
    for assignment in named_rows(conn, scope, "schedule_assignments", "id")? {
        let task = tasks.iter().find(|t| t["id"] == assignment["task_id"]);
        let resource = resources.iter().find(|r| r["id"] == assignment["resource_id"]);
        let (Some(task), Some(resource)) = (task, resource) else {
            continue;
        };
        out.push(EngineAssignment {
            id: assignment["id"].as_str().unwrap_or("").into(),
            task_id: assignment["task_id"].as_str().unwrap_or("").into(),
            resource_id: assignment["resource_id"].as_str().unwrap_or("").into(),
            resource_kind: resource["resource_kind"].as_str().unwrap_or("").into(),
            start: parse_date(task["start_date"].as_str().unwrap_or("")).unwrap_or(chrono::NaiveDate::MIN),
            end: parse_date(task["end_date"].as_str().unwrap_or("")).unwrap_or(chrono::NaiveDate::MIN),
        });
    }
    Ok(out)
}

fn engine_tasks(rows: &[Value]) -> Vec<EngineTask> {
    rows.iter()
        .map(|task| EngineTask {
            id: task["id"].as_str().unwrap_or("").into(),
            start: parse_date(task["start_date"].as_str().unwrap_or("")).unwrap_or(chrono::NaiveDate::MIN),
            end: parse_date(task["end_date"].as_str().unwrap_or("")).unwrap_or(chrono::NaiveDate::MIN),
            duration_days: task["duration_days"].as_i64().unwrap_or(1),
            is_milestone: task["is_milestone"].as_i64() == Some(1),
        })
        .collect()
}

fn engine_deps(rows: &[Value]) -> Vec<EngineDep> {
    rows.iter()
        .map(|dep| EngineDep {
            predecessor: dep["predecessor_task_id"].as_str().unwrap_or("").into(),
            successor: dep["successor_task_id"].as_str().unwrap_or("").into(),
            dep_type: dep["dep_type"].as_str().unwrap_or("FS").into(),
            lag_days: dep["lag_days"].as_i64().unwrap_or(0),
        })
        .collect()
}

fn holidays(uow: &SqliteUnitOfWork<'_>) -> Result<BTreeSet<chrono::NaiveDate>, CommandError> {
    let mut set = BTreeSet::new();
    for row in list_uow(uow, "calendar_exceptions")? {
        if matches!(row["exception_kind"].as_str(), Some("holiday" | "non_working"))
            && row["resource_id"].is_null()
            && let Some(date) = row["exception_date"].as_str().and_then(parse_date)
        {
            set.insert(date);
        }
    }
    Ok(set)
}

fn holiday_set_conn(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
) -> Result<BTreeSet<chrono::NaiveDate>, CommandError> {
    let mut set = BTreeSet::new();
    for row in named_rows(conn, scope, "calendar_exceptions", "exception_date")? {
        if matches!(row["exception_kind"].as_str(), Some("holiday" | "non_working"))
            && row["resource_id"].is_null()
            && let Some(date) = row["exception_date"].as_str().and_then(parse_date)
        {
            set.insert(date);
        }
    }
    Ok(set)
}

fn compliance_for_sub(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    sub_id: &str,
) -> Result<ca_core_domain::ComplianceStatus, CommandError> {
    let docs = ca_storage_sqlite::list_rows_eq(conn, scope, "compliance_documents", "subcontractor_id", sub_id)
        .map_err(conflict)?;
    let settings = named_rows(conn, scope, "company_phase5_settings", "id")?
        .into_iter()
        .next();
    Ok(compliance_as_of(
        &to_docs(&docs),
        &rules_from(settings.as_ref()),
        Utc::now().date_naive(),
    ))
}

fn compliance_for_sub_uow(
    uow: &SqliteUnitOfWork<'_>,
    sub_id: &str,
) -> Result<ca_core_domain::ComplianceStatus, CommandError> {
    let docs = rows_eq(uow, "compliance_documents", "subcontractor_id", sub_id)?;
    let settings = list_uow(uow, "company_phase5_settings")?.into_iter().next();
    let tz = CompanyTimeZone::parse(&uow.company_time_zone().map_err(conflict)?)
        .map_err(|e| CommandError::validation("time_zone", e.to_string()))?;
    Ok(compliance_as_of(
        &to_docs(&docs),
        &rules_from(settings.as_ref()),
        tz.local_date(Utc::now()),
    ))
}

fn to_docs(rows: &[Value]) -> Vec<ComplianceDoc> {
    rows.iter()
        .map(|row| ComplianceDoc {
            doc_kind: row["doc_kind"].as_str().unwrap_or("").into(),
            expires_on: row["expires_on"].as_str().and_then(parse_date),
            coverage_limit_minor: row["coverage_limit_minor"].as_i64(),
            endorsement_additional_insured_ongoing: row["endorsement_additional_insured_ongoing"].as_i64() == Some(1),
            endorsement_additional_insured_completed_ops: row["endorsement_additional_insured_completed_ops"].as_i64()
                == Some(1),
            endorsement_waiver_of_subrogation: row["endorsement_waiver_of_subrogation"].as_i64() == Some(1),
            endorsement_primary_noncontributory: row["endorsement_primary_noncontributory"].as_i64() == Some(1),
        })
        .collect()
}

fn rules_from(settings: Option<&Value>) -> ComplianceRules {
    let mut rules = ComplianceRules::default();
    if let Some(settings) = settings {
        if let Some(kinds) = settings["compliance_required_kinds"].as_str() {
            rules.required_kinds = kinds
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        if let Some(min) = settings["compliance_min_coverage_minor"].as_i64() {
            rules.min_coverage_minor = min;
        }
        if let Some(days) = settings["compliance_expiring_days"].as_i64() {
            rules.expiring_within_days = days;
        }
    }
    rules
}

fn co_impact(uow: &SqliteUnitOfWork<'_>, co: &Value) -> Value {
    let job = load(uow, "jobs", co["job_id"].as_str().unwrap_or("")).unwrap_or(json!({}));
    let current = job["contract_value_minor"].as_i64().unwrap_or(0);
    let price = co["price_impact_minor"].as_i64().unwrap_or(0);
    let next = if co["co_kind"] == "client" {
        current + price
    } else {
        current
    };
    json!({
        "contract_value_before_minor": current,
        "contract_value_after_minor": next,
        "cost_impact_minor": co["cost_impact_minor"],
        "price_impact_minor": price,
        "schedule_impact_days": co["schedule_impact_days"],
        "preview_text": format!("Contract {} to {}; schedule {} days", money(current), money(next), co["schedule_impact_days"].as_i64().unwrap_or(0))
    })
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

fn create_numbered(
    uow: &mut SqliteUnitOfWork<'_>,
    table: &str,
    sequence: &str,
    column: &str,
    input: &Value,
    required: &[&str],
) -> Result<Vec<FieldChange>, CommandError> {
    let mut created = input.clone();
    if created.get(column).is_none() {
        created[column] = json!(
            ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), sequence)
                .map_err(conflict)?
        );
    }
    create_simple(uow, table, &created, required)
}

fn update_simple(uow: &mut SqliteUnitOfWork<'_>, table: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    uow.update_synced(table, id, &fields).map_err(conflict)?;
    Ok(vec![change(table, id, "id", None, Some(id))])
}

fn set_status(
    uow: &mut SqliteUnitOfWork<'_>,
    table: &str,
    input: &Value,
    status: &str,
) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!(status));
    uow.update_synced(table, id, &fields).map_err(conflict)?;
    Ok(vec![change(table, id, "status", None, Some(status))])
}

fn list_job(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    input: &Value,
    order: &str,
) -> Result<Value, CommandError> {
    if let Some(job) = input.get("job_id").and_then(|v| v.as_str()) {
        return Ok(Value::Array(list_eq_named(conn, scope, table, "job_id", job, order)?));
    }
    list_named(conn, scope, table, order)
}

fn list_named(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    order: &str,
) -> Result<Value, CommandError> {
    Ok(Value::Array(named_rows(conn, scope, table, order)?))
}

fn named_rows(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    order: &str,
) -> Result<Vec<Value>, CommandError> {
    ca_storage_sqlite::list_rows_named(conn, scope, table, order).map_err(conflict)
}

fn list_eq_named(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    column: &str,
    value: &str,
    order: &str,
) -> Result<Vec<Value>, CommandError> {
    let mut rows = ca_storage_sqlite::list_rows_eq(conn, scope, table, column, value).map_err(conflict)?;
    rows.sort_by(|a, b| {
        let left = a.get(order).map(|v| v.to_string()).unwrap_or_default();
        let right = b.get(order).map(|v| v.to_string()).unwrap_or_default();
        left.cmp(&right).then(a["id"].as_str().cmp(&b["id"].as_str()))
    });
    Ok(rows)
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
    ca_storage_sqlite::list_rows(uow.tx(), &scope, table, "", &[]).map_err(conflict)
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

fn require_human(uow: &SqliteUnitOfWork<'_>) -> Result<(), CommandError> {
    if uow.actor().actor_type != ActorType::Human {
        return Err(CommandError::forbidden("human action required"));
    }
    Ok(())
}

fn copy_fields(input: &Value, fields: &mut Map<String, Value>) {
    if let Some(map) = input.as_object() {
        for (key, value) in map {
            if matches!(
                key.as_str(),
                "id" | "dry_run" | "idempotency_key" | "tax_id" | "weather_fixture" | "ics" | "enabled" | "token"
            ) {
                continue;
            }
            fields.insert(key.clone(), value.clone());
        }
    }
}

fn put_opt(fields: &mut Map<String, Value>, input: &Value, key: &str) {
    if let Some(value) = input.get(key) {
        fields.insert(key.into(), value.clone());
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

fn money(minor: i64) -> String {
    ca_core_domain::format_currency_minor(minor)
}

fn statutory_waiver_text(state: &str, kind: &str, citation: &str) -> String {
    let form = match kind {
        "unconditional_progress" => "Unconditional Waiver and Release on Progress Payment",
        "conditional_final" => "Conditional Waiver and Release on Final Payment",
        "unconditional_final" => "Unconditional Waiver and Release on Final Payment",
        _ => "Conditional Waiver and Release on Progress Payment",
    };
    format!("{state} statutory form under {citation}: {form}. This release covers the stated amount only.")
}

#[allow(dead_code)]
fn decrypt_tin(secret: &str, envelope: &str) -> Result<String, CommandError> {
    decrypt_envelope(secret, envelope).map_err(conflict)
}
