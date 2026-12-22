//! Phase 2 CRM, jobs, search, import, and stale-lead commands.

use ca_core_domain::{
    ActorType, CompanyTimeZone, job_transition_allowed, normalize_address, normalize_email, normalize_phone,
};
use ca_storage_sqlite::{CompanyScope, SqliteUnitOfWork};
use chrono::{TimeZone, Utc};
use serde_json::{Map, Value, json};

use crate::bus::FieldChange;
use crate::{AppEngine, CommandError};

/// Apply a Phase 2 command inside an open unit of work.
pub fn apply(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "crm.propose_account" | "account.create" => create_account(uow, input),
        "crm.update_account" => update_account(uow, input),
        "crm.delete_account" | "account.delete" => delete_row(uow, "accounts", input),
        "crm.restore_account" => restore_row(uow, "accounts", input),
        "crm.propose_contact" | "contact.create" => create_contact(uow, input),
        "crm.update_contact" => update_contact(uow, input),
        "crm.delete_contact" => delete_row(uow, "contacts", input),
        "crm.restore_contact" => restore_row(uow, "contacts", input),
        "crm.propose_site" | "site.create" => create_site(uow, input),
        "crm.update_site" => update_site(uow, input),
        "crm.delete_site" => delete_row(uow, "sites", input),
        "crm.restore_site" => restore_row(uow, "sites", input),
        "crm.lead_source_create" => create_lead_source(uow, input),
        "crm.propose_lead" | "lead.create" => create_lead(uow, input),
        "crm.update_lead" => update_lead(uow, input),
        "crm.propose_stage_change" | "lead.stage_change" => stage_change(uow, input),
        "crm.propose_task" | "task.create" => create_task(uow, input),
        "crm.complete_task" => complete_task(uow, input),
        "crm.appointment_create" => create_appointment(uow, input),
        "crm.propose_log_communication" | "communication.log" => log_communication(uow, input),
        "crm.draft_follow_up" => draft_follow_up(uow, input),
        "crm.propose_merge" | "crm.merge" => merge_accounts(uow, input),
        "leads.propose_convert_to_job" | "lead.convert_to_job" => convert_lead(uow, input),
        "jobs.propose_create" | "job.create" => create_job(uow, input),
        "jobs.update" => update_job(uow, input),
        "jobs.propose_status_change" | "job.status_change" => job_status_change(uow, input),
        "jobs.delete" => delete_row(uow, "jobs", input),
        "jobs.restore" => restore_row(uow, "jobs", input),
        "crm.site_contact_link" => link_site_contact(uow, input),
        "jobs.contact_link" => link_job_contact(uow, input),
        "jobs.team_link" => link_job_team(uow, input),
        "search.rebuild" => rebuild_search(uow),
        "crm.stale_check" => stale_check(uow),
        "import.commit" => import_commit(uow, input),
        "import.rollback" => import_rollback(uow, input),
        "company.create_additional" => create_additional_company(uow, input),
        other => crate::phase3::apply(uow, other, input),
    }
}

