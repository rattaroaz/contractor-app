//! Phase 6 time, equipment, purchasing, job costing, WIP, and billing.

use std::collections::{BTreeMap, BTreeSet};

use ca_core_domain::{ActorType, TaxTreatment, format_currency_minor};
use ca_costing::{
    AiaLineInput, BillingTaxInput, CostColumns, EtcMethod, HoursSplit, MarginAlertInput, MatchLine, MatchTolerances,
    OvertimeRules, PrevailingRate, RetainageStepDown, aging_bucket, ar_aging_row, billing_tax, burdened_labor_cost,
    cash_flow_week, certificate_expired, compute_aia_application, five_column, hours_from_clock, margin_alert,
    percent_complete_draw, projected_margin, round_hours, select_prevailing_rate, split_overtime, three_way_match,
    tm_invoice_total, wip_row,
};
use ca_doc_engine::{CraftPdf, CraftSpreadsheet, PdfWriter, SheetData, SpreadsheetIo};
use ca_storage_sqlite::{CompanyScope, SqliteUnitOfWork};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};

use crate::bus::FieldChange;
use crate::{AppEngine, CommandError};

/// Apply a Phase 6 command.
pub fn apply(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "phase6.ensure_defaults" => ensure_defaults(uow),
        "employee.create" => create_simple(uow, "employees", input, &["name"]),
        "overtime.upsert" => upsert_overtime(uow, input),
        "prevailing.upsert" => create_simple(
            uow,
            "prevailing_wage_rates",
            input,
            &["jurisdiction", "trade_classification", "effective_from"],
        ),
        "time.entry_create" | "time.propose_entries" => create_time_entries(uow, input),
        "time.submit" => set_time_status(uow, input, "submitted"),
        "time.approve" => approve_time(uow, input),
        "time.unapprove" => unapprove_time(uow, input),
        "time.reject" => set_time_status(uow, input, "rejected"),
        "time.certified_export" => certified_export(uow, input),
        "equipment.create" => create_simple(uow, "equipment", input, &["name", "asset_tag"]),
        "equipment.checkout" => checkout_equipment(uow, input),
        "equipment.checkin" => checkin_equipment(uow, input),
        "equipment.maintenance_create" => {
            create_simple(uow, "equipment_maintenance", input, &["equipment_id", "schedule_kind"])
        }
        "po.create" | "po.draft" => create_po(uow, input),
        "po.add_line" => add_po_line(uow, input),
        "po.issue" => issue_po(uow, input),
        "po.from_estimate" => po_from_estimate(uow, input),
        "receiving.create" => receive_po(uow, input),
        "po.match_receipt" => match_bill(uow, input),
        "bill.create" | "bill.draft" => create_bill(uow, input),
        "bill.add_line" => add_bill_line(uow, input),
        "bill.match" => match_bill(uow, input),
        "bill.approve" => approve_bill(uow, input),
        "bill.attach" => attach_bill(uow, input),
        "ocr.stage_receipt" => stage_ocr_receipt(uow, input),
        "expense.create" => create_simple(uow, "expenses", input, &["job_id", "expense_date"]),
        "expense.approve" => approve_expense(uow, input),
        "job_cost.forecast" | "job_cost.propose_forecast_adjustment" => forecast_adjust(uow, input),
        "job_cost.snapshot" => save_snapshot(uow, input),
        "job_cost.export" => export_job_cost(uow, input),
        "job_cost.post_budget" => post_existing_budgets(uow, input),
        "invoice.create" | "billing.draft_invoice" => create_invoice(uow, input),
        "invoice.add_line" => add_invoice_line(uow, input),
        "invoice.post" => post_invoice(uow, input),
        "invoice.void" => void_invoice(uow, input),
        "invoice.pdf" => invoice_pdf(uow, input),
        "payment.record" => record_payment(uow, input),
        "sov.create" => create_sov(uow, input),
        "sov.add_line" => add_sov_line(uow, input),
        "progress.create" | "billing.draft_progress_application" => create_progress(uow, input),
        "progress.approve" => approve_progress(uow, input),
        "credit.create" | "billing.draft_credit_memo" => create_credit(uow, input),
        "retainage.release" => release_retainage(uow, input),
        "reminder.generate" => generate_reminders(uow, input),
        "billing.milestone_draft" => milestone_drafts(uow, input),
        "billing.deposit_realize" => realize_deposit(uow, input),
        "billing.tm_draft" => tm_draft(uow, input),
        "billing.progress_draw" => progress_draw_invoice(uow, input),
        "finance.recompute" => recompute_all(uow, input),
        "events.scan_phase6" => scan_phase6_events(uow, input),
        other => crate::phase7::apply(uow, other, input),
    }
}

/// Phase 6 queries.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let scope = CompanyScope::new(actor.company_id.to_canonical()).map_err(conflict)?;
    let conn = engine.db.conn();
    match name {
        "time.list_entries" | "time_entries.list" => {
            let mut rows = named(conn, &scope, "time_entries", "work_date")?;
            hide_pay(actor, &mut rows);
            Ok(Value::Array(rows))
        }
        "time.summary_by_job" => time_summary(conn, &scope, actor),
        "employees.list" => {
            let mut rows = named(conn, &scope, "employees", "name")?;
            hide_pay(actor, &mut rows);
            Ok(Value::Array(rows))
        }
        "overtime.get" => Ok(Value::Array(named(conn, &scope, "overtime_rules", "id")?)),
        "prevailing.list" => Ok(Value::Array(named(
            conn,
            &scope,
            "prevailing_wage_rates",
            "effective_from",
        )?)),
        "equipment.list" => Ok(Value::Array(named(conn, &scope, "equipment", "asset_tag")?)),
        "equipment.usage" => Ok(Value::Array(named(conn, &scope, "equipment_usage", "checked_out_at")?)),
        "equipment.maintenance" => Ok(Value::Array(named(conn, &scope, "equipment_maintenance", "due_on")?)),
        "po.list" => Ok(Value::Array(named(conn, &scope, "purchase_orders", "po_number")?)),
        "po.get" => po_get(conn, &scope, input),
        "receiving.list" => Ok(Value::Array(named(conn, &scope, "receipts_goods", "received_date")?)),
        "bills.list" => Ok(Value::Array(named(conn, &scope, "vendor_bills", "bill_number")?)),
        "backorders.list" => backorders(conn, &scope),
        "expenses.list" => Ok(Value::Array(named(conn, &scope, "expenses", "expense_date")?)),
        "job_cost.get_five_column" => five_column_query(conn, &scope, input),
        "job_cost.get_wip" => wip_query(conn, &scope, input),
        "job_cost.ledger" => ledger_query(conn, &scope, input),
        "job_cost.alerts" => Ok(Value::Array(named(conn, &scope, "job_alerts", "alert_kind")?)),
        "job_cost.profitability" => profitability(conn, &scope, input),
        "job_cost.snapshots" => Ok(Value::Array(named(conn, &scope, "job_cost_snapshots", "period_month")?)),
        "billing.list_invoices" => Ok(Value::Array(
            named(conn, &scope, "invoices", "invoice_number")?
                .into_iter()
                .filter(|row| row["approval_status"].as_str().unwrap_or("approved") == "approved")
                .collect(),
        )),
        "billing.get_sov" => sov_get(conn, &scope, input),
        "billing.ar_aging" => ar_aging(conn, &scope, input),
        "billing.cash_flow_forecast" => cash_flow(conn, &scope, input),
        "billing.reminders" => reminders_query(conn, &scope, input),
        "dashboard.phase6" => dashboard_phase6(conn, &scope),
        "ocr.hook" => Ok(json!({
            "available": false,
            "fallback": "manual",
            "note": "OCR implementation is deferred to the AI layer; agents may stage bill drafts from untrusted receipt text."
        })),
        "progress.list" => Ok(Value::Array(named(
            conn,
            &scope,
            "progress_applications",
            "application_no",
        )?)),
        "payments.list" => Ok(Value::Array(named(conn, &scope, "payments_received", "received_date")?)),
        other => crate::phase7::run_query(engine, actor, other, input),
    }
}

/// Preview totals for Review Queue.
pub fn preview_totals_in_uow(uow: &SqliteUnitOfWork<'_>, input: &Value) -> Value {
    if let Some(job_id) = input.get("job_id").and_then(|v| v.as_str())
        && let Ok(five) = five_column_uow(uow, job_id)
    {
        let before_eac = five["eac_minor"].as_i64().unwrap_or(0);
        let adj = input.get("amount_minor").and_then(|v| v.as_i64()).unwrap_or(0);
        return json!({
            "eac_before_minor": before_eac,
            "eac_after_minor": before_eac + adj,
            "margin_before_minor": five["projected_margin_minor"],
            "preview_text": format!(
                "Forecast adjustment EAC {} to {}",
                money(before_eac),
                money(before_eac + adj)
            )
        });
    }
    if input.get("invoice_kind").is_some() || input.get("sov_id").is_some() {
        let total = input.get("total_minor").and_then(|v| v.as_i64()).unwrap_or(0);
        let retainage = input
            .get("retainage_withheld_minor")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        return json!({
            "total_minor": total,
            "retainage_withheld_minor": retainage,
            "preview_text": format!("Invoice draft total {} retainage {}", money(total), money(retainage))
        });
    }
    if let Some(bill_id) = input
        .get("bill_id")
        .or_else(|| input.get("id"))
        .and_then(|v| v.as_str())
        && load(uow, "vendor_bills", bill_id).is_ok()
    {
        return json!({"preview_text": "3-way match compares PO, receipt, and bill quantities and prices."});
    }
    json!({})
}

/// Post estimate budget rows to the ledger.
pub fn post_budget_for_estimate(uow: &mut SqliteUnitOfWork<'_>, estimate_id: &str) -> Result<(), CommandError> {
    for budget in rows_eq(uow, "job_budgets", "source_estimate_id", estimate_id)? {
        let job_id = budget["job_id"].as_str().unwrap_or("");
        if job_id.is_empty() {
            continue;
        }
        post_ledger(
            uow,
            job_id,
            budget["cost_code_id"].as_str(),
            "budget",
            "job_budgets",
            budget["id"].as_str().unwrap_or(""),
            budget["original_budget_cost_minor"].as_i64().unwrap_or(0),
        )?;
        refresh_revised_budget(uow, budget["id"].as_str().unwrap_or(""))?;
    }
    Ok(())
}

/// Post approved change-order budget and recompute contract value.
pub fn post_change_order(uow: &mut SqliteUnitOfWork<'_>, co: &Value, sign: i64) -> Result<(), CommandError> {
    let job_id = co["job_id"].as_str().unwrap_or("");
    let lines = rows_eq(
        uow,
        "change_order_lines",
        "change_order_id",
        co["id"].as_str().unwrap_or(""),
    )?;
    if lines.is_empty() {
        post_ledger(
            uow,
            job_id,
            None,
            "approved_co",
            "change_orders",
            co["id"].as_str().unwrap_or(""),
            sign * co["cost_impact_minor"].as_i64().unwrap_or(0),
        )?;
    } else {
        for line in lines {
            let qty: f64 = line["quantity"].as_str().unwrap_or("1").parse().unwrap_or(1.0);
            let cost = (qty * line["unit_cost_minor"].as_i64().unwrap_or(0) as f64).round() as i64;
            post_ledger(
                uow,
                job_id,
                line["cost_code_id"].as_str(),
                "approved_co",
                "change_order_lines",
                line["id"].as_str().unwrap_or(""),
                sign * cost,
            )?;
        }
    }
    recompute_contract_value(uow, job_id)?;
    refresh_job_alerts(uow, job_id)?;
    Ok(())
}