/// Phase 2 queries. Every list is scoped by the actor company.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let scope = scope_of(actor)?;
    let conn = engine.db.conn();
    match name {
        "company.list" => {
            let rows = ca_storage_sqlite::list_companies(conn).map_err(conflict)?;
            Ok(json!(rows))
        }
        "crm.search" | "search.global" => {
            let q = input
                .get("q")
                .or_else(|| input.get("query"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let mut rows = ca_storage_sqlite::search_index(conn, &scope, q).map_err(conflict)?;
            if actor.actor_type == ActorType::Agent {
                rows = filter_search_permissions(actor, rows);
            }
            Ok(crate::phase1::tag_untrusted(Value::Array(rows)))
        }
        "crm.list_accounts" => list_table(conn, &scope, "accounts", actor),
        "crm.get_account" => get_table(conn, &scope, "accounts", input, actor),
        "crm.list_contacts" => list_table(conn, &scope, "contacts", actor),
        "crm.get_contact" => get_table(conn, &scope, "contacts", input, actor),
        "crm.list_sites" => list_sites(conn, &scope, input, actor),
        "crm.get_site" => get_site(conn, &scope, input, actor),
        "crm.list_leads" => list_leads(conn, &scope, input, actor),
        "crm.get_lead" => get_table(conn, &scope, "leads", input, actor),
        "crm.list_pipelines" => list_table(conn, &scope, "pipelines", actor),
        "crm.list_stages" => list_stages(conn, &scope, input),
        "crm.timeline" => timeline(conn, &scope, input),
        "crm.check_duplicates" => duplicates(conn, &scope, input),
        "crm.duplicate_groups" => duplicate_groups(conn, &scope),
        "crm.hierarchy" => hierarchy(conn, &scope),
        "crm.roi" => roi(conn, &scope, input),
        "crm.tasks" => tasks(conn, &scope, actor, input),
        "jobs.list" => list_jobs(conn, &scope, input, actor),
        "jobs.get" => get_table(conn, &scope, "jobs", input, actor),
        "dashboard.widgets" => dashboard(conn, &scope, actor),
        "import.preview" => import_preview(conn, &scope, input),
        other => crate::phase3::run_query(engine, actor, other, input),
    }
}

/// Duplicate warnings for dry-run previews.
pub fn preview_warnings(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Vec<String> {
    let Ok(scope) = scope_of(actor) else {
        return Vec::new();
    };
    if !matches!(
        name,
        "crm.propose_account"
            | "account.create"
            | "crm.propose_contact"
            | "contact.create"
            | "crm.update_account"
            | "crm.update_contact"
    ) {
        return Vec::new();
    }
    let country = ca_storage_sqlite::company_default_country(engine.db.conn());
    let phone = input
        .get("phone_raw")
        .or_else(|| input.get("phone"))
        .and_then(|v| v.as_str())
        .and_then(|v| normalize_phone(v, &country));
    let email = input
        .get("email")
        .or_else(|| input.get("email_normalized"))
        .and_then(|v| v.as_str())
        .and_then(normalize_email);
    let address = input.get("address_line1").and_then(|v| v.as_str()).map(|line1| {
        normalize_address(
            line1,
            input.get("address_line2").and_then(|v| v.as_str()).unwrap_or(""),
            input.get("city").and_then(|v| v.as_str()).unwrap_or(""),
            input.get("region").and_then(|v| v.as_str()).unwrap_or(""),
            input.get("postal_code").and_then(|v| v.as_str()).unwrap_or(""),
            input.get("country").and_then(|v| v.as_str()).unwrap_or(""),
        )
    });
    let exclude = input.get("id").and_then(|v| v.as_str());
    match ca_storage_sqlite::check_duplicates(
        engine.db.conn(),
        &scope,
        phone.as_deref(),
        email.as_deref(),
        address.as_deref(),
        exclude,
    ) {
        Ok(rows) if !rows.is_empty() => vec![format!("duplicate candidates: {}", rows.len())],
        _ => Vec::new(),
    }
}

fn create_account(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let name = req(input, "name")?;
    if let Some(parent) = opt(input, "parent_account_id") {
        prevent_cycle(uow, None, parent)?;
    }
    let id = id_or_new(uow, input);
    let country = ca_storage_sqlite::company_default_country(uow.tx());
    let mut fields = Map::new();
    fields.insert("name".into(), json!(name));
    put_opt(&mut fields, input, "legal_name");
    put_opt(&mut fields, input, "parent_account_id");
    fields.insert(
        "account_type".into(),
        json!(opt(input, "account_type").unwrap_or("other")),
    );
    if let Some(phone) = opt(input, "phone_raw").or_else(|| opt(input, "phone")) {
        fields.insert("phone_raw".into(), json!(phone));
        if let Some(e164) = normalize_phone(phone, &country) {
            fields.insert("phone_e164".into(), json!(e164));
        }
    }
    if let Some(email) = opt(input, "email").or_else(|| opt(input, "email_normalized"))
        && let Some(norm) = normalize_email(email)
    {
        fields.insert("email_normalized".into(), json!(norm));
    }
    put_opt(&mut fields, input, "billing_address_line1");
    put_opt(&mut fields, input, "billing_city");
    put_opt(&mut fields, input, "status");
    put_opt(&mut fields, input, "notes");
    fields.insert("custom_values".into(), json!("{}"));
    uow.insert_synced("accounts", &id, &fields).map_err(conflict)?;
    maybe_duplicate_event(uow, &id, input)?;
    emit(uow, "account.created", "accounts", &id, json!({"name": name}))?;
    Ok(vec![change("accounts", &id, "name", None, Some(name))])
}

fn update_account(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    if let Some(parent) = opt(input, "parent_account_id") {
        prevent_cycle(uow, Some(id), parent)?;
    }
    let country = ca_storage_sqlite::company_default_country(uow.tx());
    let mut fields = Map::new();
    put_opt(&mut fields, input, "name");
    put_opt(&mut fields, input, "legal_name");
    put_opt(&mut fields, input, "parent_account_id");
    put_opt(&mut fields, input, "account_type");
    put_opt(&mut fields, input, "status");
    put_opt(&mut fields, input, "notes");
    if let Some(phone) = opt(input, "phone_raw").or_else(|| opt(input, "phone")) {
        fields.insert("phone_raw".into(), json!(phone));
        fields.insert("phone_e164".into(), json!(normalize_phone(phone, &country)));
    }
    if let Some(email) = opt(input, "email").or_else(|| opt(input, "email_normalized")) {
        fields.insert("email_normalized".into(), json!(normalize_email(email)));
    }
    uow.update_synced("accounts", id, &fields).map_err(conflict)?;
    Ok(vec![change("accounts", id, "name", None, opt(input, "name"))])
}

fn create_contact(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let first = req(input, "first_name")?;
    let last = req(input, "last_name")?;
    let id = id_or_new(uow, input);
    let country = ca_storage_sqlite::company_default_country(uow.tx());
    let mut fields = Map::new();
    fields.insert("first_name".into(), json!(first));
    fields.insert("last_name".into(), json!(last));
    put_opt(&mut fields, input, "account_id");
    put_opt(&mut fields, input, "title");
    put_opt(&mut fields, input, "preferred_channel");
    if let Some(phone) = opt(input, "phone_raw").or_else(|| opt(input, "phone")) {
        fields.insert("phone_raw".into(), json!(phone));
        fields.insert("phone_e164".into(), json!(normalize_phone(phone, &country)));
    }
    if let Some(mobile) = opt(input, "mobile") {
        fields.insert("mobile_e164".into(), json!(normalize_phone(mobile, &country)));
    }
    if let Some(email) = opt(input, "email") {
        fields.insert("email_normalized".into(), json!(normalize_email(email)));
    }
    fields.insert("custom_values".into(), json!("{}"));
    uow.insert_synced("contacts", &id, &fields).map_err(conflict)?;
    maybe_duplicate_event(uow, &id, input)?;
    Ok(vec![change("contacts", &id, "last_name", None, Some(last))])
}

fn update_contact(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let country = ca_storage_sqlite::company_default_country(uow.tx());
    let mut fields = Map::new();
    put_opt(&mut fields, input, "first_name");
    put_opt(&mut fields, input, "last_name");
    put_opt(&mut fields, input, "account_id");
    put_opt(&mut fields, input, "title");
    if let Some(phone) = opt(input, "phone_raw").or_else(|| opt(input, "phone")) {
        fields.insert("phone_raw".into(), json!(phone));
        fields.insert("phone_e164".into(), json!(normalize_phone(phone, &country)));
    }
    if let Some(email) = opt(input, "email") {
        fields.insert("email_normalized".into(), json!(normalize_email(email)));
    }
    uow.update_synced("contacts", id, &fields).map_err(conflict)?;
    Ok(vec![change("contacts", id, "last_name", None, opt(input, "last_name"))])
}

fn create_site(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let account_id = req(input, "account_id")?;
    let name = req(input, "name")?;
    let id = id_or_new(uow, input);
    let address = normalize_address(
        opt(input, "address_line1").unwrap_or(""),
        opt(input, "address_line2").unwrap_or(""),
        opt(input, "city").unwrap_or(""),
        opt(input, "region").unwrap_or(""),
        opt(input, "postal_code").unwrap_or(""),
        opt(input, "country").unwrap_or(""),
    );
    let mut fields = Map::new();
    fields.insert("account_id".into(), json!(account_id));
    fields.insert("name".into(), json!(name));
    put_opt(&mut fields, input, "address_line1");
    put_opt(&mut fields, input, "address_line2");
    put_opt(&mut fields, input, "city");
    put_opt(&mut fields, input, "region");
    put_opt(&mut fields, input, "postal_code");
    put_opt(&mut fields, input, "country");
    fields.insert("address_normalized".into(), json!(address));
    put_opt(&mut fields, input, "gate_code");
    put_opt(&mut fields, input, "access_notes");
    fields.insert("custom_values".into(), json!("{}"));
    uow.insert_synced("sites", &id, &fields).map_err(conflict)?;
    Ok(vec![change("sites", &id, "name", None, Some(name))])
}

fn update_site(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    put_opt(&mut fields, input, "name");
    put_opt(&mut fields, input, "address_line1");
    put_opt(&mut fields, input, "city");
    if input.get("address_line1").is_some() || input.get("city").is_some() {
        let current = uow
            .load_synced("sites", id)
            .map_err(conflict)?
            .ok_or_else(|| CommandError::not_found("site"))?;
        let address = normalize_address(
            opt(input, "address_line1").unwrap_or(current.get("address_line1").and_then(|v| v.as_str()).unwrap_or("")),
            current.get("address_line2").and_then(|v| v.as_str()).unwrap_or(""),
            opt(input, "city").unwrap_or(current.get("city").and_then(|v| v.as_str()).unwrap_or("")),
            current.get("region").and_then(|v| v.as_str()).unwrap_or(""),
            current.get("postal_code").and_then(|v| v.as_str()).unwrap_or(""),
            current.get("country").and_then(|v| v.as_str()).unwrap_or(""),
        );
        fields.insert("address_normalized".into(), json!(address));
    }
    uow.update_synced("sites", id, &fields).map_err(conflict)?;
    Ok(vec![change("sites", id, "name", None, opt(input, "name"))])
}

fn create_lead_source(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let name = req(input, "name")?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(name));
    fields.insert("cost_model".into(), json!(opt(input, "cost_model").unwrap_or("none")));
    if let Some(cost) = input.get("monthly_cost_minor").and_then(|v| v.as_i64()) {
        fields.insert("monthly_cost_minor".into(), json!(cost));
    }
    uow.insert_synced("lead_sources", &id, &fields).map_err(conflict)?;
    Ok(vec![change("lead_sources", &id, "name", None, Some(name))])
}

fn create_lead(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let title = req(input, "title")?;
    let id = id_or_new(uow, input);
    let (pipeline_id, stage_id) = default_pipeline_stage(uow)?;
    let pipeline = opt(input, "pipeline_id").unwrap_or(&pipeline_id);
    let stage = opt(input, "stage_id").unwrap_or(&stage_id);
    let mut fields = Map::new();
    fields.insert("pipeline_id".into(), json!(pipeline));
    fields.insert("stage_id".into(), json!(stage));
    fields.insert("title".into(), json!(title));
    put_opt(&mut fields, input, "account_id");
    put_opt(&mut fields, input, "contact_id");
    put_opt(&mut fields, input, "site_id");
    put_opt(&mut fields, input, "lead_source_id");
    if let Some(value) = input.get("estimated_value_minor").and_then(|v| v.as_i64()) {
        fields.insert("estimated_value_minor".into(), json!(value));
    }
    fields.insert("currency".into(), json!(opt(input, "currency").unwrap_or("USD")));
    put_opt(&mut fields, input, "owner_user_id");
    fields.insert("last_activity_at".into(), json!(uow.now_rfc3339()));
    fields.insert("custom_values".into(), json!("{}"));
    uow.insert_synced("leads", &id, &fields).map_err(conflict)?;
    let hist = new_id(uow);
    uow.append_lead_stage_history(&hist, &id, None, stage)
        .map_err(conflict)?;
    emit(
        uow,
        "lead.created",
        "leads",
        &id,
        json!({"title": title, "stage_id": stage}),
    )?;
    Ok(vec![change("leads", &id, "title", None, Some(title))])
}

fn update_lead(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    put_opt(&mut fields, input, "title");
    put_opt(&mut fields, input, "account_id");
    put_opt(&mut fields, input, "contact_id");
    put_opt(&mut fields, input, "site_id");
    put_opt(&mut fields, input, "lost_reason");
    if let Some(value) = input.get("estimated_value_minor").and_then(|v| v.as_i64()) {
        fields.insert("estimated_value_minor".into(), json!(value));
    }
    fields.insert("last_activity_at".into(), json!(uow.now_rfc3339()));
    uow.update_synced("leads", id, &fields).map_err(conflict)?;
    Ok(vec![change("leads", id, "title", None, opt(input, "title"))])
}

fn stage_change(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let to_stage = req(input, "stage_id")?;
    let current = uow
        .load_synced("leads", id)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found("lead not found"))?;
    let from = current
        .get("stage_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut fields = Map::new();
    fields.insert("stage_id".into(), json!(to_stage));
    fields.insert("last_activity_at".into(), json!(uow.now_rfc3339()));
    fields.insert("stale_episode".into(), json!(0));
    if let Some(reason) = opt(input, "lost_reason") {
        fields.insert("lost_reason".into(), json!(reason));
    }
    uow.update_synced("leads", id, &fields).map_err(conflict)?;
    let hist = new_id(uow);
    uow.append_lead_stage_history(&hist, id, Some(&from), to_stage)
        .map_err(conflict)?;
    let kind = stage_kind(uow, to_stage)?;
    emit(
        uow,
        "lead.stage_changed",
        "leads",
        id,
        json!({"from_stage_id": from, "to_stage_id": to_stage}),
    )?;
    if kind == "won" {
        emit(uow, "lead.won", "leads", id, json!({"stage_id": to_stage}))?;
    }
    if kind == "lost" {
        emit(uow, "lead.lost", "leads", id, json!({"stage_id": to_stage}))?;
    }
    Ok(vec![change("leads", id, "stage_id", Some(&from), Some(to_stage))])
}

fn create_task(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let title = req(input, "title")?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("title".into(), json!(title));
    put_opt(&mut fields, input, "description");
    put_opt(&mut fields, input, "due_at");
    put_opt(&mut fields, input, "assigned_user_id");
    put_opt(&mut fields, input, "related_table");
    put_opt(&mut fields, input, "related_id");
    fields.insert("status".into(), json!("open"));
    fields.insert("priority".into(), json!(opt(input, "priority").unwrap_or("normal")));
    fields.insert(
        "task_kind".into(),
        json!(opt(input, "task_kind").unwrap_or("follow_up")),
    );
    put_opt(&mut fields, input, "stale_lead_id");
    uow.insert_synced("tasks", &id, &fields).map_err(conflict)?;
    Ok(vec![change("tasks", &id, "title", None, Some(title))])
}

fn complete_task(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("done"));
    uow.update_synced("tasks", id, &fields).map_err(conflict)?;
    Ok(vec![change("tasks", id, "status", Some("open"), Some("done"))])
}