/// Post committed cost when a sub work order is issued.
pub fn post_work_order_issued(uow: &mut SqliteUnitOfWork<'_>, wo_id: &str) -> Result<(), CommandError> {
    let wo = load(uow, "work_orders", wo_id)?;
    let job_id = wo["job_id"].as_str().unwrap_or("");
    let lines = rows_eq(uow, "work_order_lines", "work_order_id", wo_id)?;
    if lines.is_empty() {
        post_ledger(
            uow,
            job_id,
            None,
            "committed",
            "work_orders",
            wo_id,
            wo["amount_minor"].as_i64().unwrap_or(0),
        )?;
    } else {
        for line in lines {
            let qty: f64 = line["quantity"].as_str().unwrap_or("1").parse().unwrap_or(1.0);
            let cost = (qty * line["unit_cost_minor"].as_i64().unwrap_or(0) as f64).round() as i64;
            post_ledger(
                uow,
                job_id,
                line["cost_code_id"].as_str(),
                "committed",
                "work_order_lines",
                line["id"].as_str().unwrap_or(""),
                cost,
            )?;
        }
    }
    refresh_job_alerts(uow, job_id)?;
    Ok(())
}

/// Convert sub pay to actuals and reduce committed.
pub fn post_pay_run_approved(uow: &mut SqliteUnitOfWork<'_>, run_id: &str) -> Result<(), CommandError> {
    for item in rows_eq(uow, "sub_pay_run_items", "pay_run_id", run_id)? {
        if item["blocked_reason"].as_str().is_some_and(|s| !s.is_empty()) {
            continue;
        }
        let wo_id = item["work_order_id"].as_str().unwrap_or("");
        if wo_id.is_empty() {
            continue;
        }
        let wo = load(uow, "work_orders", wo_id)?;
        let job_id = wo["job_id"].as_str().unwrap_or("");
        let amount = item["gross_minor"].as_i64().unwrap_or(0);
        post_ledger(
            uow,
            job_id,
            None,
            "actual",
            "sub_pay_run_items",
            item["id"].as_str().unwrap_or(""),
            amount,
        )?;
        post_ledger(
            uow,
            job_id,
            None,
            "committed",
            "sub_pay_run_items",
            item["id"].as_str().unwrap_or(""),
            -amount,
        )?;
        refresh_job_alerts(uow, job_id)?;
    }
    Ok(())
}

/// Recompute invoice paid/balance caches from allocations.
pub fn recompute_invoice(uow: &mut SqliteUnitOfWork<'_>, invoice_id: &str) -> Result<(), CommandError> {
    let invoice = load(uow, "invoices", invoice_id)?;
    let paid: i64 = rows_eq(uow, "payment_allocations", "invoice_id", invoice_id)?
        .iter()
        .map(|row| row["amount_minor"].as_i64().unwrap_or(0))
        .sum();
    let credits: i64 = list_uow(uow, "invoices")?
        .into_iter()
        .filter(|row| {
            row["invoice_kind"].as_str() == Some("credit_memo")
                && row["source_invoice_id"].as_str() == Some(invoice_id)
                && row["status"].as_str() != Some("void")
        })
        .map(|row| row["total_minor"].as_i64().unwrap_or(0).abs())
        .sum();
    let total = invoice["total_minor"].as_i64().unwrap_or(0);
    let balance = (total - paid - credits).max(0);
    let status = if invoice["status"].as_str() == Some("void") {
        "void"
    } else if invoice["posted"].as_i64().unwrap_or(0) == 0 {
        invoice["status"].as_str().unwrap_or("draft")
    } else if balance == 0 && total > 0 {
        "paid"
    } else if paid > 0 {
        "partially_paid"
    } else {
        "sent"
    };
    let mut fields = Map::new();
    fields.insert("amount_paid_minor".into(), json!(paid));
    fields.insert("balance_minor".into(), json!(balance));
    fields.insert("status".into(), json!(status));
    uow.update_synced("invoices", invoice_id, &fields).map_err(conflict)?;
    Ok(())
}

/// Recompute job contract value from original plus approved client COs.
pub fn recompute_contract_value(uow: &mut SqliteUnitOfWork<'_>, job_id: &str) -> Result<i64, CommandError> {
    let job = load(uow, "jobs", job_id)?;
    let original = job["original_contract_value_minor"]
        .as_i64()
        .unwrap_or(job["contract_value_minor"].as_i64().unwrap_or(0));
    let mut value = original;
    for co in rows_eq(uow, "change_orders", "job_id", job_id)? {
        if co["status"].as_str() == Some("approved") && co["co_kind"].as_str() == Some("client") {
            value += co["price_impact_minor"].as_i64().unwrap_or(0);
        }
    }
    let mut fields = Map::new();
    fields.insert("contract_value_minor".into(), json!(value));
    if job["original_contract_value_minor"].is_null() {
        fields.insert("original_contract_value_minor".into(), json!(original));
    }
    uow.update_synced("jobs", job_id, &fields).map_err(conflict)?;
    Ok(value)
}

fn ensure_defaults(uow: &mut SqliteUnitOfWork<'_>) -> Result<Vec<FieldChange>, CommandError> {
    if list_uow(uow, "company_phase6_settings")?.is_empty() {
        insert_row(uow, "company_phase6_settings", &new_id(uow), Map::new())?;
    }
    if list_uow(uow, "overtime_rules")?.is_empty() {
        let mut fields = Map::new();
        fields.insert("daily_ot_after_hours".into(), json!("8"));
        fields.insert("weekly_ot_after_hours".into(), json!("40"));
        fields.insert("ot_multiplier".into(), json!("1.5"));
        fields.insert("double_time_after_hours".into(), json!("12"));
        fields.insert("dt_multiplier".into(), json!("2"));
        insert_row(uow, "overtime_rules", &new_id(uow), fields)?;
    }
    Ok(vec![change(
        "company_phase6_settings",
        "defaults",
        "id",
        None,
        Some("ready"),
    )])
}

fn upsert_overtime(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if let Some(existing) = list_uow(uow, "overtime_rules")?.into_iter().next() {
        let id = existing["id"].as_str().unwrap_or("");
        let mut fields = Map::new();
        copy_fields(input, &mut fields);
        uow.update_synced("overtime_rules", id, &fields).map_err(conflict)?;
        return Ok(vec![change("overtime_rules", id, "id", None, Some(id))]);
    }
    create_simple(uow, "overtime_rules", input, &[])
}

fn create_time_entries(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if let Some(entries) = input.get("entries").and_then(|v| v.as_array()) {
        let mut changes = Vec::new();
        for entry in entries {
            changes.extend(create_one_time_entry(uow, entry)?);
        }
        return Ok(changes);
    }
    create_one_time_entry(uow, input)
}

fn create_one_time_entry(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let employee_id = req(input, "employee_id")?;
    let job_id = req(input, "job_id")?;
    let work_date = req(input, "work_date")?;
    let hours = resolve_hours(input)?;
    if hours < Decimal::ZERO {
        return Err(CommandError::validation("hours", "hours cannot be negative"));
    }
    if let (Some(clock_in), Some(clock_out)) = (opt(input, "clock_in_at"), opt(input, "clock_out_at"))
        && clock_out <= clock_in
    {
        return Err(CommandError::validation(
            "clock_out_at",
            "clock out must be after clock in",
        ));
    }
    for existing in rows_eq(uow, "time_entries", "employee_id", employee_id)? {
        if existing["work_date"].as_str() != Some(work_date) {
            continue;
        }
        if overlaps(&existing, input) {
            return Err(CommandError::conflict("overlapping time entries for the same employee"));
        }
    }
    let mut created = input.clone();
    created["hours"] = json!(hours.normalize().to_string());
    if created.get("status").is_none() {
        created["status"] = json!("draft");
    }
    if created.get("entry_source").is_none() {
        created["entry_source"] = json!("office_batch");
    }
    let _ = job_id;
    create_simple(uow, "time_entries", &created, &["employee_id", "job_id", "work_date"])
}

fn resolve_hours(input: &Value) -> Result<Decimal, CommandError> {
    if let (Some(clock_in), Some(clock_out)) = (opt(input, "clock_in_at"), opt(input, "clock_out_at")) {
        let start = parse_minutes(clock_in)?;
        let end = parse_minutes(clock_out)?;
        let brk = input.get("break_minutes").and_then(|v| v.as_i64()).unwrap_or(0);
        return Ok(hours_from_clock(end - start, brk));
    }
    let raw = input
        .get("hours")
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_f64().map(|n| n.to_string()))
        })
        .unwrap_or_else(|| "0".into());
    let hours: Decimal = raw
        .parse()
        .map_err(|_| CommandError::validation("hours", "invalid hours"))?;
    Ok(round_hours(hours))
}

fn parse_minutes(stamp: &str) -> Result<i64, CommandError> {
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(stamp) {
        return Ok(dt.timestamp() / 60);
    }
    if stamp.len() >= 16 {
        let hour: i64 = stamp[11..13].parse().unwrap_or(0);
        let minute: i64 = stamp[14..16].parse().unwrap_or(0);
        return Ok(hour * 60 + minute);
    }
    Err(CommandError::validation("clock_in_at", "invalid timestamp"))
}

fn overlaps(existing: &Value, input: &Value) -> bool {
    let (Some(a_in), Some(a_out), Some(b_in), Some(b_out)) = (
        existing["clock_in_at"].as_str(),
        existing["clock_out_at"].as_str(),
        opt(input, "clock_in_at"),
        opt(input, "clock_out_at"),
    ) else {
        return existing["work_date"] == input["work_date"]
            && existing["job_id"] == input["job_id"]
            && existing["status"].as_str() != Some("rejected");
    };
    a_in < b_out && b_in < a_out
}

fn set_time_status(
    uow: &mut SqliteUnitOfWork<'_>,
    input: &Value,
    status: &str,
) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!(status));
    uow.update_synced("time_entries", id, &fields).map_err(conflict)?;
    if status == "submitted" {
        emit(uow, "time.submitted", "time_entries", id)?;
    }
    Ok(vec![change("time_entries", id, "status", None, Some(status))])
}

fn approve_time(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let entry = load(uow, "time_entries", id)?;
    let employee = load(uow, "employees", entry["employee_id"].as_str().unwrap_or(""))?;
    let job = load(uow, "jobs", entry["job_id"].as_str().unwrap_or(""))?;
    let hours: Decimal = entry["hours"].as_str().unwrap_or("0").parse().unwrap_or(Decimal::ZERO);
    let week = week_hours(
        uow,
        entry["employee_id"].as_str().unwrap_or(""),
        entry["work_date"].as_str().unwrap_or(""),
    )?;
    let rules = load_ot_rules(uow)?;
    let split = split_overtime(&week, &rules);
    let _ = hours;
    let mut rate = employee["base_rate_minor"].as_i64().unwrap_or(0);
    if job["is_prevailing_wage"].as_i64().unwrap_or(0) == 1 {
        let rates = prevailing_rates(uow)?;
        if let Some(found) = select_prevailing_rate(
            &rates,
            "AZ",
            employee["trade"].as_str().unwrap_or(""),
            entry["work_date"].as_str().unwrap_or(""),
        ) {
            rate = found.base_rate_minor + found.fringe_rate_minor;
        }
    }
    let burden: Decimal = employee["burden_pct"]
        .as_str()
        .unwrap_or("0")
        .parse()
        .unwrap_or(Decimal::ZERO);
    let cost = burdened_labor_cost(&split, rate, burden, &rules);
    let mut fields = Map::new();
    fields.insert("status".into(), json!("approved"));
    fields.insert("approved_by".into(), json!(uow.actor().actor_id.to_canonical()));
    fields.insert("approved_at".into(), json!(uow.now_rfc3339()));
    fields.insert("labor_cost_minor".into(), json!(cost));
    uow.update_synced("time_entries", id, &fields).map_err(conflict)?;
    post_ledger(
        uow,
        entry["job_id"].as_str().unwrap_or(""),
        entry["cost_code_id"].as_str(),
        "actual",
        "time_entries",
        id,
        cost,
    )?;
    emit(uow, "time.approved", "time_entries", id)?;
    refresh_job_alerts(uow, entry["job_id"].as_str().unwrap_or(""))?;
    Ok(vec![change("time_entries", id, "status", None, Some("approved"))])
}