fn create_appointment(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let site_id = req(input, "site_id")?;
    let starts = req(input, "starts_at")?;
    let ends = req(input, "ends_at")?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("site_id".into(), json!(site_id));
    fields.insert("starts_at".into(), json!(starts));
    fields.insert("ends_at".into(), json!(ends));
    put_opt(&mut fields, input, "lead_id");
    put_opt(&mut fields, input, "job_id");
    put_opt(&mut fields, input, "assigned_user_id");
    put_opt(&mut fields, input, "notes");
    fields.insert("status".into(), json!("scheduled"));
    uow.insert_synced("appointments", &id, &fields).map_err(conflict)?;
    Ok(vec![change("appointments", &id, "starts_at", None, Some(starts))])
}

fn log_communication(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let channel = req(input, "channel")?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("channel".into(), json!(channel));
    fields.insert("direction".into(), json!(opt(input, "direction").unwrap_or("internal")));
    put_opt(&mut fields, input, "subject");
    put_opt(&mut fields, input, "body");
    fields.insert(
        "occurred_at".into(),
        json!(opt(input, "occurred_at").unwrap_or(&uow.now_rfc3339())),
    );
    put_opt(&mut fields, input, "account_id");
    put_opt(&mut fields, input, "contact_id");
    put_opt(&mut fields, input, "lead_id");
    put_opt(&mut fields, input, "job_id");
    fields.insert("draft".into(), json!(0));
    uow.insert_synced("communications", &id, &fields).map_err(conflict)?;
    if let Some(lead_id) = opt(input, "lead_id") {
        let mut touch = Map::new();
        touch.insert("last_activity_at".into(), json!(uow.now_rfc3339()));
        let _ = uow.update_synced("leads", lead_id, &touch);
    }
    Ok(vec![change("communications", &id, "channel", None, Some(channel))])
}

fn draft_follow_up(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let mut draft = input.clone();
    if let Some(map) = draft.as_object_mut() {
        map.insert("channel".into(), json!(opt(input, "channel").unwrap_or("email")));
        map.insert("direction".into(), json!("out"));
    }
    let changes = log_communication(uow, &draft)?;
    if let Some(id) = changes.first().map(|c| c.row_id.clone()) {
        let mut fields = Map::new();
        fields.insert("draft".into(), json!(1));
        uow.update_synced("communications", &id, &fields).map_err(conflict)?;
    }
    Ok(changes)
}

fn merge_accounts(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let surviving = req(input, "surviving_id")?;
    let duplicate = req(input, "duplicate_id")?;
    if surviving == duplicate {
        return Err(CommandError::validation(
            "duplicate_id",
            "cannot merge a record into itself",
        ));
    }
    re_point(uow, "contacts", "account_id", duplicate, surviving)?;
    re_point(uow, "sites", "account_id", duplicate, surviving)?;
    re_point(uow, "leads", "account_id", duplicate, surviving)?;
    re_point(uow, "jobs", "account_id", duplicate, surviving)?;
    re_point(uow, "communications", "account_id", duplicate, surviving)?;
    uow.soft_delete_synced("accounts", duplicate).map_err(conflict)?;
    Ok(vec![change("accounts", duplicate, "deleted_at", None, Some(surviving))])
}

fn convert_lead(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let lead_id = req(input, "id")?;
    let lead = uow
        .load_synced("leads", lead_id)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found("lead not found"))?;
    let stage_id = lead.get("stage_id").and_then(|v| v.as_str()).unwrap_or("");
    if stage_kind(uow, stage_id)? != "won" {
        return Err(CommandError::validation(
            "stage_id",
            "only a Won lead can convert to a job",
        ));
    }
    let mut account_id = lead.get("account_id").and_then(|v| v.as_str()).map(str::to_string);
    if account_id.is_none() {
        let created = create_account(
            uow,
            &json!({"name": lead.get("title").and_then(|v| v.as_str()).unwrap_or("Client")}),
        )?;
        account_id = created.first().map(|c| c.row_id.clone());
    }
    let account_id = account_id.ok_or_else(|| CommandError::conflict("account missing"))?;
    let job_number = if let Some(existing) = opt(input, "job_number") {
        existing.to_string()
    } else {
        ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "job").map_err(conflict)?
    };
    let job_id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("job_number".into(), json!(job_number));
    fields.insert(
        "name".into(),
        json!(lead.get("title").and_then(|v| v.as_str()).unwrap_or("Job")),
    );
    fields.insert("account_id".into(), json!(account_id));
    if let Some(site) = lead.get("site_id").and_then(|v| v.as_str()) {
        fields.insert("site_id".into(), json!(site));
    }
    if let Some(contact) = lead.get("contact_id").and_then(|v| v.as_str()) {
        fields.insert("primary_contact_id".into(), json!(contact));
    }
    fields.insert("status".into(), json!("estimating"));
    fields.insert("job_type".into(), json!("general"));
    fields.insert(
        "contract_value_minor".into(),
        json!(lead.get("estimated_value_minor").and_then(|v| v.as_i64()).unwrap_or(0)),
    );
    fields.insert("currency".into(), json!("USD"));
    fields.insert("custom_values".into(), json!("{}"));
    uow.insert_synced("jobs", &job_id, &fields).map_err(conflict)?;
    let hist = new_id(uow);
    uow.append_job_status_history(&hist, &job_id, None, "estimating")
        .map_err(conflict)?;
    let mut lead_fields = Map::new();
    lead_fields.insert("won_job_id".into(), json!(job_id.clone()));
    lead_fields.insert("account_id".into(), json!(account_id));
    uow.update_synced("leads", lead_id, &lead_fields).map_err(conflict)?;
    re_point(uow, "communications", "lead_id", lead_id, lead_id)?;
    uow.pin_lead_communications(lead_id, &job_id).map_err(conflict)?;
    crate::phase4::ensure_job_folders(uow, &job_id)?;
    emit(
        uow,
        "job.created",
        "jobs",
        &job_id,
        json!({"job_number": job_number, "lead_id": lead_id}),
    )?;
    Ok(vec![change("jobs", &job_id, "job_number", None, Some(&job_number))])
}

fn create_job(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let name = req(input, "name")?;
    let account_id = req(input, "account_id")?;
    let id = id_or_new(uow, input);
    let job_number = if let Some(existing) = opt(input, "job_number") {
        existing.to_string()
    } else {
        ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "job").map_err(conflict)?
    };
    let mut fields = Map::new();
    fields.insert("job_number".into(), json!(job_number.clone()));
    fields.insert("name".into(), json!(name));
    fields.insert("account_id".into(), json!(account_id));
    put_opt(&mut fields, input, "site_id");
    put_opt(&mut fields, input, "primary_contact_id");
    put_opt(&mut fields, input, "branch_id");
    fields.insert("job_type".into(), json!(opt(input, "job_type").unwrap_or("general")));
    fields.insert("status".into(), json!(opt(input, "status").unwrap_or("lead")));
    put_opt(&mut fields, input, "start_date");
    put_opt(&mut fields, input, "end_date");
    fields.insert(
        "contract_value_minor".into(),
        json!(input.get("contract_value_minor").and_then(|v| v.as_i64()).unwrap_or(0)),
    );
    fields.insert("currency".into(), json!(opt(input, "currency").unwrap_or("USD")));
    put_opt(&mut fields, input, "description");
    fields.insert("custom_values".into(), json!("{}"));
    uow.insert_synced("jobs", &id, &fields).map_err(conflict)?;
    let hist = new_id(uow);
    let status = opt(input, "status").unwrap_or("lead");
    uow.append_job_status_history(&hist, &id, None, status)
        .map_err(conflict)?;
    crate::phase4::ensure_job_folders(uow, &id)?;
    emit(
        uow,
        "job.created",
        "jobs",
        &id,
        json!({"name": name, "job_number": job_number}),
    )?;
    Ok(vec![change("jobs", &id, "name", None, Some(name))])
}

fn update_job(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    put_opt(&mut fields, input, "name");
    put_opt(&mut fields, input, "description");
    put_opt(&mut fields, input, "site_id");
    put_opt(&mut fields, input, "start_date");
    put_opt(&mut fields, input, "end_date");
    uow.update_synced("jobs", id, &fields).map_err(conflict)?;
    Ok(vec![change("jobs", id, "name", None, opt(input, "name"))])
}