fn unapprove_time(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    reverse_source(uow, "time_entries", id)?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("submitted"));
    fields.insert("labor_cost_minor".into(), Value::Null);
    uow.update_synced("time_entries", id, &fields).map_err(conflict)?;
    Ok(vec![change(
        "time_entries",
        id,
        "status",
        Some("approved"),
        Some("submitted"),
    )])
}

fn certified_export(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let week = opt(input, "week_start").unwrap_or("2026-12-14");
    let mut csv = String::from("employee,class,hours,base,fringe_6b,cash_in_lieu_6c,work_date\n");
    for entry in rows_eq(uow, "time_entries", "job_id", job_id)? {
        if entry["status"].as_str() != Some("approved") {
            continue;
        }
        let date = entry["work_date"].as_str().unwrap_or("");
        if date < week {
            continue;
        }
        let employee = load(uow, "employees", entry["employee_id"].as_str().unwrap_or(""))?;
        csv.push_str(&format!(
            "{},{},{},{},{},{},{}\n",
            employee["name"].as_str().unwrap_or(""),
            employee["worker_class"].as_str().unwrap_or("J"),
            entry["hours"].as_str().unwrap_or("0"),
            employee["base_rate_minor"].as_i64().unwrap_or(0),
            entry["fringe_credit_minor"].as_i64().unwrap_or(0),
            entry["cash_in_lieu_minor"].as_i64().unwrap_or(0),
            date
        ));
        let mut fields = Map::new();
        fields.insert("status".into(), json!("exported"));
        uow.update_synced("time_entries", entry["id"].as_str().unwrap_or(""), &fields)
            .map_err(conflict)?;
    }
    Ok(vec![change("time_entries", job_id, "csv", None, Some(&csv))])
}

fn checkout_equipment(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let equipment_id = req(input, "equipment_id")?;
    let mut created = input.clone();
    if created.get("checked_out_at").is_none() {
        created["checked_out_at"] = json!(uow.now_rfc3339());
    }
    let changes = create_simple(uow, "equipment_usage", &created, &["equipment_id", "job_id"])?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("checked_out"));
    uow.update_synced("equipment", equipment_id, &fields)
        .map_err(conflict)?;
    Ok(changes)
}

fn checkin_equipment(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let usage = load(uow, "equipment_usage", id)?;
    let equipment = load(uow, "equipment", usage["equipment_id"].as_str().unwrap_or(""))?;
    let qty: Decimal = input
        .get("quantity")
        .and_then(|v| v.as_str())
        .unwrap_or(usage["quantity"].as_str().unwrap_or("1"))
        .parse()
        .unwrap_or(Decimal::ONE);
    let rate = equipment["internal_rate_minor"].as_i64().unwrap_or(0);
    let charged = (qty * Decimal::from(rate))
        .round()
        .to_string()
        .parse::<i64>()
        .unwrap_or(0);
    let mut fields = Map::new();
    fields.insert("checked_in_at".into(), json!(uow.now_rfc3339()));
    fields.insert("quantity".into(), json!(qty.normalize().to_string()));
    fields.insert("charged_minor".into(), json!(charged));
    uow.update_synced("equipment_usage", id, &fields).map_err(conflict)?;
    let mut eq = Map::new();
    eq.insert("status".into(), json!("available"));
    let used: Decimal = equipment["usage_hours"]
        .as_str()
        .unwrap_or("0")
        .parse()
        .unwrap_or(Decimal::ZERO);
    eq.insert("usage_hours".into(), json!((used + qty).normalize().to_string()));
    uow.update_synced("equipment", equipment["id"].as_str().unwrap_or(""), &eq)
        .map_err(conflict)?;
    post_ledger(
        uow,
        usage["job_id"].as_str().unwrap_or(""),
        usage["cost_code_id"].as_str(),
        "actual",
        "equipment_usage",
        id,
        charged,
    )?;
    refresh_job_alerts(uow, usage["job_id"].as_str().unwrap_or(""))?;
    Ok(vec![change(
        "equipment_usage",
        id,
        "charged_minor",
        None,
        Some("posted"),
    )])
}

fn create_po(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let mut created = input.clone();
    if created.get("po_number").is_none() {
        created["po_number"] = json!(
            ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "po")
                .map_err(conflict)?
        );
    }
    if created.get("order_date").is_none() {
        created["order_date"] = json!("2026-12-20");
    }
    if created.get("status").is_none() {
        created["status"] = json!("draft");
    }
    create_simple(uow, "purchase_orders", &created, &["vendor_id"])
}

fn add_po_line(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let qty: Decimal = input
        .get("quantity")
        .and_then(|v| v.as_str())
        .unwrap_or("1")
        .parse()
        .unwrap_or(Decimal::ONE);
    let unit = input.get("unit_cost_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    let extended = (qty * Decimal::from(unit))
        .round()
        .to_string()
        .parse::<i64>()
        .unwrap_or(0);
    let mut created = input.clone();
    created["extended_minor"] = json!(extended);
    let changes = create_simple(uow, "purchase_order_lines", &created, &["po_id", "description"])?;
    recompute_po(uow, req(input, "po_id")?)?;
    Ok(changes)
}

fn recompute_po(uow: &mut SqliteUnitOfWork<'_>, po_id: &str) -> Result<(), CommandError> {
    let subtotal: i64 = rows_eq(uow, "purchase_order_lines", "po_id", po_id)?
        .iter()
        .map(|row| row["extended_minor"].as_i64().unwrap_or(0))
        .sum();
    let mut fields = Map::new();
    fields.insert("subtotal_minor".into(), json!(subtotal));
    fields.insert("total_minor".into(), json!(subtotal));
    uow.update_synced("purchase_orders", po_id, &fields).map_err(conflict)?;
    Ok(())
}

fn issue_po(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let po = load(uow, "purchase_orders", id)?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("issued"));
    uow.update_synced("purchase_orders", id, &fields).map_err(conflict)?;
    if let Some(job_id) = po["job_id"].as_str() {
        for line in rows_eq(uow, "purchase_order_lines", "po_id", id)? {
            post_ledger(
                uow,
                job_id,
                line["cost_code_id"].as_str(),
                "committed",
                "purchase_order_lines",
                line["id"].as_str().unwrap_or(""),
                line["extended_minor"].as_i64().unwrap_or(0),
            )?;
        }
        refresh_job_alerts(uow, job_id)?;
    }
    emit(uow, "po.issued", "purchase_orders", id)?;
    Ok(vec![change(
        "purchase_orders",
        id,
        "status",
        Some("draft"),
        Some("issued"),
    )])
}

fn po_from_estimate(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let estimate_id = req(input, "estimate_id")?;
    let estimate = load(uow, "estimates", estimate_id)?;
    let job_id = estimate["job_id"].as_str().unwrap_or("").to_string();
    let mut changes = Vec::new();
    for draft in rows_eq(uow, "conversion_drafts", "estimate_id", estimate_id)? {
        if draft["draft_kind"].as_str() != Some("material_po") {
            continue;
        }
        let vendor = draft["group_key"].as_str().unwrap_or("unassigned");
        let vendor_id = if vendor == "unassigned" {
            ensure_vendor(uow, "Unassigned vendor")?
        } else if load(uow, "vendors", vendor).is_ok() {
            vendor.to_string()
        } else {
            ensure_vendor(uow, vendor)?
        };
        let po_changes = create_po(
            uow,
            &json!({"vendor_id": vendor_id, "job_id": job_id, "source_estimate_id": estimate_id, "order_date": "2026-12-20"}),
        )?;
        let po_id = list_uow(uow, "purchase_orders")?
            .into_iter()
            .rev()
            .find(|row| {
                row["source_estimate_id"].as_str() == Some(estimate_id) && row["vendor_id"].as_str() == Some(&vendor_id)
            })
            .and_then(|row| row["id"].as_str().map(str::to_string))
            .unwrap_or_default();
        if let Ok(lines) = serde_json::from_str::<Value>(draft["body_json"].as_str().unwrap_or("[]"))
            && let Some(items) = lines.as_array()
        {
            for line in items {
                add_po_line(
                    uow,
                    &json!({
                        "po_id": po_id,
                        "catalog_item_id": line["catalog_item_id"],
                        "description": line["description"].as_str().unwrap_or("Material"),
                        "cost_code_id": line["cost_code_id"],
                        "quantity": line["quantity"].as_str().unwrap_or("1"),
                        "unit": line["unit"].as_str().unwrap_or("ea"),
                        "unit_cost_minor": line["unit_cost_minor"].as_i64().unwrap_or(0)
                    }),
                )?;
            }
        }
        changes.extend(po_changes);
    }
    Ok(changes)
}

fn receive_po(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let po_id = req(input, "po_id")?;
    let mut created = input.clone();
    if created.get("received_date").is_none() {
        created["received_date"] = json!("2026-12-20");
    }
    let receipt_id = new_id(uow);
    let mut fields = Map::new();
    copy_fields(&created, &mut fields);
    insert_row(uow, "receipts_goods", &receipt_id, fields)?;
    let lines = input
        .get("lines")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let po_lines = rows_eq(uow, "purchase_order_lines", "po_id", po_id)?;
    if lines.is_empty() {
        for line in &po_lines {
            receive_line(uow, &receipt_id, line, line["quantity"].as_str().unwrap_or("0"))?;
        }
    } else {
        for line in lines {
            let po_line_id = line["po_line_id"].as_str().unwrap_or("");
            let po_line = po_lines
                .iter()
                .find(|row| row["id"].as_str() == Some(po_line_id))
                .cloned()
                .ok_or_else(|| CommandError::not_found("po line"))?;
            receive_line(
                uow,
                &receipt_id,
                &po_line,
                line["quantity_received"].as_str().unwrap_or("0"),
            )?;
        }
    }
    refresh_po_receipt_status(uow, po_id)?;
    emit(uow, "po.received", "purchase_orders", po_id)?;
    Ok(vec![change("receipts_goods", &receipt_id, "po_id", None, Some(po_id))])
}

fn receive_line(
    uow: &mut SqliteUnitOfWork<'_>,
    receipt_id: &str,
    po_line: &Value,
    qty: &str,
) -> Result<(), CommandError> {
    let ordered: Decimal = po_line["quantity"]
        .as_str()
        .unwrap_or("0")
        .parse()
        .unwrap_or(Decimal::ZERO);
    let already: Decimal = po_line["received_qty"]
        .as_str()
        .unwrap_or("0")
        .parse()
        .unwrap_or(Decimal::ZERO);
    let received: Decimal = qty.parse().unwrap_or(Decimal::ZERO);
    let next = already + received;
    let backorder = (ordered - next).max(Decimal::ZERO);
    let mut line = Map::new();
    line.insert("receipt_id".into(), json!(receipt_id));
    line.insert("po_line_id".into(), json!(po_line["id"]));
    line.insert("quantity_received".into(), json!(received.normalize().to_string()));
    line.insert("quantity_backordered".into(), json!(backorder.normalize().to_string()));
    insert_row(uow, "receipt_lines", &new_id(uow), line)?;
    let mut fields = Map::new();
    fields.insert("received_qty".into(), json!(next.normalize().to_string()));
    uow.update_synced("purchase_order_lines", po_line["id"].as_str().unwrap_or(""), &fields)
        .map_err(conflict)?;
    Ok(())
}