fn job_status_change(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let to = req(input, "status")?;
    let current = uow
        .load_synced("jobs", id)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found("job not found"))?;
    let from = current.get("status").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let allowed = match crate::phase7::workflow_transition_allowed(uow, "jobs", &from, to) {
        Ok(Some(ok)) => ok,
        Ok(None) => job_transition_allowed(&from, to),
        Err(err) => return Err(err),
    };
    if !allowed {
        return Err(CommandError::validation(
            "status",
            format!("cannot move job from {from} to {to}"),
        ));
    }
    let mut fields = Map::new();
    fields.insert("status".into(), json!(to));
    uow.update_synced("jobs", id, &fields).map_err(conflict)?;
    let hist = new_id(uow);
    uow.append_job_status_history(&hist, id, Some(&from), to)
        .map_err(conflict)?;
    emit(uow, "job.status_changed", "jobs", id, json!({"from": from, "to": to}))?;
    Ok(vec![change("jobs", id, "status", Some(&from), Some(to))])
}

fn link_site_contact(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("site_id".into(), json!(req(input, "site_id")?));
    fields.insert("contact_id".into(), json!(req(input, "contact_id")?));
    fields.insert("role".into(), json!(opt(input, "role").unwrap_or("contact")));
    uow.insert_synced("site_contacts", &id, &fields).map_err(conflict)?;
    Ok(vec![change("site_contacts", &id, "role", None, Some("contact"))])
}

fn link_job_contact(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("job_id".into(), json!(req(input, "job_id")?));
    fields.insert("contact_id".into(), json!(req(input, "contact_id")?));
    fields.insert("role".into(), json!(opt(input, "role").unwrap_or("contact")));
    uow.insert_synced("job_contacts", &id, &fields).map_err(conflict)?;
    Ok(vec![change("job_contacts", &id, "role", None, Some("contact"))])
}

fn link_job_team(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("job_id".into(), json!(req(input, "job_id")?));
    fields.insert("user_id".into(), json!(req(input, "user_id")?));
    fields.insert("role".into(), json!(opt(input, "role").unwrap_or("member")));
    uow.insert_synced("job_team", &id, &fields).map_err(conflict)?;
    Ok(vec![change("job_team", &id, "role", None, Some("member"))])
}

fn rebuild_search(uow: &mut SqliteUnitOfWork<'_>) -> Result<Vec<FieldChange>, CommandError> {
    let scope = CompanyScope::new(uow.actor().company_id.to_canonical()).map_err(conflict)?;
    let count = ca_storage_sqlite::rebuild_search_index(uow.tx(), &scope).map_err(conflict)?;
    Ok(vec![change(
        "search_index",
        "rebuild",
        "count",
        None,
        Some(&count.to_string()),
    )])
}

fn stale_check(uow: &mut SqliteUnitOfWork<'_>) -> Result<Vec<FieldChange>, CommandError> {
    let tz_name = uow.company_time_zone().map_err(conflict)?;
    let tz = CompanyTimeZone::parse(&tz_name).map_err(|e| CommandError::validation("time_zone", e.to_string()))?;
    let now = Utc
        .timestamp_millis_opt(chrono_now_ms(uow))
        .single()
        .unwrap_or_else(Utc::now);
    let today = tz.local_date(now);
    let flagged = uow.stale_lead_rows().map_err(conflict)?;
    let mut changes = Vec::new();
    for (id, title, last, episode, stale_days, kind) in flagged {
        if kind != "open" {
            continue;
        }
        let Some(days) = stale_days else { continue };
        let last_date = last
            .as_deref()
            .and_then(|v| v.get(0..10))
            .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
            .unwrap_or(today);
        if (today - last_date).num_days() < days {
            continue;
        }
        if episode > 0 {
            continue;
        }
        let mut fields = Map::new();
        fields.insert("stale_episode".into(), json!(1));
        uow.update_synced("leads", &id, &fields).map_err(conflict)?;
        let task_id = new_id(uow);
        let mut task = Map::new();
        task.insert("title".into(), json!(format!("Follow up: {title}")));
        task.insert("task_kind".into(), json!("follow_up"));
        task.insert("status".into(), json!("open"));
        task.insert("priority".into(), json!("high"));
        task.insert("related_table".into(), json!("leads"));
        task.insert("related_id".into(), json!(id.clone()));
        task.insert("stale_lead_id".into(), json!(id.clone()));
        if uow.insert_synced("tasks", &task_id, &task).is_ok() {
            changes.push(change("tasks", &task_id, "title", None, Some("Follow up")));
        }
        emit(
            uow,
            "lead.stale",
            "leads",
            &id,
            json!({"title": title, "stale_after_days": days}),
        )?;
        emit(uow, "task.overdue", "tasks", &task_id, json!({"lead_id": id}))?;
    }
    Ok(changes)
}

fn import_commit(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let kind = req(input, "kind")?;
    let rows = input
        .get("rows")
        .and_then(|v| v.as_array())
        .ok_or_else(|| CommandError::validation("rows", "rows array is required"))?;
    let batch_id = id_or_new(uow, input);
    let mut report = Vec::new();
    let mut errors = 0i64;
    let mut created = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        match import_one(uow, kind, row) {
            Ok(id) => {
                created.push((kind_table(kind), id.clone()));
                report.push(json!({"row": index, "ok": true, "id": id}));
            }
            Err(err) => {
                errors += 1;
                report.push(json!({"row": index, "ok": false, "error": err.message}));
            }
        }
    }
    if errors > 0 && input.get("allow_partial").and_then(|v| v.as_bool()) != Some(true) {
        return Err(CommandError::validation(
            "rows",
            format!("import failed with {errors} bad rows; no partial commit"),
        ));
    }
    let mut fields = Map::new();
    fields.insert("kind".into(), json!(kind));
    fields.insert("status".into(), json!("committed"));
    fields.insert("row_count".into(), json!(rows.len() as i64));
    fields.insert("error_count".into(), json!(errors));
    fields.insert("report_json".into(), json!(Value::Array(report.clone()).to_string()));
    uow.insert_synced("import_batches", &batch_id, &fields)
        .map_err(conflict)?;
    for (table, row_id) in created {
        let row_pk = new_id(uow);
        uow.insert_import_row(&row_pk, &batch_id, table, &row_id)
            .map_err(conflict)?;
    }
    Ok(vec![change(
        "import_batches",
        &batch_id,
        "status",
        None,
        Some("committed"),
    )])
}