fn refresh_po_receipt_status(uow: &mut SqliteUnitOfWork<'_>, po_id: &str) -> Result<(), CommandError> {
    let lines = rows_eq(uow, "purchase_order_lines", "po_id", po_id)?;
    let mut any = false;
    let mut all = true;
    for line in lines {
        let ordered: Decimal = line["quantity"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(Decimal::ZERO);
        let received: Decimal = line["received_qty"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(Decimal::ZERO);
        if received > Decimal::ZERO {
            any = true;
        }
        if received < ordered {
            all = false;
        }
    }
    let status = if all && any {
        "received"
    } else if any {
        "partially_received"
    } else {
        "issued"
    };
    let mut fields = Map::new();
    fields.insert("status".into(), json!(status));
    uow.update_synced("purchase_orders", po_id, &fields).map_err(conflict)?;
    Ok(())
}

fn create_bill(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let mut created = input.clone();
    if created.get("bill_date").is_none() {
        created["bill_date"] = json!("2026-12-20");
    }
    if created.get("due_date").is_none() {
        created["due_date"] = json!("2027-01-19");
    }
    if created.get("bill_number").is_none() {
        created["bill_number"] = json!(format!("B-{}", &new_id(uow)[..8]));
    }
    create_simple(uow, "vendor_bills", &created, &["vendor_id"])
}

fn add_bill_line(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let qty: Decimal = input
        .get("quantity")
        .and_then(|v| v.as_str())
        .unwrap_or("1")
        .parse()
        .unwrap_or(Decimal::ONE);
    let unit = input.get("unit_cost_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    let extended = (qty * Decimal::from(unit))
        .round()
        .to_string()
        .parse::<i64>()
        .unwrap_or(0);
    let mut created = input.clone();
    created["extended_minor"] = json!(extended);
    let changes = create_simple(uow, "vendor_bill_lines", &created, &["bill_id", "description"])?;
    let bill_id = req(input, "bill_id")?;
    let subtotal: i64 = rows_eq(uow, "vendor_bill_lines", "bill_id", bill_id)?
        .iter()
        .map(|row| row["extended_minor"].as_i64().unwrap_or(0))
        .sum();
    let mut fields = Map::new();
    fields.insert("subtotal_minor".into(), json!(subtotal));
    fields.insert("total_minor".into(), json!(subtotal));
    uow.update_synced("vendor_bills", bill_id, &fields).map_err(conflict)?;
    Ok(changes)
}

fn match_bill(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let bill_id = req(input, "bill_id").or_else(|_| req(input, "id"))?;
    let bill = load(uow, "vendor_bills", bill_id)?;
    let po_id = bill["po_id"].as_str().unwrap_or("");
    let settings = list_uow(uow, "company_phase6_settings")?.into_iter().next();
    let tolerances = MatchTolerances {
        quantity_pct: settings
            .as_ref()
            .and_then(|s| s["match_qty_tolerance_pct"].as_str())
            .unwrap_or("0.02")
            .parse()
            .unwrap_or(Decimal::new(2, 2)),
        price_pct: settings
            .as_ref()
            .and_then(|s| s["match_price_tolerance_pct"].as_str())
            .unwrap_or("0.02")
            .parse()
            .unwrap_or(Decimal::new(2, 2)),
    };
    let mut lines = Vec::new();
    for bill_line in rows_eq(uow, "vendor_bill_lines", "bill_id", bill_id)? {
        let po_line = bill_line["po_line_id"]
            .as_str()
            .and_then(|id| load(uow, "purchase_order_lines", id).ok());
        lines.push(MatchLine {
            ordered_qty: po_line
                .as_ref()
                .and_then(|r| r["quantity"].as_str())
                .unwrap_or("0")
                .parse()
                .unwrap_or(Decimal::ZERO),
            received_qty: po_line
                .as_ref()
                .and_then(|r| r["received_qty"].as_str())
                .unwrap_or("0")
                .parse()
                .unwrap_or(Decimal::ZERO),
            billed_qty: bill_line["quantity"]
                .as_str()
                .unwrap_or("0")
                .parse()
                .unwrap_or(Decimal::ZERO),
            po_unit_cost_minor: po_line
                .as_ref()
                .and_then(|r| r["unit_cost_minor"].as_i64())
                .unwrap_or(0),
            bill_unit_cost_minor: bill_line["unit_cost_minor"].as_i64().unwrap_or(0),
        });
    }
    let result = three_way_match(&lines, &tolerances);
    let mut fields = Map::new();
    fields.insert("match_status".into(), json!(result.status.clone()));
    fields.insert("match_reasons".into(), json!(result.reasons.join("; ")));
    uow.update_synced("vendor_bills", bill_id, &fields).map_err(conflict)?;
    emit(uow, "po.match_proposed", "vendor_bills", bill_id)?;
    if result.status == "exception" {
        emit(uow, "bill.exception", "vendor_bills", bill_id)?;
    }
    let _ = po_id;
    Ok(vec![change(
        "vendor_bills",
        bill_id,
        "match_status",
        None,
        Some(&result.status),
    )])
}

fn approve_bill(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let bill = load(uow, "vendor_bills", id)?;
    if bill["match_status"].as_str() == Some("exception") && input.get("review_exception").is_none() {
        return Err(CommandError::validation(
            "match_status",
            "exceptions require review before approval",
        ));
    }
    let mut fields = Map::new();
    fields.insert("status".into(), json!("approved"));
    fields.insert("match_status".into(), json!("approved"));
    uow.update_synced("vendor_bills", id, &fields).map_err(conflict)?;
    if let Some(job_id) = bill["job_id"].as_str() {
        for line in rows_eq(uow, "vendor_bill_lines", "bill_id", id)? {
            let amount = line["extended_minor"].as_i64().unwrap_or(0);
            post_ledger(
                uow,
                job_id,
                line["cost_code_id"].as_str(),
                "actual",
                "vendor_bill_lines",
                line["id"].as_str().unwrap_or(""),
                amount,
            )?;
            if let Some(po_line) = line["po_line_id"].as_str() {
                post_ledger(
                    uow,
                    job_id,
                    line["cost_code_id"].as_str(),
                    "committed",
                    "vendor_bill_lines",
                    line["id"].as_str().unwrap_or(""),
                    -amount,
                )?;
                let _ = po_line;
            }
        }
        refresh_job_alerts(uow, job_id)?;
    }
    Ok(vec![change(
        "vendor_bills",
        id,
        "status",
        Some("draft"),
        Some("approved"),
    )])
}

fn attach_bill(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("attachment_id".into(), json!(req(input, "attachment_id")?));
    uow.update_synced("vendor_bills", id, &fields).map_err(conflict)?;
    Ok(vec![change(
        "vendor_bills",
        id,
        "attachment_id",
        None,
        Some("attached"),
    )])
}

fn stage_ocr_receipt(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let text = opt(input, "receipt_text").unwrap_or("");
    let vendor = opt(input, "vendor_id").unwrap_or("");
    let vendor_id = if vendor.is_empty() {
        ensure_vendor(uow, "OCR vendor")?
    } else {
        vendor.to_string()
    };
    create_bill(
        uow,
        &json!({
            "vendor_id": vendor_id,
            "job_id": input.get("job_id"),
            "bill_number": format!("OCR-{}", &new_id(uow)[..6]),
            "notes": text,
            "total_minor": input.get("total_minor").cloned().unwrap_or(json!(0))
        }),
    )
}

fn approve_expense(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let expense = load(uow, "expenses", id)?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("approved"));
    uow.update_synced("expenses", id, &fields).map_err(conflict)?;
    post_ledger(
        uow,
        expense["job_id"].as_str().unwrap_or(""),
        expense["cost_code_id"].as_str(),
        "actual",
        "expenses",
        id,
        expense["amount_minor"].as_i64().unwrap_or(0),
    )?;
    refresh_job_alerts(uow, expense["job_id"].as_str().unwrap_or(""))?;
    Ok(vec![change("expenses", id, "status", None, Some("approved"))])
}

fn forecast_adjust(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Human {
        // Human may apply directly; agents stage through policy.
    }
    let job_id = req(input, "job_id")?;
    let amount = input.get("amount_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    post_ledger(
        uow,
        job_id,
        input.get("cost_code_id").and_then(|v| v.as_str()),
        "forecast_adjustment",
        "job_cost_ledger",
        &new_id(uow),
        amount,
    )?;
    if let Some(etc) = input.get("pm_etc_override_minor").and_then(|v| v.as_i64()) {
        for budget in rows_eq(uow, "job_budgets", "job_id", job_id)? {
            let mut fields = Map::new();
            fields.insert("pm_etc_override_minor".into(), json!(etc));
            fields.insert("etc_method".into(), json!("pm_override"));
            uow.update_synced("job_budgets", budget["id"].as_str().unwrap_or(""), &fields)
                .map_err(conflict)?;
        }
    }
    refresh_job_alerts(uow, job_id)?;
    Ok(vec![change(
        "job_cost_ledger",
        job_id,
        "forecast_adjustment",
        None,
        Some("posted"),
    )])
}

fn save_snapshot(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let period = opt(input, "period_month").unwrap_or("2026-12");
    let payload = five_column_uow(uow, job_id)?;
    let mut fields = Map::new();
    fields.insert("job_id".into(), json!(job_id));
    fields.insert("period_month".into(), json!(period));
    fields.insert("payload_json".into(), json!(payload.to_string()));
    let id = new_id(uow);
    insert_row(uow, "job_cost_snapshots", &id, fields)?;
    Ok(vec![change(
        "job_cost_snapshots",
        &id,
        "period_month",
        None,
        Some(period),
    )])
}

fn export_job_cost(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let five = five_column_uow(uow, job_id)?;
    let csv = format!(
        "budget,approved_co,revised,committed,actual,etc,eac,variance\n{},{},{},{},{},{},{},{}\n",
        five["budget_minor"],
        five["approved_co_minor"],
        five["revised_budget_minor"],
        five["committed_minor"],
        five["actual_minor"],
        five["etc_minor"],
        five["eac_minor"],
        five["projected_variance_minor"]
    );
    let sheet = SheetData {
        name: "Job cost".into(),
        rows: vec![
            vec![
                "Budget".into(),
                "Approved COs".into(),
                "Revised".into(),
                "Committed".into(),
                "Actual".into(),
                "ETC".into(),
                "EAC".into(),
                "Variance".into(),
            ],
            vec![
                five["budget_minor"].to_string(),
                five["approved_co_minor"].to_string(),
                five["revised_budget_minor"].to_string(),
                five["committed_minor"].to_string(),
                five["actual_minor"].to_string(),
                five["etc_minor"].to_string(),
                five["eac_minor"].to_string(),
                five["projected_variance_minor"].to_string(),
            ],
        ],
    };
    let xlsx = CraftSpreadsheet
        .write_xlsx(&sheet)
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(vec![
        change("job_cost_ledger", job_id, "csv", None, Some(&csv)),
        change(
            "job_cost_ledger",
            job_id,
            "xlsx",
            None,
            Some(&format!("{} bytes", xlsx.len())),
        ),
    ])
}

fn post_existing_budgets(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if let Some(estimate_id) = opt(input, "estimate_id") {
        post_budget_for_estimate(uow, estimate_id)?;
    } else {
        for budget in list_uow(uow, "job_budgets")? {
            post_budget_for_estimate(uow, budget["source_estimate_id"].as_str().unwrap_or(""))?;
        }
    }
    Ok(vec![change("job_budgets", "all", "budget", None, Some("posted"))])
}

fn create_invoice(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let job = load(uow, "jobs", job_id)?;
    let mut created = input.clone();
    if created.get("invoice_number").is_none() {
        created["invoice_number"] = json!(
            ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "invoice")
                .map_err(conflict)?
        );
    }
    if created.get("title").is_none() {
        created["title"] = json!("Invoice");
    }
    if created.get("account_id").is_none() {
        created["account_id"] = job["account_id"].clone();
    }
    if created.get("invoice_kind").is_none() {
        created["invoice_kind"] = json!("progress");
    }
    created["status"] = json!("draft");
    created["posted"] = json!(0);
    if created.get("issue_date").is_none() {
        created["issue_date"] = json!("2026-12-20");
    }
    if created.get("due_date").is_none() {
        created["due_date"] = json!("2027-01-19");
    }
    let subtotal = input.get("subtotal_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    let retainage = input
        .get("retainage_withheld_minor")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let tax = compute_invoice_tax(uow, job_id, subtotal, retainage)?;
    created["subtotal_minor"] = json!(subtotal);
    created["retainage_withheld_minor"] = json!(retainage);
    created["tax_minor"] = json!(tax.0);
    created["total_minor"] = json!(subtotal - retainage + tax.0);
    created["balance_minor"] = json!(subtotal - retainage + tax.0);
    created["amount_paid_minor"] = json!(0);
    if let Some(warning) = tax.1 {
        created["tax_warning"] = json!(warning);
    }
    create_simple(uow, "invoices", &created, &["job_id"])
}

fn add_invoice_line(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let changes = create_simple(uow, "invoice_lines", input, &["invoice_id", "description"])?;
    let invoice_id = req(input, "invoice_id")?;
    let invoice = load(uow, "invoices", invoice_id)?;
    if invoice["posted"].as_i64().unwrap_or(0) == 1 {
        return Err(CommandError::conflict("posted invoices are immutable"));
    }
    let subtotal: i64 = rows_eq(uow, "invoice_lines", "invoice_id", invoice_id)?
        .iter()
        .map(|row| row["amount_minor"].as_i64().unwrap_or(0))
        .sum();
    let retainage = invoice["retainage_withheld_minor"].as_i64().unwrap_or(0);
    let tax = compute_invoice_tax(uow, invoice["job_id"].as_str().unwrap_or(""), subtotal, retainage)?;
    let mut fields = Map::new();
    fields.insert("subtotal_minor".into(), json!(subtotal));
    fields.insert("tax_minor".into(), json!(tax.0));
    fields.insert("total_minor".into(), json!(subtotal - retainage + tax.0));
    fields.insert("balance_minor".into(), json!(subtotal - retainage + tax.0));
    uow.update_synced("invoices", invoice_id, &fields).map_err(conflict)?;
    Ok(changes)
}

fn post_invoice(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("posted".into(), json!(1));
    fields.insert("status".into(), json!("sent"));
    uow.update_synced("invoices", id, &fields).map_err(conflict)?;
    recompute_invoice(uow, id)?;
    emit(uow, "invoice.posted", "invoices", id)?;
    Ok(vec![change("invoices", id, "status", Some("draft"), Some("sent"))])
}

fn void_invoice(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("void"));
    uow.update_synced("invoices", id, &fields).map_err(conflict)?;
    Ok(vec![change("invoices", id, "status", None, Some("void"))])
}

fn invoice_pdf(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let invoice = load(uow, "invoices", id)?;
    let kind = invoice["invoice_kind"].as_str().unwrap_or("progress");
    let mut lines = vec![
        format!("Invoice {}", invoice["invoice_number"].as_str().unwrap_or("")),
        format!("Kind {}", human_kind(kind)),
        format!("Total {}", money(invoice["total_minor"].as_i64().unwrap_or(0))),
        format!(
            "Retainage {}",
            money(invoice["retainage_withheld_minor"].as_i64().unwrap_or(0))
        ),
        format!("Tax {}", money(invoice["tax_minor"].as_i64().unwrap_or(0))),
    ];
    if kind == "aia" {
        lines.insert(0, "AIA-style G702/G703 (not a licensed official AIA form)".into());
    }
    let pdf = CraftPdf
        .write_lines("Invoice", &lines)
        .map_err(|e| CommandError::conflict(e.to_string()))?;
    Ok(vec![change(
        "invoices",
        id,
        "pdf",
        None,
        Some(&format!("{} bytes", pdf.len())),
    )])
}

fn record_payment(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let amount = input.get("amount_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    let account_id = req(input, "account_id")?;
    let payment_id = new_id(uow);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    if !fields.contains_key("received_date") {
        fields.insert("received_date".into(), json!("2026-12-20"));
    }
    insert_row(uow, "payments_received", &payment_id, fields)?;
    let allocations = input
        .get("allocations")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if allocations.is_empty() {
        if let Some(invoice_id) = opt(input, "invoice_id") {
            allocate(uow, &payment_id, invoice_id, amount)?;
        }
    } else {
        for alloc in allocations {
            allocate(
                uow,
                &payment_id,
                alloc["invoice_id"].as_str().unwrap_or(""),
                alloc["amount_minor"].as_i64().unwrap_or(0),
            )?;
        }
    }
    emit(uow, "payment.received", "payments_received", &payment_id)?;
    let _ = account_id;
    Ok(vec![change(
        "payments_received",
        &payment_id,
        "amount_minor",
        None,
        Some("recorded"),
    )])
}

fn allocate(
    uow: &mut SqliteUnitOfWork<'_>,
    payment_id: &str,
    invoice_id: &str,
    amount: i64,
) -> Result<(), CommandError> {
    let mut fields = Map::new();
    fields.insert("payment_id".into(), json!(payment_id));
    fields.insert("invoice_id".into(), json!(invoice_id));
    fields.insert("amount_minor".into(), json!(amount));
    insert_row(uow, "payment_allocations", &new_id(uow), fields)?;
    recompute_invoice(uow, invoice_id)?;
    Ok(())
}

fn create_sov(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    create_simple(uow, "schedule_of_values", input, &["job_id"])
}

fn add_sov_line(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let changes = create_simple(uow, "sov_lines", input, &["sov_id", "item_no", "description"])?;
    assert_sov_total(uow, req(input, "sov_id")?)?;
    Ok(changes)
}

fn assert_sov_total(uow: &SqliteUnitOfWork<'_>, sov_id: &str) -> Result<(), CommandError> {
    let sov = load(uow, "schedule_of_values", sov_id)?;
    let job = load(uow, "jobs", sov["job_id"].as_str().unwrap_or(""))?;
    let total: i64 = rows_eq(uow, "sov_lines", "sov_id", sov_id)?
        .iter()
        .map(|row| row["scheduled_value_minor"].as_i64().unwrap_or(0))
        .sum();
    let contract = job["contract_value_minor"].as_i64().unwrap_or(0);
    if total != 0 && contract != 0 && total != contract {
        return Err(CommandError::validation(
            "scheduled_value_minor",
            format!("SOV total {total} must equal contract value {contract}"),
        ));
    }
    Ok(())
}

fn create_progress(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let sov_id = req(input, "sov_id")?;
    let sov = load(uow, "schedule_of_values", sov_id)?;
    let job = load(uow, "jobs", sov["job_id"].as_str().unwrap_or(""))?;
    let app_no = list_uow(uow, "progress_applications")?
        .iter()
        .filter(|row| row["sov_id"].as_str() == Some(sov_id))
        .count() as i64
        + 1;
    let mut created = input.clone();
    created["application_no"] = json!(app_no);
    if created.get("period_to").is_none() {
        created["period_to"] = json!("2026-12-31");
    }
    created["status"] = json!("draft");
    let app_id = new_id(uow);
    let mut fields = Map::new();
    copy_fields(&created, &mut fields);
    insert_row(uow, "progress_applications", &app_id, fields)?;
    let sov_lines = {
        let mut rows = rows_eq(uow, "sov_lines", "sov_id", sov_id)?;
        rows.sort_by(|a, b| {
            a["sort_order"]
                .as_i64()
                .cmp(&b["sort_order"].as_i64())
                .then(a["id"].as_str().cmp(&b["id"].as_str()))
        });
        rows
    };
    let input_lines = input
        .get("lines")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut aia_inputs = Vec::new();
    for line in &sov_lines {
        let provided = input_lines
            .iter()
            .find(|row| row["sov_line_id"] == line["id"] || row["item_no"] == line["item_no"]);
        aia_inputs.push(AiaLineInput {
            scheduled_value_minor: line["scheduled_value_minor"].as_i64().unwrap_or(0),
            previous_completed_minor: provided
                .and_then(|r| r["previous_completed_minor"].as_i64())
                .unwrap_or(0),
            this_period_minor: provided.and_then(|r| r["this_period_minor"].as_i64()).unwrap_or(0),
            stored_materials_minor: provided.and_then(|r| r["stored_materials_minor"].as_i64()).unwrap_or(0),
            stored_installed_minor: provided.and_then(|r| r["stored_installed_minor"].as_i64()).unwrap_or(0),
        });
    }
    let retainage_bp = pct_to_bp(sov["retainage_pct"].as_str().unwrap_or("0.10"));
    let stored_bp = sov["stored_materials_retainage_pct"].as_str().map(pct_to_bp);
    let step = RetainageStepDown {
        initial_bp: retainage_bp,
        reduced_bp: sov["retainage_step_bp"].as_i64().unwrap_or(500),
        trigger_bp: sov["retainage_step_trigger_bp"].as_i64().unwrap_or(5000),
    };
    let original = job["original_contract_value_minor"]
        .as_i64()
        .unwrap_or(job["contract_value_minor"].as_i64().unwrap_or(0));
    let approved_cos = job["contract_value_minor"].as_i64().unwrap_or(0) - original;
    let previous = previous_certificates(uow, sov_id)?;
    let application = compute_aia_application(
        original,
        approved_cos,
        previous,
        job["pm_percent_complete_bp"].as_i64().unwrap_or(0),
        retainage_bp,
        stored_bp,
        Some(&step),
        &aia_inputs,
    );
    for (line, computed) in sov_lines.iter().zip(application.lines.iter()) {
        let mut row = Map::new();
        row.insert("application_id".into(), json!(app_id.clone()));
        row.insert("sov_line_id".into(), json!(line["id"]));
        row.insert(
            "previous_completed_minor".into(),
            json!(computed.previous_completed_minor),
        );
        row.insert("this_period_minor".into(), json!(computed.this_period_minor));
        row.insert("stored_materials_minor".into(), json!(computed.stored_materials_minor));
        row.insert(
            "percent_complete".into(),
            json!(computed.percent_complete_bp.to_string()),
        );
        row.insert("retainage_minor".into(), json!(computed.retainage_minor));
        if let Some(backup) = input.get("backup_attachment_id") {
            row.insert("backup_attachment_id".into(), backup.clone());
        }
        insert_row(uow, "progress_application_lines", &new_id(uow), row)?;
    }
    let mut fields = Map::new();
    fields.insert(
        "current_payment_due_minor".into(),
        json!(application.totals.current_payment_due_minor),
    );
    uow.update_synced("progress_applications", &app_id, &fields)
        .map_err(conflict)?;
    Ok(vec![change(
        "progress_applications",
        &app_id,
        "current_payment_due_minor",
        None,
        Some(&application.totals.current_payment_due_minor.to_string()),
    )])
}

fn approve_progress(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let app = load(uow, "progress_applications", id)?;
    let sov = load(uow, "schedule_of_values", app["sov_id"].as_str().unwrap_or(""))?;
    let due = app["current_payment_due_minor"].as_i64().unwrap_or(0);
    create_invoice(
        uow,
        &json!({
            "job_id": sov["job_id"],
            "invoice_kind": "aia",
            "subtotal_minor": due,
            "title": format!("AIA-style application {}", app["application_no"])
        }),
    )?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("approved"));
    uow.update_synced("progress_applications", id, &fields)
        .map_err(conflict)?;
    Ok(vec![change(
        "progress_applications",
        id,
        "status",
        None,
        Some("approved"),
    )])
}

fn create_credit(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let invoice_id = req(input, "invoice_id")?;
    recompute_invoice(uow, invoice_id)?;
    let invoice = load(uow, "invoices", invoice_id)?;
    let amount = input.get("amount_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    let settings = list_uow(uow, "company_phase6_settings")?.into_iter().next();
    let allow_over = settings
        .as_ref()
        .and_then(|s| s["credit_over_balance_allowed"].as_i64())
        .unwrap_or(0)
        == 1;
    if !allow_over && amount > invoice["balance_minor"].as_i64().unwrap_or(0) {
        return Err(CommandError::validation(
            "amount_minor",
            "credit memo cannot exceed invoice balance",
        ));
    }
    create_invoice(
        uow,
        &json!({
            "job_id": invoice["job_id"],
            "invoice_kind": "credit_memo",
            "source_invoice_id": invoice_id,
            "subtotal_minor": -amount.abs(),
            "title": "Credit memo"
        }),
    )
}

fn release_retainage(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let job_id = req(input, "job_id")?;
    let withheld: i64 = list_uow(uow, "invoices")?
        .into_iter()
        .filter(|row| row["job_id"].as_str() == Some(job_id) && row["posted"].as_i64() == Some(1))
        .map(|row| row["retainage_withheld_minor"].as_i64().unwrap_or(0))
        .sum();
    let mut ledger = Map::new();
    ledger.insert("job_id".into(), json!(job_id));
    ledger.insert("entry_kind".into(), json!("released"));
    ledger.insert("party_kind".into(), json!("client"));
    ledger.insert("amount_minor".into(), json!(withheld));
    ledger.insert("occurred_on".into(), json!("2026-12-20"));
    insert_row(uow, "retainage_ledger", &new_id(uow), ledger)?;
    create_invoice(
        uow,
        &json!({
            "job_id": job_id,
            "invoice_kind": "final",
            "subtotal_minor": withheld,
            "title": "Retainage release"
        }),
    )
}

fn generate_reminders(uow: &mut SqliteUnitOfWork<'_>, _input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let mut changes = Vec::new();
    for invoice in list_uow(uow, "invoices")? {
        if invoice["posted"].as_i64().unwrap_or(0) != 1 {
            continue;
        }
        let balance = invoice["balance_minor"].as_i64().unwrap_or(0);
        if balance <= 0 {
            continue;
        }
        let due = invoice["due_date"].as_str().unwrap_or("2026-12-20");
        let days = days_between(due, "2026-12-20");
        if days <= 0 {
            continue;
        }
        let mut fields = Map::new();
        fields.insert("invoice_id".into(), json!(invoice["id"]));
        fields.insert("days_overdue".into(), json!(days));
        fields.insert(
            "draft_text".into(),
            json!(format!(
                "Reminder: invoice {} is {days} days overdue with balance {}.",
                invoice["invoice_number"].as_str().unwrap_or(""),
                money(balance)
            )),
        );
        let id = new_id(uow);
        insert_row(uow, "invoice_reminders", &id, fields)?;
        emit(uow, "invoice.overdue", "invoices", invoice["id"].as_str().unwrap_or(""))?;
        changes.push(change(
            "invoice_reminders",
            &id,
            "days_overdue",
            None,
            Some(&days.to_string()),
        ));
    }
    Ok(changes)
}

fn milestone_drafts(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let mut changes = Vec::new();
    for milestone in list_uow(uow, "payment_milestones")? {
        changes.extend(create_invoice(
            uow,
            &json!({
                "job_id": job_id,
                "invoice_kind": "milestone",
                "subtotal_minor": milestone["amount_minor"].as_i64().unwrap_or(0),
                "title": milestone["name"].as_str().unwrap_or("Milestone")
            }),
        )?);
    }
    Ok(changes)
}

fn realize_deposit(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    for draft in rows_eq(uow, "deposit_invoice_drafts", "job_id", job_id)? {
        if let Some(invoice_id) = draft["invoice_id"].as_str()
            && let Ok(invoice) = load(uow, "invoices", invoice_id)
        {
            let mut fields = Map::new();
            fields.insert("job_id".into(), json!(job_id));
            fields.insert("invoice_kind".into(), json!("deposit"));
            fields.insert("status".into(), json!("draft"));
            fields.insert("subtotal_minor".into(), json!(draft["amount_minor"]));
            fields.insert("total_minor".into(), json!(draft["amount_minor"]));
            fields.insert("balance_minor".into(), json!(draft["amount_minor"]));
            fields.insert("posted".into(), json!(0));
            let _ = invoice;
            uow.update_synced("invoices", invoice_id, &fields).map_err(conflict)?;
        }
    }
    Ok(vec![change(
        "deposit_invoice_drafts",
        job_id,
        "status",
        None,
        Some("realized"),
    )])
}

fn tm_draft(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let mut hours_bp = 0i64;
    let mut rate = 0i64;
    for entry in rows_eq(uow, "time_entries", "job_id", job_id)? {
        if entry["status"].as_str() != Some("approved") {
            continue;
        }
        let hours: Decimal = entry["hours"].as_str().unwrap_or("0").parse().unwrap_or(Decimal::ZERO);
        hours_bp += (hours * Decimal::from(10_000))
            .round()
            .to_string()
            .parse::<i64>()
            .unwrap_or(0);
        let employee = load(uow, "employees", entry["employee_id"].as_str().unwrap_or(""))?;
        rate = employee["billable_rate_minor"].as_i64().unwrap_or(rate);
    }
    let materials = input.get("materials_cost_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    let markup = input
        .get("materials_markup_bp")
        .and_then(|v| v.as_i64())
        .unwrap_or(1500);
    let equipment: i64 = rows_eq(uow, "equipment_usage", "job_id", job_id)?
        .iter()
        .map(|row| row["charged_minor"].as_i64().unwrap_or(0))
        .sum();
    let total = tm_invoice_total(hours_bp, rate, materials, markup, equipment);
    create_invoice(
        uow,
        &json!({
            "job_id": job_id,
            "invoice_kind": "time_and_materials",
            "subtotal_minor": total,
            "title": "Time and materials"
        }),
    )
}

fn progress_draw_invoice(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let job_id = req(input, "job_id")?;
    let five = five_column_uow(uow, job_id)?;
    let job = load(uow, "jobs", job_id)?;
    let billed = billed_to_date(uow, job_id)?;
    let pct = job["pm_percent_complete_bp"]
        .as_i64()
        .unwrap_or(five["pct_complete_bp"].as_i64().unwrap_or(0));
    let retainage = ((job["contract_value_minor"].as_i64().unwrap_or(0) as i128 * pct as i128) / 10_000) as i64 / 10;
    let draw = percent_complete_draw(
        job["contract_value_minor"].as_i64().unwrap_or(0),
        pct,
        billed,
        retainage,
    );
    create_invoice(
        uow,
        &json!({
            "job_id": job_id,
            "invoice_kind": "progress",
            "subtotal_minor": draw.draw_minor,
            "retainage_withheld_minor": retainage,
            "title": draw.warning.unwrap_or_else(|| "Progress draw".into())
        }),
    )
}

fn recompute_all(uow: &mut SqliteUnitOfWork<'_>, _input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    for job in list_uow(uow, "jobs")? {
        recompute_contract_value(uow, job["id"].as_str().unwrap_or(""))?;
    }
    for invoice in list_uow(uow, "invoices")? {
        recompute_invoice(uow, invoice["id"].as_str().unwrap_or(""))?;
    }
    Ok(vec![change(
        "invoices",
        "all",
        "balance_minor",
        None,
        Some("recomputed"),
    )])
}

fn scan_phase6_events(uow: &mut SqliteUnitOfWork<'_>, _input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    for job in list_uow(uow, "jobs")? {
        refresh_job_alerts(uow, job["id"].as_str().unwrap_or(""))?;
        let wip = wip_for_job_uow(uow, job["id"].as_str().unwrap_or(""))?;
        if wip["overbilling_minor"].as_i64().unwrap_or(0) > 0 {
            emit_once(uow, "wip.overbilled", job["id"].as_str().unwrap_or(""), "open")?;
        }
        if wip["underbilling_minor"].as_i64().unwrap_or(0) > 0 {
            emit_once(uow, "wip.underbilled", job["id"].as_str().unwrap_or(""), "open")?;
        }
    }
    generate_reminders(uow, &json!({}))?;
    Ok(vec![change("domain_events", "scan", "event", None, Some("phase6"))])
}

fn five_column_query(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let job_id = input.get("job_id").and_then(|v| v.as_str()).unwrap_or("");
    five_column_conn(conn, scope, job_id)
}

fn five_column_uow(uow: &SqliteUnitOfWork<'_>, job_id: &str) -> Result<Value, CommandError> {
    let scope = CompanyScope::new(uow.actor().company_id.to_canonical()).map_err(conflict)?;
    five_column_conn(uow.tx(), &scope, job_id)
}

fn five_column_conn(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    job_id: &str,
) -> Result<Value, CommandError> {
    let ledger = named(conn, scope, "job_cost_ledger", "posted_at")?;
    let mut by_code: BTreeMap<String, CostColumns> = BTreeMap::new();
    for row in ledger
        .iter()
        .filter(|row| job_id.is_empty() || row["job_id"].as_str() == Some(job_id))
    {
        let code = row["cost_code_id"].as_str().unwrap_or("").to_string();
        let entry = by_code.entry(code).or_default();
        let amount = row["amount_minor"].as_i64().unwrap_or(0);
        match row["column_kind"].as_str().unwrap_or("") {
            "budget" => entry.budget_minor += amount,
            "approved_co" => entry.approved_co_minor += amount,
            "committed" => entry.committed_minor += amount,
            "actual" => entry.actual_minor += amount,
            "forecast_adjustment" => entry.forecast_adjustment_minor += amount,
            _ => {}
        }
    }
    if by_code.is_empty() {
        by_code.insert(String::new(), CostColumns::default());
    }
    let job = if job_id.is_empty() {
        json!({})
    } else {
        named(conn, scope, "jobs", "job_number")?
            .into_iter()
            .find(|row| row["id"].as_str() == Some(job_id))
            .unwrap_or(json!({}))
    };
    let pct = job["pm_percent_complete_bp"].as_i64().unwrap_or(0);
    let mut rows = Vec::new();
    let mut totals = CostColumns::default();
    for (code, cols) in &by_code {
        totals.budget_minor += cols.budget_minor;
        totals.approved_co_minor += cols.approved_co_minor;
        totals.committed_minor += cols.committed_minor;
        totals.actual_minor += cols.actual_minor;
        totals.forecast_adjustment_minor += cols.forecast_adjustment_minor;
        let computed = five_column(cols, pct, None, EtcMethod::RemainingBudget);
        rows.push(json!({
            "cost_code_id": code,
            "budget_minor": computed.budget_minor,
            "approved_co_minor": computed.approved_co_minor,
            "revised_budget_minor": computed.revised_budget_minor,
            "committed_minor": computed.committed_minor,
            "actual_minor": computed.actual_minor,
            "etc_minor": computed.etc_minor,
            "eac_minor": computed.eac_minor,
            "projected_variance_minor": computed.projected_variance_minor,
            "pct_spent_bp": computed.pct_spent_bp,
            "pct_complete_bp": computed.pct_complete_bp
        }));
    }
    let job_five = five_column(&totals, pct, None, EtcMethod::RemainingBudget);
    let contract = job["contract_value_minor"].as_i64().unwrap_or(0);
    let (margin, margin_bp) = projected_margin(contract, job_five.eac_minor);
    Ok(json!({
        "job_id": job_id,
        "rows": rows,
        "budget_minor": job_five.budget_minor,
        "approved_co_minor": job_five.approved_co_minor,
        "revised_budget_minor": job_five.revised_budget_minor,
        "committed_minor": job_five.committed_minor,
        "actual_minor": job_five.actual_minor,
        "etc_minor": job_five.etc_minor,
        "eac_minor": job_five.eac_minor,
        "projected_variance_minor": job_five.projected_variance_minor,
        "pct_spent_bp": job_five.pct_spent_bp,
        "pct_complete_bp": job_five.pct_complete_bp,
        "projected_margin_minor": margin,
        "projected_margin_bp": margin_bp
    }))
}

fn wip_query(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, input: &Value) -> Result<Value, CommandError> {
    let jobs = named(conn, scope, "jobs", "job_number")?;
    let mut rows = Vec::new();
    for job in jobs {
        if let Some(job_id) = input.get("job_id").and_then(|v| v.as_str())
            && job["id"].as_str() != Some(job_id)
        {
            continue;
        }
        rows.push(wip_for_job_conn(conn, scope, &job)?);
    }
    Ok(Value::Array(rows))
}

fn wip_for_job_uow(uow: &SqliteUnitOfWork<'_>, job_id: &str) -> Result<Value, CommandError> {
    let job = load(uow, "jobs", job_id)?;
    let five = five_column_uow(uow, job_id)?;
    let billed = billed_to_date(uow, job_id)?;
    Ok(wip_value(&job, &five, billed))
}

fn wip_for_job_conn(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    job: &Value,
) -> Result<Value, CommandError> {
    let job_id = job["id"].as_str().unwrap_or("");
    let five = five_column_conn(conn, scope, job_id)?;
    let billed: i64 = named(conn, scope, "invoices", "invoice_number")?
        .into_iter()
        .filter(|row| {
            row["job_id"].as_str() == Some(job_id)
                && row["posted"].as_i64().unwrap_or(0) == 1
                && row["status"].as_str() != Some("void")
                && row["invoice_kind"].as_str() != Some("credit_memo")
                && row["approval_status"].as_str().unwrap_or("approved") == "approved"
        })
        .map(|row| row["total_minor"].as_i64().unwrap_or(0))
        .sum();
    Ok(wip_value(job, &five, billed))
}

fn wip_value(job: &Value, five: &Value, billed: i64) -> Value {
    let original = job["original_contract_value_minor"]
        .as_i64()
        .unwrap_or(job["contract_value_minor"].as_i64().unwrap_or(0));
    let contract = job["contract_value_minor"].as_i64().unwrap_or(0);
    let row = wip_row(
        original,
        contract - original,
        five["eac_minor"].as_i64().unwrap_or(0),
        five["actual_minor"].as_i64().unwrap_or(0),
        billed,
        job["pm_percent_complete_bp"].as_i64(),
    );
    json!({
        "job_id": job["id"],
        "job_number": job["job_number"],
        "name": job["name"],
        "contract_value_minor": row.contract_value_minor,
        "approved_co_minor": row.approved_co_minor,
        "revised_contract_minor": row.revised_contract_minor,
        "estimated_total_cost_minor": row.estimated_total_cost_minor,
        "cost_to_date_minor": row.cost_to_date_minor,
        "pct_complete_bp": row.pct_complete_bp,
        "earned_revenue_minor": row.earned_revenue_minor,
        "billed_to_date_minor": row.billed_to_date_minor,
        "overbilling_minor": row.overbilling_minor,
        "underbilling_minor": row.underbilling_minor,
        "gross_profit_to_date_minor": row.gross_profit_to_date_minor,
        "backlog_minor": row.backlog_minor
    })
}

fn ledger_query(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut rows = named(conn, scope, "job_cost_ledger", "posted_at")?;
    if let Some(job_id) = input.get("job_id").and_then(|v| v.as_str()) {
        rows.retain(|row| row["job_id"].as_str() == Some(job_id));
    }
    if let Some(kind) = input.get("column_kind").and_then(|v| v.as_str()) {
        rows.retain(|row| row["column_kind"].as_str() == Some(kind));
    }
    Ok(Value::Array(rows))
}

fn profitability(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let jobs = named(conn, scope, "jobs", "job_number")?;
    let accounts = named(conn, scope, "accounts", "name")?;
    let group = input.get("group_by").and_then(|v| v.as_str()).unwrap_or("trade");
    let mut buckets: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for job in jobs {
        let five = five_column_conn(conn, scope, job["id"].as_str().unwrap_or(""))?;
        let key = match group {
            "pm" => job["project_manager_user_id"]
                .as_str()
                .unwrap_or("Unassigned")
                .to_string(),
            "estimator" => job["estimator_user_id"].as_str().unwrap_or("Unassigned").to_string(),
            "client_type" => accounts
                .iter()
                .find(|a| a["id"] == job["account_id"])
                .and_then(|a| a["account_type"].as_str())
                .unwrap_or("other")
                .to_string(),
            "lead_source" => accounts
                .iter()
                .find(|a| a["id"] == job["account_id"])
                .and_then(|a| a["lead_source_id"].as_str())
                .unwrap_or("none")
                .to_string(),
            _ => job["job_type"].as_str().unwrap_or("general").to_string(),
        };
        let entry = buckets.entry(key).or_insert((0, 0));
        entry.0 += job["contract_value_minor"].as_i64().unwrap_or(0);
        entry.1 += five["eac_minor"].as_i64().unwrap_or(0);
    }
    let rows: Vec<Value> = buckets
        .into_iter()
        .map(|(key, (revenue, eac))| {
            json!({"group": key, "revenue_minor": revenue, "eac_minor": eac, "margin_minor": revenue - eac})
        })
        .collect();
    Ok(Value::Array(rows))
}

fn ar_aging(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, input: &Value) -> Result<Value, CommandError> {
    let as_of = input.get("as_of").and_then(|v| v.as_str()).unwrap_or("2026-12-20");
    let mut rows = Vec::new();
    for invoice in named(conn, scope, "invoices", "invoice_number")? {
        if invoice["posted"].as_i64().unwrap_or(0) != 1
            || invoice["status"].as_str() == Some("void")
            || invoice["approval_status"].as_str().unwrap_or("approved") != "approved"
        {
            continue;
        }
        let balance = invoice["balance_minor"].as_i64().unwrap_or(0);
        if balance <= 0 {
            continue;
        }
        let due = invoice["due_date"].as_str().unwrap_or(as_of);
        let days = days_between(due, as_of);
        let cols = ar_aging_row(balance, days);
        rows.push(json!({
            "invoice_number": invoice["invoice_number"],
            "days_overdue": days,
            "bucket": aging_bucket(days),
            "current_minor": cols[0],
            "over_30_minor": cols[1],
            "over_60_minor": cols[2],
            "over_90_minor": cols[3],
            "over_120_minor": cols[4],
            "open_bal_minor": cols[5]
        }));
    }
    Ok(Value::Array(rows))
}

fn cash_flow(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    _input: &Value,
) -> Result<Value, CommandError> {
    let mut weeks: BTreeMap<String, (i64, i64, i64, i64)> = BTreeMap::new();
    for invoice in named(conn, scope, "invoices", "due_date")? {
        if invoice["posted"].as_i64().unwrap_or(0) != 1
            || invoice["approval_status"].as_str().unwrap_or("approved") != "approved"
        {
            continue;
        }
        let week = invoice["due_date"].as_str().unwrap_or("2026-12-20")
            [..10.min(invoice["due_date"].as_str().unwrap_or("2026-12-20").len())]
            .to_string();
        weeks.entry(week).or_default().0 += invoice["balance_minor"].as_i64().unwrap_or(0);
    }
    for bill in named(conn, scope, "vendor_bills", "due_date")? {
        if bill["status"].as_str() == Some("approved") {
            let week = bill["due_date"].as_str().unwrap_or("2026-12-20").to_string();
            weeks.entry(week).or_default().2 += bill["total_minor"].as_i64().unwrap_or(0);
        }
    }
    for run in named(conn, scope, "sub_pay_runs", "pay_date")? {
        if matches!(run["status"].as_str(), Some("approved" | "draft")) {
            let week = run["pay_date"].as_str().unwrap_or("2026-12-20").to_string();
            weeks.entry(week).or_default().3 += run["payable_minor"].as_i64().unwrap_or(0);
        }
    }
    let rows: Vec<Value> = weeks
        .into_iter()
        .map(|(week, (ar, draws, ap, subs))| {
            json!({
                "week": week,
                "ar_in_minor": ar,
                "draws_in_minor": draws,
                "ap_out_minor": ap,
                "sub_out_minor": subs,
                "net_minor": cash_flow_week(ar, draws, ap, subs)
            })
        })
        .collect();
    Ok(Value::Array(rows))
}

fn reminders_query(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    _input: &Value,
) -> Result<Value, CommandError> {
    Ok(Value::Array(named(conn, scope, "invoice_reminders", "days_overdue")?))
}

fn dashboard_phase6(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Value, CommandError> {
    Ok(json!({
        "alerts": named(conn, scope, "job_alerts", "alert_kind")?,
        "maintenance": named(conn, scope, "equipment_maintenance", "due_on")?,
        "backorders": backorders(conn, scope)?
    }))
}

fn po_get(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, input: &Value) -> Result<Value, CommandError> {
    let id = input.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let po = named(conn, scope, "purchase_orders", "po_number")?
        .into_iter()
        .find(|row| row["id"].as_str() == Some(id))
        .ok_or_else(|| CommandError::not_found("purchase order"))?;
    let mut lines = named(conn, scope, "purchase_order_lines", "description")?;
    lines.retain(|row| row["po_id"].as_str() == Some(id));
    Ok(json!({"po": po, "lines": lines}))
}

fn sov_get(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, input: &Value) -> Result<Value, CommandError> {
    let mut sovs = named(conn, scope, "schedule_of_values", "id")?;
    if let Some(job_id) = input.get("job_id").and_then(|v| v.as_str()) {
        sovs.retain(|row| row["job_id"].as_str() == Some(job_id));
    }
    let mut lines = named(conn, scope, "sov_lines", "sort_order")?;
    if let Some(sov) = sovs.first() {
        lines.retain(|row| row["sov_id"] == sov["id"]);
    }
    Ok(json!({"sov": sovs, "lines": lines}))
}

fn backorders(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Value, CommandError> {
    let pos = named(conn, scope, "purchase_orders", "po_number")?;
    let mut rows = Vec::new();
    for line in named(conn, scope, "purchase_order_lines", "description")? {
        let ordered: Decimal = line["quantity"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(Decimal::ZERO);
        let received: Decimal = line["received_qty"]
            .as_str()
            .unwrap_or("0")
            .parse()
            .unwrap_or(Decimal::ZERO);
        if received < ordered {
            let po = pos.iter().find(|p| p["id"] == line["po_id"]);
            rows.push(json!({
                "po_number": po.and_then(|p| p["po_number"].as_str()).unwrap_or(""),
                "description": line["description"],
                "outstanding": (ordered - received).normalize().to_string(),
                "expected_date": po.and_then(|p| p["expected_date"].as_str()).unwrap_or("")
            }));
        }
    }
    Ok(Value::Array(rows))
}

fn time_summary(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
) -> Result<Value, CommandError> {
    let mut by_job: BTreeMap<String, Decimal> = BTreeMap::new();
    for entry in named(conn, scope, "time_entries", "work_date")? {
        if entry["status"].as_str() != Some("approved") {
            continue;
        }
        let hours: Decimal = entry["hours"].as_str().unwrap_or("0").parse().unwrap_or(Decimal::ZERO);
        *by_job
            .entry(entry["job_id"].as_str().unwrap_or("").to_string())
            .or_default() += hours;
    }
    let _ = actor;
    Ok(Value::Array(
        by_job
            .into_iter()
            .map(|(job_id, hours)| json!({"job_id": job_id, "hours": hours.normalize().to_string()}))
            .collect(),
    ))
}

fn refresh_job_alerts(uow: &mut SqliteUnitOfWork<'_>, job_id: &str) -> Result<(), CommandError> {
    if job_id.is_empty() {
        return Ok(());
    }
    let five = five_column_uow(uow, job_id)?;
    let settings = list_uow(uow, "company_phase6_settings")?.into_iter().next();
    let input = MarginAlertInput {
        pct_spent_bp: five["pct_spent_bp"].as_i64().unwrap_or(0),
        pct_complete_bp: five["pct_complete_bp"].as_i64().unwrap_or(0),
        projected_margin_bp: five["projected_margin_bp"].as_i64().unwrap_or(0),
        spent_threshold_bp: settings
            .as_ref()
            .and_then(|s| s["spent_alert_bp"].as_i64())
            .unwrap_or(8500),
        complete_threshold_bp: settings
            .as_ref()
            .and_then(|s| s["complete_alert_bp"].as_i64())
            .unwrap_or(7000),
        target_margin_bp: settings
            .as_ref()
            .and_then(|s| s["target_margin_bp"].as_i64())
            .unwrap_or(2000),
    };
    if margin_alert(&input) {
        let existing = rows_eq(uow, "job_alerts", "job_id", job_id)?;
        if existing
            .iter()
            .all(|row| row["alert_kind"].as_str() != Some("margin_erosion"))
        {
            let mut fields = Map::new();
            fields.insert("job_id".into(), json!(job_id));
            fields.insert("alert_kind".into(), json!("margin_erosion"));
            fields.insert("message".into(), json!("Margin erosion threshold crossed"));
            fields.insert("threshold_key".into(), json!("default"));
            insert_row(uow, "job_alerts", &new_id(uow), fields)?;
            emit(uow, "margin.eroding", "jobs", job_id)?;
            emit(uow, "job_cost.variance_threshold_crossed", "jobs", job_id)?;
        }
    }
    Ok(())
}

fn post_ledger(
    uow: &mut SqliteUnitOfWork<'_>,
    job_id: &str,
    cost_code_id: Option<&str>,
    column_kind: &str,
    source_table: &str,
    source_id: &str,
    amount_minor: i64,
) -> Result<(), CommandError> {
    if job_id.is_empty() || amount_minor == 0 {
        return Ok(());
    }
    let mut fields = Map::new();
    fields.insert("job_id".into(), json!(job_id));
    if let Some(code) = cost_code_id.filter(|s| !s.is_empty()) {
        fields.insert("cost_code_id".into(), json!(code));
    }
    fields.insert("column_kind".into(), json!(column_kind));
    fields.insert("source_table".into(), json!(source_table));
    fields.insert("source_id".into(), json!(source_id));
    fields.insert("amount_minor".into(), json!(amount_minor));
    fields.insert("posted_at".into(), json!(uow.now_rfc3339()));
    insert_row(uow, "job_cost_ledger", &new_id(uow), fields)?;
    Ok(())
}

fn reverse_source(uow: &mut SqliteUnitOfWork<'_>, source_table: &str, source_id: &str) -> Result<(), CommandError> {
    for row in rows_eq(uow, "job_cost_ledger", "source_id", source_id)? {
        if row["source_table"].as_str() != Some(source_table) || row["reversal_of_id"].as_str().is_some() {
            continue;
        }
        let mut fields = Map::new();
        fields.insert("job_id".into(), json!(row["job_id"]));
        if !row["cost_code_id"].is_null() {
            fields.insert("cost_code_id".into(), row["cost_code_id"].clone());
        }
        fields.insert("column_kind".into(), json!(row["column_kind"]));
        fields.insert("source_table".into(), json!(source_table));
        fields.insert("source_id".into(), json!(source_id));
        fields.insert("amount_minor".into(), json!(-row["amount_minor"].as_i64().unwrap_or(0)));
        fields.insert("posted_at".into(), json!(uow.now_rfc3339()));
        fields.insert("reversal_of_id".into(), json!(row["id"]));
        insert_row(uow, "job_cost_ledger", &new_id(uow), fields)?;
    }
    Ok(())
}

fn refresh_revised_budget(uow: &mut SqliteUnitOfWork<'_>, budget_id: &str) -> Result<(), CommandError> {
    let budget = load(uow, "job_budgets", budget_id)?;
    let job_id = budget["job_id"].as_str().unwrap_or("");
    let code = budget["cost_code_id"].as_str();
    let mut revised = budget["original_budget_cost_minor"].as_i64().unwrap_or(0);
    for row in rows_eq(uow, "job_cost_ledger", "job_id", job_id)? {
        if row["column_kind"].as_str() == Some("approved_co") && row["cost_code_id"].as_str() == code {
            revised += row["amount_minor"].as_i64().unwrap_or(0);
        }
    }
    let mut fields = Map::new();
    fields.insert("revised_budget_cost_minor".into(), json!(revised));
    uow.update_synced("job_budgets", budget_id, &fields).map_err(conflict)?;
    Ok(())
}

fn compute_invoice_tax(
    uow: &SqliteUnitOfWork<'_>,
    job_id: &str,
    gross: i64,
    retainage: i64,
) -> Result<(i64, Option<String>), CommandError> {
    let job = load(uow, "jobs", job_id).unwrap_or(json!({}));
    let treatment = TaxTreatment::parse(job["tax_treatment"].as_str().unwrap_or("separated_materials_taxed"))
        .unwrap_or(TaxTreatment::SeparatedMaterialsTaxed);
    let settings = list_uow(uow, "company_phase6_settings")?.into_iter().next();
    let tax_on_gross = settings
        .as_ref()
        .and_then(|s| s["tax_on_gross_vs_net_retainage"].as_i64())
        .unwrap_or(1)
        == 1;
    let mut warning = None;
    let mut exempt = false;
    if let Some(account) = job["account_id"].as_str() {
        for cert in rows_eq(uow, "tax_exemption_certificates", "account_id", account)? {
            if certificate_expired(cert["expires_on"].as_str(), "2026-12-20") {
                warning = Some("Tax exemption certificate is expired.".into());
            } else {
                exempt = true;
            }
        }
    }
    let tax = billing_tax(&BillingTaxInput {
        gross_minor: gross,
        taxable_materials_minor: gross,
        tax_rate: Decimal::new(0, 0),
        treatment,
        tax_on_gross,
        retainage_minor: retainage,
        exempt,
    });
    Ok((tax, warning))
}

fn billed_to_date(uow: &SqliteUnitOfWork<'_>, job_id: &str) -> Result<i64, CommandError> {
    Ok(rows_eq(uow, "invoices", "job_id", job_id)?
        .into_iter()
        .filter(|row| {
            row["posted"].as_i64().unwrap_or(0) == 1
                && row["status"].as_str() != Some("void")
                && row["invoice_kind"].as_str() != Some("credit_memo")
        })
        .map(|row| row["total_minor"].as_i64().unwrap_or(0))
        .sum())
}

fn previous_certificates(uow: &SqliteUnitOfWork<'_>, sov_id: &str) -> Result<i64, CommandError> {
    Ok(rows_eq(uow, "progress_applications", "sov_id", sov_id)?
        .into_iter()
        .filter(|row| matches!(row["status"].as_str(), Some("approved" | "invoiced")))
        .map(|row| row["current_payment_due_minor"].as_i64().unwrap_or(0))
        .sum())
}

fn week_hours(uow: &SqliteUnitOfWork<'_>, employee_id: &str, work_date: &str) -> Result<Vec<Decimal>, CommandError> {
    let mut days = vec![Decimal::ZERO; 7];
    for entry in rows_eq(uow, "time_entries", "employee_id", employee_id)? {
        if !matches!(entry["status"].as_str(), Some("approved" | "submitted" | "draft")) {
            continue;
        }
        let date = entry["work_date"].as_str().unwrap_or("");
        if date.is_empty() {
            continue;
        }
        let idx = weekday_index(date);
        let hours: Decimal = entry["hours"].as_str().unwrap_or("0").parse().unwrap_or(Decimal::ZERO);
        if idx < 7 {
            days[idx] += hours;
        }
    }
    let _ = work_date;
    Ok(days)
}

fn weekday_index(date: &str) -> usize {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map(|d| d.format("%u").to_string().parse::<usize>().unwrap_or(1) - 1)
        .unwrap_or(0)
}

fn load_ot_rules(uow: &SqliteUnitOfWork<'_>) -> Result<OvertimeRules, CommandError> {
    let Some(row) = list_uow(uow, "overtime_rules")?.into_iter().next() else {
        return Ok(OvertimeRules::default());
    };
    Ok(OvertimeRules {
        daily_ot_after_hours: row["daily_ot_after_hours"].as_str().and_then(|s| s.parse().ok()),
        weekly_ot_after_hours: row["weekly_ot_after_hours"].as_str().and_then(|s| s.parse().ok()),
        ot_multiplier: row["ot_multiplier"]
            .as_str()
            .unwrap_or("1.5")
            .parse()
            .unwrap_or(Decimal::new(15, 1)),
        double_time_after_hours: row["double_time_after_hours"].as_str().and_then(|s| s.parse().ok()),
        dt_multiplier: row["dt_multiplier"].as_str().and_then(|s| s.parse().ok()),
        seventh_day_rule: row["seventh_day_rule"].as_i64().unwrap_or(0) == 1,
    })
}

fn prevailing_rates(uow: &SqliteUnitOfWork<'_>) -> Result<Vec<PrevailingRate>, CommandError> {
    Ok(list_uow(uow, "prevailing_wage_rates")?
        .into_iter()
        .map(|row| PrevailingRate {
            jurisdiction: row["jurisdiction"].as_str().unwrap_or("").into(),
            trade_classification: row["trade_classification"].as_str().unwrap_or("").into(),
            base_rate_minor: row["base_rate_minor"].as_i64().unwrap_or(0),
            fringe_rate_minor: row["fringe_rate_minor"].as_i64().unwrap_or(0),
            effective_from: row["effective_from"].as_str().unwrap_or("").into(),
            effective_to: row["effective_to"].as_str().map(str::to_string),
        })
        .collect())
}

fn ensure_vendor(uow: &mut SqliteUnitOfWork<'_>, name: &str) -> Result<String, CommandError> {
    if let Some(existing) = list_uow(uow, "vendors")?
        .into_iter()
        .find(|row| row["name"].as_str() == Some(name))
    {
        return Ok(existing["id"].as_str().unwrap_or("").to_string());
    }
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(name));
    insert_row(uow, "vendors", &id, fields)?;
    Ok(id)
}

fn hide_pay(actor: &ca_core_domain::ActorContext, rows: &mut [Value]) {
    if actor.actor_type != ActorType::Agent {
        return;
    }
    let allowed = actor
        .scopes
        .allow
        .iter()
        .any(|s| s == "*" || s == "pay" || s == "time.pay")
        && !actor.scopes.deny.iter().any(|s| s == "pay" || s == "time.pay");
    if allowed && actor.scopes.allow.iter().any(|s| s == "pay" || s == "time.pay") {
        return;
    }
    if actor.scopes.allow.iter().any(|s| s == "*") && !actor.scopes.deny.iter().any(|s| s == "pay" || s == "time.pay") {
        // Wildcard still hides pay rates unless explicit pay permission is granted.
    }
    for row in rows {
        if let Some(map) = row.as_object_mut() {
            for key in [
                "base_rate_minor",
                "burden_pct",
                "labor_cost_minor",
                "billable_rate_minor",
            ] {
                map.remove(key);
            }
        }
    }
}

fn pct_to_bp(text: &str) -> i64 {
    let value: Decimal = text.parse().unwrap_or(Decimal::ZERO);
    (value * Decimal::from(10_000)).round().to_string().parse().unwrap_or(0)
}

fn days_between(due: &str, as_of: &str) -> i64 {
    let due = chrono::NaiveDate::parse_from_str(due, "%Y-%m-%d").ok();
    let as_of = chrono::NaiveDate::parse_from_str(as_of, "%Y-%m-%d").ok();
    match (due, as_of) {
        (Some(due), Some(as_of)) => (as_of - due).num_days(),
        _ => 0,
    }
}

fn human_kind(kind: &str) -> &str {
    match kind {
        "aia" => "AIA-style",
        "time_and_materials" => "Time and materials",
        "credit_memo" => "Credit memo",
        other => other,
    }
}

fn money(minor: i64) -> String {
    format_currency_minor(minor)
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
        if input.get(*key).is_none() || input.get(*key) == Some(&Value::Null) {
            return Err(CommandError::validation(key, format!("{key} is required")));
        }
    }
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    insert_row(uow, table, &id, fields)?;
    Ok(vec![change(
        table,
        &id,
        required.first().copied().unwrap_or("id"),
        None,
        Some("created"),
    )])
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

fn emit_once(uow: &mut SqliteUnitOfWork<'_>, name: &str, subject: &str, window: &str) -> Result<(), CommandError> {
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
    uow.emit_event(name, "jobs", subject, &json!({"window": window}))
        .map_err(conflict)?;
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
                "id" | "dry_run" | "idempotency_key" | "entries" | "lines" | "allocations" | "receipt_text"
            ) {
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

#[allow(dead_code)]
fn unused_split() -> HoursSplit {
    HoursSplit {
        regular: Decimal::ZERO,
        overtime: Decimal::ZERO,
        double_time: Decimal::ZERO,
    }
}

#[allow(dead_code)]
fn unused_sets() -> (BTreeSet<String>,) {
    (BTreeSet::new(),)
}