fn import_one(uow: &mut SqliteUnitOfWork<'_>, kind: &str, row: &Value) -> Result<String, CommandError> {
    match kind {
        "clients" => {
            let changes = create_account(uow, row)?;
            Ok(changes[0].row_id.clone())
        }
        "contacts" => {
            let changes = create_contact(uow, row)?;
            Ok(changes[0].row_id.clone())
        }
        "jobs" => {
            let mut payload = row.clone();
            if payload.get("account_id").is_none()
                && let Some(name) = payload.get("account_name").and_then(|v| v.as_str())
            {
                let account = find_account_by_name(uow, name)?;
                if let Some(map) = payload.as_object_mut() {
                    map.insert("account_id".into(), json!(account));
                }
            }
            let changes = create_job(uow, &payload)?;
            Ok(changes[0].row_id.clone())
        }
        "estimates" => import_estimate(uow, row),
        "history" => {
            let changes = log_communication(uow, row)?;
            Ok(changes[0].row_id.clone())
        }
        other => Err(CommandError::validation(
            "kind",
            format!("unsupported import kind {other}"),
        )),
    }
}

fn import_estimate(uow: &mut SqliteUnitOfWork<'_>, row: &Value) -> Result<String, CommandError> {
    let number = req(row, "estimate_number")?;
    let title = req(row, "title")?;
    if uow.estimate_id_by_number(number).map_err(conflict)?.is_some() {
        return Err(CommandError::conflict("estimate number already exists"));
    }
    let id = new_id(uow);
    let total = row.get("total_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    uow.insert_imported_estimate(&id, number, title, total)
        .map_err(conflict)?;
    if let Some(lines) = row.get("lines").and_then(|v| v.as_array()) {
        for (i, line) in lines.iter().enumerate() {
            let mut fields = Map::new();
            fields.insert("estimate_id".into(), json!(id.clone()));
            fields.insert(
                "description".into(),
                json!(line.get("description").and_then(|v| v.as_str()).unwrap_or("Line")),
            );
            fields.insert(
                "quantity".into(),
                json!(line.get("quantity").and_then(|v| v.as_str()).unwrap_or("1")),
            );
            fields.insert(
                "unit".into(),
                json!(line.get("unit").and_then(|v| v.as_str()).unwrap_or("ea")),
            );
            fields.insert(
                "unit_price_minor".into(),
                json!(line.get("unit_price_minor").and_then(|v| v.as_i64()).unwrap_or(0)),
            );
            fields.insert(
                "line_total_minor".into(),
                json!(line.get("line_total_minor").and_then(|v| v.as_i64()).unwrap_or(0)),
            );
            fields.insert("sort_order".into(), json!(i as i64));
            uow.insert_synced("estimate_lines", &new_id(uow), &fields)
                .map_err(conflict)?;
        }
    }
    Ok(id)
}

fn import_rollback(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let batch_id = req(input, "id")?;
    let items = uow.list_import_rows(batch_id).map_err(conflict)?;
    for (table, row_id) in items {
        if table == "estimates" {
            uow.soft_delete_estimate(&row_id).map_err(conflict)?;
        } else {
            let _ = uow.soft_delete_synced(&table, &row_id);
        }
    }
    let mut fields = Map::new();
    fields.insert("status".into(), json!("rolled_back"));
    uow.update_synced("import_batches", batch_id, &fields)
        .map_err(conflict)?;
    Ok(vec![change(
        "import_batches",
        batch_id,
        "status",
        Some("committed"),
        Some("rolled_back"),
    )])
}

fn create_additional_company(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type != ActorType::Human {
        return Err(CommandError::forbidden("human admin required"));
    }
    let id = id_or_new(uow, input);
    let name = req(input, "name")?;
    let tz = opt(input, "time_zone").unwrap_or("America/Phoenix");
    uow.insert_company(&ca_storage_sqlite::CompanyRow {
        id: id.clone(),
        name: name.into(),
        legal_name: None,
        default_currency: "USD".into(),
        time_zone: tz.into(),
        row_version: 1,
        hlc_ts: String::new(),
        deleted_at: None,
        approval_status: "approved".into(),
    })
    .map_err(conflict)?;
    Ok(vec![change("companies", &id, "name", None, Some(name))])
}

fn delete_row(uow: &mut SqliteUnitOfWork<'_>, table: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    uow.soft_delete_synced(table, id).map_err(conflict)?;
    Ok(vec![change(table, id, "deleted_at", None, Some("set"))])
}

fn restore_row(uow: &mut SqliteUnitOfWork<'_>, table: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    uow.restore_synced(table, id).map_err(conflict)?;
    Ok(vec![change(table, id, "deleted_at", Some("set"), None)])
}

fn list_table(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    actor: &ca_core_domain::ActorContext,
) -> Result<Value, CommandError> {
    let mut rows = ca_storage_sqlite::list_rows(conn, scope, table, "", &[]).map_err(conflict)?;
    hide_sensitive(actor, table, &mut rows);
    Ok(crate::phase1::tag_untrusted(Value::Array(rows)))
}

fn get_table(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    input: &Value,
    actor: &ca_core_domain::ActorContext,
) -> Result<Value, CommandError> {
    let id = req(input, "id")?;
    let mut row = ca_storage_sqlite::get_row(conn, scope, table, id)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found(format!("{table} not found")))?;
    if let Some(map) = row.as_object_mut() {
        hide_sensitive_row(actor, table, map);
    }
    Ok(crate::phase1::tag_untrusted(row))
}

fn list_sites(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
    actor: &ca_core_domain::ActorContext,
) -> Result<Value, CommandError> {
    let extra = if input.get("account_id").and_then(|v| v.as_str()).is_some() {
        "AND account_id = ?2"
    } else {
        ""
    };
    let account = input.get("account_id").and_then(|v| v.as_str()).unwrap_or("");
    let mut rows = if extra.is_empty() {
        ca_storage_sqlite::list_rows(conn, scope, "sites", "", &[]).map_err(conflict)?
    } else {
        ca_storage_sqlite::list_rows_eq(conn, scope, "sites", "account_id", account).map_err(conflict)?
    };
    hide_sensitive(actor, "sites", &mut rows);
    Ok(crate::phase1::tag_untrusted(Value::Array(rows)))
}

fn get_site(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
    actor: &ca_core_domain::ActorContext,
) -> Result<Value, CommandError> {
    get_table(conn, scope, "sites", input, actor)
}

fn list_leads(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
    actor: &ca_core_domain::ActorContext,
) -> Result<Value, CommandError> {
    let mut rows = ca_storage_sqlite::list_rows(conn, scope, "leads", "", &[]).map_err(conflict)?;
    if actor.actor_type != ActorType::Human {
        rows.retain(|row| row["approval_status"] == "approved");
    }
    if let Some(stage) = input.get("stage_id").and_then(|v| v.as_str()) {
        rows.retain(|row| row["stage_id"] == stage);
    }
    if let Some(owner) = input.get("owner_user_id").and_then(|v| v.as_str()) {
        rows.retain(|row| row["owner_user_id"] == owner);
    }
    if input.get("stale").and_then(|v| v.as_bool()) == Some(true) {
        rows.retain(|row| row["stale_episode"].as_i64().unwrap_or(0) > 0);
    }
    Ok(crate::phase1::tag_untrusted(Value::Array(rows)))
}

fn list_stages(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let pipeline = input.get("pipeline_id").and_then(|v| v.as_str()).unwrap_or("");
    let mut rows = if pipeline.is_empty() {
        ca_storage_sqlite::list_rows(conn, scope, "pipeline_stages", "", &[]).map_err(conflict)?
    } else {
        ca_storage_sqlite::list_rows_eq(conn, scope, "pipeline_stages", "pipeline_id", pipeline).map_err(conflict)?
    };
    rows.sort_by(|left, right| {
        left["sort_order"]
            .as_i64()
            .unwrap_or(0)
            .cmp(&right["sort_order"].as_i64().unwrap_or(0))
            .then_with(|| text_cmp(&left["name"], &right["name"]))
    });
    Ok(Value::Array(rows))
}

fn text_cmp(left: &Value, right: &Value) -> std::cmp::Ordering {
    left.as_str().unwrap_or("").cmp(right.as_str().unwrap_or(""))
}

fn timeline(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, input: &Value) -> Result<Value, CommandError> {
    let mut rows = ca_storage_sqlite::list_rows(conn, scope, "communications", "", &[]).map_err(conflict)?;
    if let Some(account) = input.get("account_id").and_then(|v| v.as_str()) {
        rows.retain(|row| row["account_id"] == account);
    }
    if let Some(job) = input.get("job_id").and_then(|v| v.as_str()) {
        rows.retain(|row| row["job_id"] == job);
    }
    if let Some(lead) = input.get("lead_id").and_then(|v| v.as_str()) {
        rows.retain(|row| row["lead_id"] == lead);
    }
    Ok(crate::phase1::tag_untrusted(Value::Array(rows)))
}

fn duplicates(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let country = ca_storage_sqlite::company_default_country(conn);
    let phone = input
        .get("phone")
        .and_then(|v| v.as_str())
        .and_then(|v| normalize_phone(v, &country));
    let email = input.get("email").and_then(|v| v.as_str()).and_then(normalize_email);
    let address = input.get("address").and_then(|v| v.as_str()).map(|v| v.to_string());
    let rows = ca_storage_sqlite::check_duplicates(
        conn,
        scope,
        phone.as_deref(),
        email.as_deref(),
        address.as_deref(),
        input.get("exclude_id").and_then(|v| v.as_str()),
    )
    .map_err(conflict)?;
    Ok(json!({"matches": rows}))
}

fn duplicate_groups(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Value, CommandError> {
    let accounts = ca_storage_sqlite::list_rows(conn, scope, "accounts", "", &[]).map_err(conflict)?;
    let mut groups = Vec::new();
    for account in &accounts {
        let matches = ca_storage_sqlite::check_duplicates(
            conn,
            scope,
            account["phone_e164"].as_str(),
            account["email_normalized"].as_str(),
            None,
            account["id"].as_str(),
        )
        .map_err(conflict)?;
        if !matches.is_empty() {
            groups.push(json!({"account": account, "matches": matches}));
        }
    }
    Ok(Value::Array(groups))
}

fn hierarchy(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Value, CommandError> {
    let accounts = ca_storage_sqlite::list_rows(conn, scope, "accounts", "", &[]).map_err(conflict)?;
    let sites = ca_storage_sqlite::list_rows(conn, scope, "sites", "", &[]).map_err(conflict)?;
    let contacts = ca_storage_sqlite::list_rows(conn, scope, "contacts", "", &[]).map_err(conflict)?;
    let jobs = ca_storage_sqlite::list_rows(conn, scope, "jobs", "", &[]).map_err(conflict)?;
    Ok(json!({"accounts": accounts, "sites": sites, "contacts": contacts, "jobs": jobs}))
}

fn roi(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, input: &Value) -> Result<Value, CommandError> {
    let sources = ca_storage_sqlite::list_rows(conn, scope, "lead_sources", "", &[]).map_err(conflict)?;
    let leads = ca_storage_sqlite::list_rows(conn, scope, "leads", "", &[]).map_err(conflict)?;
    let stages = ca_storage_sqlite::list_rows(conn, scope, "pipeline_stages", "", &[]).map_err(conflict)?;
    let from = input.get("from").and_then(|v| v.as_str()).unwrap_or("0000-01-01");
    let to = input.get("to").and_then(|v| v.as_str()).unwrap_or("9999-12-31");
    let mut out = Vec::new();
    for source in sources {
        let sid = source["id"].as_str().unwrap_or("");
        let related: Vec<_> = leads
            .iter()
            .filter(|lead| {
                lead["lead_source_id"] == sid
                    && lead["approval_status"] == "approved"
                    && lead["created_at"].as_str().unwrap_or("") >= from
                    && lead["created_at"].as_str().unwrap_or("") <= to
            })
            .collect();
        let wins = related
            .iter()
            .filter(|lead| {
                stages
                    .iter()
                    .any(|stage| stage["id"] == lead["stage_id"] && stage["stage_kind"] == "won")
            })
            .count();
        let won_value: i64 = related
            .iter()
            .filter(|lead| lead["won_job_id"].as_str().is_some())
            .map(|lead| lead["estimated_value_minor"].as_i64().unwrap_or(0))
            .sum();
        let count = related.len() as i64;
        let win_rate_bp = if count == 0 { 0 } else { (wins as i64 * 10_000) / count };
        out.push(json!({
            "source_id": sid,
            "name": source["name"],
            "leads": count,
            "wins": wins,
            "win_rate_bp": win_rate_bp,
            "won_value_minor": won_value,
            "monthly_cost_minor": source["monthly_cost_minor"]
        }));
    }
    Ok(Value::Array(out))
}

fn tasks(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut rows = ca_storage_sqlite::list_rows(conn, scope, "tasks", "", &[]).map_err(conflict)?;
    let queue = input.get("queue").and_then(|v| v.as_str()).unwrap_or("mine");
    let today = Utc::now().date_naive().to_string();
    match queue {
        "mine" => rows.retain(|row| {
            row["assigned_user_id"] == actor.actor_id.to_canonical() || row["assigned_user_id"].is_null()
        }),
        "overdue" => {
            rows.retain(|row| row["status"] == "open" && row["due_at"].as_str().unwrap_or("9999") < today.as_str())
        }
        "today" => rows.retain(|row| row["due_at"].as_str().unwrap_or("").starts_with(&today)),
        "visits" => rows.retain(|row| row["task_kind"] == "site_visit"),
        _ => {}
    }
    Ok(Value::Array(rows))
}

fn list_jobs(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
    actor: &ca_core_domain::ActorContext,
) -> Result<Value, CommandError> {
    let mut rows = ca_storage_sqlite::list_rows(conn, scope, "jobs", "", &[]).map_err(conflict)?;
    if let Some(status) = input.get("status").and_then(|v| v.as_str()).filter(|v| !v.is_empty()) {
        rows.retain(|row| row["status"] == status);
    }
    if let Some(account) = input.get("account_id").and_then(|v| v.as_str()) {
        rows.retain(|row| row["account_id"] == account);
    }
    hide_sensitive(actor, "jobs", &mut rows);
    Ok(crate::phase1::tag_untrusted(Value::Array(rows)))
}

fn dashboard(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    actor: &ca_core_domain::ActorContext,
) -> Result<Value, CommandError> {
    let leads = list_leads(conn, scope, &json!({}), actor)?;
    let jobs = ca_storage_sqlite::list_rows(conn, scope, "jobs", "", &[]).map_err(conflict)?;
    let tasks = ca_storage_sqlite::list_rows(conn, scope, "tasks", "AND status = 'open'", &[]).map_err(conflict)?;
    let comms = ca_storage_sqlite::list_rows(conn, scope, "communications", "", &[]).map_err(conflict)?;
    let active_jobs = jobs
        .iter()
        .filter(|job| !matches!(job["status"].as_str(), Some("closed" | "cancelled" | "complete")))
        .count();
    Ok(json!({
        "open_leads": leads.as_array().map(|a| a.len()).unwrap_or(0),
        "follow_ups_due": tasks.len(),
        "active_jobs": active_jobs,
        "recent_activity": comms.into_iter().take(8).collect::<Vec<_>>()
    }))
}

fn import_preview(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let _ = (conn, scope);
    let rows = input
        .get("rows")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(json!({"rows": rows, "count": rows.len(), "dry_run": true}))
}

fn hide_sensitive(actor: &ca_core_domain::ActorContext, table: &str, rows: &mut [Value]) {
    for row in rows {
        if let Some(map) = row.as_object_mut() {
            hide_sensitive_row(actor, table, map);
        }
    }
}

fn hide_sensitive_row(actor: &ca_core_domain::ActorContext, table: &str, map: &mut Map<String, Value>) {
    if actor.actor_type == ActorType::Agent
        && table == "sites"
        && !actor.scopes.allow.iter().any(|s| s == "sites.sensitive")
    {
        map.remove("gate_code");
        map.remove("access_notes");
    }
}

fn filter_search_permissions(actor: &ca_core_domain::ActorContext, rows: Vec<Value>) -> Vec<Value> {
    rows.into_iter()
        .filter(|row| {
            let table = row["entity_table"].as_str().unwrap_or("");
            actor.scopes.allow.iter().any(|scope| {
                scope == "*"
                    || scope == table
                    || scope.starts_with("crm")
                    || scope.starts_with("jobs")
                    || scope.starts_with("search")
            })
        })
        .collect()
}

fn prevent_cycle(uow: &SqliteUnitOfWork<'_>, self_id: Option<&str>, parent: &str) -> Result<(), CommandError> {
    if self_id == Some(parent) {
        return Err(CommandError::validation(
            "parent_account_id",
            "account cannot be its own parent",
        ));
    }
    let mut cursor = parent.to_string();
    for _ in 0..32 {
        let row = uow.load_synced("accounts", &cursor).map_err(conflict)?;
        let Some(row) = row else { break };
        let Some(next) = row.get("parent_account_id").and_then(|v| v.as_str()) else {
            return Ok(());
        };
        if self_id == Some(next) {
            return Err(CommandError::validation("parent_account_id", "parent cycle rejected"));
        }
        cursor = next.to_string();
    }
    Ok(())
}

fn maybe_duplicate_event(uow: &mut SqliteUnitOfWork<'_>, id: &str, input: &Value) -> Result<(), CommandError> {
    let scope = CompanyScope::new(uow.actor().company_id.to_canonical()).map_err(conflict)?;
    let country = ca_storage_sqlite::company_default_country(uow.tx());
    let phone = opt(input, "phone_raw")
        .or_else(|| opt(input, "phone"))
        .and_then(|v| normalize_phone(v, &country));
    let email = opt(input, "email").and_then(normalize_email);
    let matches =
        ca_storage_sqlite::check_duplicates(uow.tx(), &scope, phone.as_deref(), email.as_deref(), None, Some(id))
            .map_err(conflict)?;
    if !matches.is_empty() {
        emit(
            uow,
            "account.duplicate_detected",
            "accounts",
            id,
            json!({"matches": matches.len()}),
        )?;
    }
    Ok(())
}

fn default_pipeline_stage(uow: &SqliteUnitOfWork<'_>) -> Result<(String, String), CommandError> {
    uow.default_pipeline_stage()
        .map_err(|_| CommandError::not_found("default pipeline missing"))
}

fn stage_kind(uow: &SqliteUnitOfWork<'_>, stage_id: &str) -> Result<String, CommandError> {
    uow.stage_kind(stage_id)
        .map_err(|_| CommandError::not_found("stage not found"))
}

fn find_account_by_name(uow: &SqliteUnitOfWork<'_>, name: &str) -> Result<String, CommandError> {
    uow.account_id_by_name(name)
        .map_err(|_| CommandError::not_found(format!("account {name} not found")))
}

fn re_point(
    uow: &mut SqliteUnitOfWork<'_>,
    table: &str,
    column: &str,
    from: &str,
    to: &str,
) -> Result<(), CommandError> {
    let ids = uow.ids_where(table, column, from).map_err(conflict)?;
    for id in ids {
        let mut fields = Map::new();
        fields.insert(column.into(), json!(to));
        uow.update_synced(table, &id, &fields).map_err(conflict)?;
    }
    Ok(())
}

fn emit(
    uow: &mut SqliteUnitOfWork<'_>,
    event: &str,
    table: &str,
    id: &str,
    payload: Value,
) -> Result<(), CommandError> {
    uow.emit_event(event, table, id, &payload).map_err(conflict)?;
    Ok(())
}

fn scope_of(actor: &ca_core_domain::ActorContext) -> Result<CompanyScope, CommandError> {
    CompanyScope::new(actor.company_id.to_canonical()).map_err(conflict)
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

fn put_opt(fields: &mut Map<String, Value>, input: &Value, key: &str) {
    if let Some(value) = input.get(key) {
        fields.insert(key.into(), value.clone());
    }
}

fn id_or_new(uow: &SqliteUnitOfWork<'_>, input: &Value) -> String {
    opt(input, "id").map(str::to_string).unwrap_or_else(|| new_id(uow))
}

fn new_id(uow: &SqliteUnitOfWork<'_>) -> String {
    let mut ids = ca_core_domain::SystemIdGen;
    ca_core_domain::IdGen::next_v7(&mut ids, chrono_now_ms(uow)).to_canonical()
}

fn chrono_now_ms(uow: &SqliteUnitOfWork<'_>) -> i64 {
    let now = uow.now_rfc3339();
    chrono::DateTime::parse_from_rfc3339(&now)
        .map(|dt| dt.timestamp_millis())
        .unwrap_or(0)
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

fn kind_table(kind: &str) -> &'static str {
    match kind {
        "clients" => "accounts",
        "contacts" => "contacts",
        "jobs" => "jobs",
        "estimates" => "estimates",
        _ => "communications",
    }
}

fn conflict(err: impl ToString) -> CommandError {
    CommandError::conflict(err.to_string())
}
