//! Phase 4 documents, templates, proposals, contracts, signatures, and print.

use ca_core_domain::ActorType;
use ca_doc_engine::{CraftDocx, CraftPdf, CraftPrintSpooler, DocxWriter, PdfReader, PdfWriter, PrintSpooler};
use ca_doc_templates::{
    MergeContext, ResolveMode, default_templates, format_currency_minor, parse_template, render_template,
};
use ca_storage_sqlite::{CompanyScope, SqliteUnitOfWork};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::bus::FieldChange;
use crate::{AppEngine, CommandError};

const CONSENT_VERSION: &str = "esign-consent-v1";
const CONSENT_TEXT: &str = "I agree to sign electronically";
const JOB_FOLDERS: &[(&str, &str)] = &[
    ("plans", "Plans"),
    ("permits", "Permits"),
    ("contracts", "Contracts"),
    ("photos", "Photos"),
    ("submittals", "Submittals"),
    ("closeout", "Closeout"),
];

/// Apply a Phase 4 command.
pub fn apply(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "documents.ensure_defaults" => ensure_company_defaults(uow),
        "documents.folder_create" => create_folder(uow, input),
        "documents.add" | "documents.upload" => add_document(uow, input),
        "documents.add_version" => add_version(uow, input, false),
        "documents.replace_version" => replace_version(uow, input),
        "documents.lock_version" => lock_version(uow, input),
        "branding.update" => update_branding(uow, input),
        "templates.update" => update_template(uow, input),
        "templates.update_branding" => update_template_branding(uow, input),
        "proposal.create_from_estimate" | "proposal.draft_from_estimate" => create_proposal(uow, input),
        "proposal.update" | "proposal.draft_text" => update_proposal(uow, input),
        "proposal.refresh_from_estimate" | "proposal.draft_revision" => refresh_proposal(uow, input),
        "proposal.add_option" => add_child(uow, "client_proposal_options", input, &["proposal_id", "name"]),
        "proposal.add_allowance" => add_child(uow, "client_proposal_allowances", input, &["proposal_id", "name"]),
        "proposal.add_exclusion" => add_child(uow, "client_proposal_exclusions", input, &["proposal_id", "text"]),
        "proposal.set_milestones" => set_milestones(uow, input),
        "proposal.select_option" => select_option(uow, input),
        "proposal.send" => send_proposal(uow, input),
        "proposal.mark_accepted" => decide_proposal(uow, input, "accepted"),
        "proposal.mark_declined" => decide_proposal(uow, input, "declined"),
        "proposal.expire" => decide_proposal(uow, input, "expired"),
        "proposal.propose_send" => stage_only_human(uow, "proposal.send"),
        "proposal.propose_mark_accepted" => stage_only_human(uow, "proposal.mark_accepted"),
        "proposal.render_preview" => render_preview_command(uow, input),
        "proposal.export" => export_proposal(uow, input),
        "contract.create_from_proposal" | "contract.draft_from_proposal" => create_contract(uow, input),
        "contract.clause_create" => add_child(uow, "contract_clauses", input, &["name", "body"]),
        "contract.include_clause" => include_clause(uow, input),
        "signature.request" => request_signature(uow, input),
        "signature.capture" | "signature.sign" => capture_signature(uow, input),
        "signature.decline" => decline_signature(uow, input),
        "signature.void" => void_signature(uow, input),
        "print.enqueue" => enqueue_print(uow, input),
        "print.run" => run_print(uow, input),
        other => crate::phase5::apply(uow, other, input),
    }
}

/// Phase 4 queries.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let scope = CompanyScope::new(actor.company_id.to_canonical()).map_err(conflict)?;
    let conn = engine.db.conn();
    match name {
        "documents.list" => list_documents(conn, &scope, input),
        "documents.get" => get_document(conn, &scope, input),
        "documents.get_text" => get_document_text(conn, &scope, input),
        "documents.folders" => list_named(conn, &scope, "document_folders", "name"),
        "templates.list" => list_named(conn, &scope, "document_templates", "name"),
        "templates.get" => get_row(conn, &scope, "document_templates", input),
        "branding.get" => branding(conn, &scope),
        "proposal.list" => list(conn, &scope, "client_proposals"),
        "proposal.get" => get_proposal(conn, &scope, input),
        "proposal.diff_versions" => diff_versions(conn, &scope, input),
        "proposal.preview" | "proposal.render" => preview_proposal(conn, &scope, input),
        "contracts.list" => list(conn, &scope, "contracts"),
        "contracts.get" => get_contract(conn, &scope, input),
        "clauses.list" => list(conn, &scope, "contract_clauses"),
        "signature.list" => list(conn, &scope, "signature_requests"),
        "signature.get" => get_row(conn, &scope, "signature_requests", input),
        "signature.verify" => verify_signature(conn, &scope, input),
        "print.list" => list(conn, &scope, "print_jobs"),
        "print.printers" => printers(),
        other => crate::phase5::run_query(engine, actor, other, input),
    }
}

/// Totals and preview text after a simulated proposal write.
pub fn preview_totals_in_uow(uow: &SqliteUnitOfWork<'_>, input: &Value) -> Value {
    let Some(id) = input
        .get("id")
        .or_else(|| input.get("proposal_id"))
        .and_then(|v| v.as_str())
    else {
        return json!({});
    };
    let Ok(proposal) = load(uow, "client_proposals", id) else {
        return json!({});
    };
    let preview = render_proposal_uow(uow, id, ResolveMode::Preview, true)
        .map(|rendered| rendered.lines.join("\n"))
        .unwrap_or_default();
    json!({
        "total_minor": proposal["total_minor"],
        "tax_minor": proposal["tax_minor"],
        "preview_text": preview
    })
}

/// Create the six job folders after a job insert.
pub fn ensure_job_folders(uow: &mut SqliteUnitOfWork<'_>, job_id: &str) -> Result<(), CommandError> {
    let existing = rows_eq(uow, "document_folders", "job_id", job_id)?;
    if !existing.is_empty() {
        return Ok(());
    }
    for (key, name) in JOB_FOLDERS {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("job_id".into(), json!(job_id));
        fields.insert("name".into(), json!(*name));
        fields.insert("template_key".into(), json!(*key));
        insert_row(uow, "document_folders", &id, fields)?;
    }
    Ok(())
}

fn ensure_company_defaults(uow: &mut SqliteUnitOfWork<'_>) -> Result<Vec<FieldChange>, CommandError> {
    seed_templates(uow)?;
    seed_branding(uow)?;
    seed_clauses(uow)?;
    Ok(vec![change("document_templates", "seed", "name", None, Some("seeded"))])
}

fn seed_templates(uow: &mut SqliteUnitOfWork<'_>) -> Result<(), CommandError> {
    let existing = list_uow(uow, "document_templates")?;
    if !existing.is_empty() {
        return Ok(());
    }
    for (name, kind, body, level) in default_templates() {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("name".into(), json!(name));
        fields.insert("template_kind".into(), json!(kind));
        fields.insert("body".into(), json!(body));
        fields.insert("version".into(), json!(1));
        fields.insert("is_default".into(), json!(1));
        if let Some(level) = level {
            fields.insert("detail_level".into(), json!(level));
        }
        insert_row(uow, "document_templates", &id, fields)?;
    }
    Ok(())
}

fn seed_branding(uow: &mut SqliteUnitOfWork<'_>) -> Result<(), CommandError> {
    if !list_uow(uow, "company_branding")?.is_empty() {
        return Ok(());
    }
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("primary_color".into(), json!("#1F4E79"));
    fields.insert("accent_color".into(), json!("#C45911"));
    fields.insert("address_text".into(), json!("100 Main Street, Phoenix AZ"));
    fields.insert("license_numbers".into(), json!("ROC-000000"));
    fields.insert("footer_text".into(), json!("Thank you for your business"));
    fields.insert(
        "terms_text".into(),
        json!("Payment is due according to the milestone schedule."),
    );
    insert_row(uow, "company_branding", &id, fields)?;
    Ok(())
}

fn seed_clauses(uow: &mut SqliteUnitOfWork<'_>) -> Result<(), CommandError> {
    if !list_uow(uow, "contract_clauses")?.is_empty() {
        return Ok(());
    }
    for (name, body, applies) in [
        (
            "Payment",
            "Owner shall pay Contractor according to the milestone schedule.",
            "general",
        ),
        (
            "Changes",
            "Changes to the work require a written change order.",
            "general",
        ),
    ] {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("name".into(), json!(name));
        fields.insert("body".into(), json!(body));
        fields.insert("applies_to".into(), json!(applies));
        insert_row(uow, "contract_clauses", &id, fields)?;
    }
    Ok(())
}

fn create_folder(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let name = req(input, "name")?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("name".into(), json!(name));
    put_opt(&mut fields, input, "job_id");
    put_opt(&mut fields, input, "parent_id");
    put_opt(&mut fields, input, "template_key");
    insert_row(uow, "document_folders", &id, fields)?;
    Ok(vec![change("document_folders", &id, "name", None, Some(name))])
}

fn add_document(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    seed_templates(uow)?;
    let title = req(input, "title")?;
    let file_name = opt(input, "file_name").unwrap_or(title);
    let folder_id = match opt(input, "folder_id") {
        Some(id) => id.to_string(),
        None => default_folder(uow, opt(input, "job_id"))?,
    };
    if let Some(existing) = find_document_by_name(uow, &folder_id, file_name)? {
        return add_version_for(uow, &existing, input, false);
    }
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    fields.insert("folder_id".into(), json!(folder_id));
    fields.insert("title".into(), json!(title));
    fields.insert("doc_kind".into(), json!(opt(input, "doc_kind").unwrap_or("other")));
    put_opt(&mut fields, input, "job_id");
    insert_row(uow, "documents", &id, fields)?;
    let version_id = store_version(uow, &id, 1, input, false)?;
    let mut update = Map::new();
    update.insert("current_version_id".into(), json!(version_id));
    uow.update_synced("documents", &id, &update).map_err(conflict)?;
    emit(uow, "document.version_added", "documents", &id)?;
    Ok(vec![change("documents", &id, "title", None, Some(title))])
}

fn add_version(
    uow: &mut SqliteUnitOfWork<'_>,
    input: &Value,
    immutable: bool,
) -> Result<Vec<FieldChange>, CommandError> {
    let document_id = req(input, "document_id")?;
    add_version_for(uow, document_id, input, immutable)
}

fn add_version_for(
    uow: &mut SqliteUnitOfWork<'_>,
    document_id: &str,
    input: &Value,
    immutable: bool,
) -> Result<Vec<FieldChange>, CommandError> {
    let versions = rows_eq(uow, "document_versions", "document_id", document_id)?;
    let next = versions
        .iter()
        .map(|row| row["version_no"].as_i64().unwrap_or(0))
        .max()
        .unwrap_or(0)
        + 1;
    let version_id = store_version(uow, document_id, next, input, immutable)?;
    let mut update = Map::new();
    update.insert("current_version_id".into(), json!(version_id.clone()));
    uow.update_synced("documents", document_id, &update).map_err(conflict)?;
    emit(uow, "document.version_added", "documents", document_id)?;
    Ok(vec![change(
        "document_versions",
        &version_id,
        "version_no",
        None,
        Some(&next.to_string()),
    )])
}

fn replace_version(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let version_id = req(input, "version_id")?;
    let version = load(uow, "document_versions", version_id)?;
    if version["is_immutable"].as_i64().unwrap_or(0) != 0 {
        return Err(CommandError::forbidden(
            "immutable versions cannot be replaced; add a new version",
        ));
    }
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden("agents cannot modify document versions"));
    }
    let bytes = payload_bytes(input)?;
    let sha = store_payload(uow, &bytes, opt(input, "mime").unwrap_or("application/octet-stream"))?;
    let mut fields = Map::new();
    fields.insert("blob_sha256".into(), json!(sha));
    fields.insert("size".into(), json!(bytes.len() as i64));
    if let Some(text) = opt(input, "text") {
        fields.insert("extracted_text".into(), json!(text));
    }
    uow.update_synced("document_versions", version_id, &fields)
        .map_err(conflict)?;
    Ok(vec![change(
        "document_versions",
        version_id,
        "blob_sha256",
        None,
        Some(&sha),
    )])
}

fn lock_version(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let version_id = req(input, "version_id")?;
    let mut fields = Map::new();
    fields.insert("is_immutable".into(), json!(1));
    uow.update_synced("document_versions", version_id, &fields)
        .map_err(conflict)?;
    Ok(vec![change(
        "document_versions",
        version_id,
        "is_immutable",
        Some("0"),
        Some("1"),
    )])
}

fn update_branding(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    seed_branding(uow)?;
    let row = list_uow(uow, "company_branding")?
        .into_iter()
        .next()
        .ok_or_else(|| CommandError::not_found("branding missing"))?;
    let id = row["id"].as_str().unwrap_or("").to_string();
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    uow.update_synced("company_branding", &id, &fields).map_err(conflict)?;
    Ok(vec![change(
        "company_branding",
        &id,
        "footer_text",
        None,
        opt(input, "footer_text"),
    )])
}

fn update_template(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let body = req(input, "body")?;
    parse_template(body).map_err(invalid)?;
    let mut fields = Map::new();
    fields.insert("body".into(), json!(body));
    put_opt(&mut fields, input, "name");
    uow.update_synced("document_templates", id, &fields).map_err(conflict)?;
    Ok(vec![change("document_templates", id, "body", None, Some("updated"))])
}

fn update_template_branding(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    update_branding(uow, input)
}

fn create_proposal(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    ensure_company_defaults(uow)?;
    let estimate_id = req(input, "estimate_id")?;
    let estimate = load(uow, "estimates", estimate_id)?;
    let job_id = opt(input, "job_id")
        .map(str::to_string)
        .or_else(|| estimate["job_id"].as_str().map(str::to_string))
        .ok_or_else(|| CommandError::validation("job_id", "job_id is required"))?;
    ensure_job_folders(uow, &job_id)?;
    let detail = opt(input, "detail_level").unwrap_or("itemized");
    let template_id = default_template_id(uow, "proposal", Some(detail))?;
    let id = id_or_new(uow, input);
    let number = if let Some(existing) = opt(input, "proposal_number") {
        existing.to_string()
    } else {
        ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "proposal")
            .map_err(conflict)?
    };
    let lines = rows_eq(uow, "estimate_lines", "estimate_id", estimate_id)?;
    let sections = rows_eq(uow, "estimate_sections", "estimate_id", estimate_id)?;
    let subtotal: i64 = lines
        .iter()
        .map(|line| line["extended_price_minor"].as_i64().unwrap_or(0))
        .sum();
    let tax = estimate["tax_minor"].as_i64().unwrap_or(0);
    let total = estimate["total_minor"].as_i64().unwrap_or(subtotal + tax);
    let branding = list_uow(uow, "company_branding")?.into_iter().next();
    let terms = branding
        .as_ref()
        .and_then(|row| row["terms_text"].as_str())
        .unwrap_or("Payment is due according to the milestone schedule.")
        .to_string();
    let mut fields = Map::new();
    fields.insert("job_id".into(), json!(job_id));
    fields.insert("estimate_id".into(), json!(estimate_id));
    fields.insert(
        "estimate_version".into(),
        json!(estimate["version"].as_i64().unwrap_or(1)),
    );
    fields.insert("proposal_number".into(), json!(number.clone()));
    fields.insert("version".into(), json!(1));
    fields.insert("status".into(), json!("draft"));
    fields.insert("detail_level".into(), json!(detail));
    fields.insert("template_id".into(), json!(template_id));
    fields.insert("subtotal_minor".into(), json!(subtotal));
    fields.insert("tax_minor".into(), json!(tax));
    fields.insert("total_minor".into(), json!(total));
    fields.insert("selected_options_total_minor".into(), json!(0));
    fields.insert("currency".into(), json!("USD"));
    fields.insert(
        "intro_text".into(),
        json!(opt(input, "intro_text").unwrap_or("Thank you for the opportunity to propose this work.")),
    );
    fields.insert("terms_text".into(), json!(opt(input, "terms_text").unwrap_or(&terms)));
    fields.insert("custom_values".into(), json!("{}"));
    fields.insert(
        "valid_until".into(),
        json!(opt(input, "valid_until").unwrap_or("2027-01-31")),
    );
    insert_row(uow, "client_proposals", &id, fields)?;
    snapshot_lines(uow, &id, &lines, &sections)?;
    copy_options(uow, &id, estimate_id)?;
    seed_default_milestones(uow, &id, total)?;
    emit(uow, "proposal.drafted", "client_proposals", &id)?;
    Ok(vec![change(
        "client_proposals",
        &id,
        "proposal_number",
        None,
        Some(&number),
    )])
}

fn snapshot_lines(
    uow: &mut SqliteUnitOfWork<'_>,
    proposal_id: &str,
    lines: &[Value],
    sections: &[Value],
) -> Result<(), CommandError> {
    for (index, line) in lines.iter().enumerate() {
        let id = new_id(uow);
        let section_name = sections
            .iter()
            .find(|section| section["id"] == line["section_id"])
            .and_then(|section| section["name"].as_str())
            .unwrap_or("General");
        let mut fields = Map::new();
        fields.insert("proposal_id".into(), json!(proposal_id));
        fields.insert("section_name".into(), json!(section_name));
        fields.insert(
            "description".into(),
            json!(line["description"].as_str().unwrap_or("Line")),
        );
        fields.insert("quantity".into(), json!(line["quantity"].as_str().unwrap_or("1")));
        fields.insert("unit".into(), json!(line["unit"].as_str().unwrap_or("ea")));
        let qty = line["quantity"]
            .as_str()
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(1.0)
            .max(0.0001);
        let extended = line["extended_price_minor"].as_i64().unwrap_or(0);
        let unit_price = ((extended as f64) / qty).round() as i64;
        fields.insert("unit_price_minor".into(), json!(unit_price));
        fields.insert("extended_price_minor".into(), json!(extended));
        fields.insert("sort_order".into(), json!(index as i64));
        insert_row(uow, "client_proposal_lines", &id, fields)?;
    }
    Ok(())
}

fn copy_options(uow: &mut SqliteUnitOfWork<'_>, proposal_id: &str, estimate_id: &str) -> Result<(), CommandError> {
    let groups = rows_eq(uow, "estimate_option_groups", "estimate_id", estimate_id)?;
    for group in groups {
        let options = rows_eq(uow, "estimate_options", "group_id", group["id"].as_str().unwrap_or(""))?;
        for option in options {
            let id = new_id(uow);
            let mut fields = Map::new();
            fields.insert("proposal_id".into(), json!(proposal_id));
            fields.insert("estimate_option_id".into(), option["id"].clone());
            fields.insert("name".into(), option["name"].clone());
            fields.insert("description".into(), json!(option["tier"].as_str().unwrap_or("")));
            fields.insert("price_minor".into(), json!(0));
            fields.insert("is_selected".into(), json!(option["is_selected"].as_i64().unwrap_or(0)));
            insert_row(uow, "client_proposal_options", &id, fields)?;
        }
    }
    Ok(())
}

fn seed_default_milestones(uow: &mut SqliteUnitOfWork<'_>, proposal_id: &str, total: i64) -> Result<(), CommandError> {
    let schedule_id = new_id(uow);
    let mut schedule = Map::new();
    schedule.insert("proposal_id".into(), json!(proposal_id));
    schedule.insert("name".into(), json!("Default schedule"));
    insert_row(uow, "payment_schedules", &schedule_id, schedule)?;
    let deposit = total / 10;
    let rest = total - deposit;
    for (sequence, name, trigger, amount) in [
        (1, "Deposit", "on_signing", deposit),
        (2, "Completion", "on_completion", rest),
    ] {
        let id = new_id(uow);
        let mut fields = Map::new();
        fields.insert("schedule_id".into(), json!(schedule_id.clone()));
        fields.insert("proposal_id".into(), json!(proposal_id));
        fields.insert("name".into(), json!(name));
        fields.insert("sequence".into(), json!(sequence));
        fields.insert("amount_kind".into(), json!("fixed"));
        fields.insert("amount_minor".into(), json!(amount));
        fields.insert("trigger".into(), json!(trigger));
        insert_row(uow, "payment_milestones", &id, fields)?;
    }
    Ok(())
}

fn update_proposal(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let current = load(uow, "client_proposals", id)?;
    if current["status"].as_str() != Some("draft") {
        return Err(CommandError::validation(
            "status",
            "only a draft proposal can be edited; refresh to create a new version",
        ));
    }
    let mut fields = Map::new();
    for key in [
        "detail_level",
        "template_id",
        "intro_text",
        "terms_text",
        "valid_until",
        "custom_values",
    ] {
        put_opt(&mut fields, input, key);
    }
    uow.update_synced("client_proposals", id, &fields).map_err(conflict)?;
    Ok(vec![change(
        "client_proposals",
        id,
        "intro_text",
        None,
        opt(input, "intro_text"),
    )])
}

fn refresh_proposal(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let current = load(uow, "client_proposals", id)?;
    let mut supersede = Map::new();
    supersede.insert("status".into(), json!("superseded"));
    uow.update_synced("client_proposals", id, &supersede)
        .map_err(conflict)?;
    let mut create = input.clone();
    create["estimate_id"] = current["estimate_id"].clone();
    create["job_id"] = current["job_id"].clone();
    create["proposal_number"] = current["proposal_number"].clone();
    create["detail_level"] = current["detail_level"].clone();
    let changes = create_proposal(uow, &create)?;
    if let Some(new_id) = changes.first().map(|c| c.row_id.clone()) {
        let mut version = Map::new();
        version.insert("version".into(), json!(current["version"].as_i64().unwrap_or(1) + 1));
        uow.update_synced("client_proposals", &new_id, &version)
            .map_err(conflict)?;
    }
    Ok(changes)
}

fn add_child(
    uow: &mut SqliteUnitOfWork<'_>,
    table: &str,
    input: &Value,
    required: &[&str],
) -> Result<Vec<FieldChange>, CommandError> {
    for key in required {
        req(input, key)?;
    }
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    insert_row(uow, table, &id, fields)?;
    Ok(vec![change(table, &id, "id", None, Some(&id))])
}

fn set_milestones(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let proposal_id = req(input, "proposal_id")?;
    let proposal = load(uow, "client_proposals", proposal_id)?;
    let total =
        proposal["total_minor"].as_i64().unwrap_or(0) + proposal["selected_options_total_minor"].as_i64().unwrap_or(0);
    let milestones = input
        .get("milestones")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let (ok, difference) = validate_milestones(&milestones, total);
    if !ok {
        return Err(CommandError::validation(
            "milestones",
            format!("milestone amounts must equal the contract total; difference {difference}"),
        ));
    }
    Ok(vec![change(
        "payment_milestones",
        proposal_id,
        "amount_minor",
        None,
        Some("balanced"),
    )])
}

fn select_option(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let selected = input.get("is_selected").and_then(|v| v.as_i64()).unwrap_or(1);
    let mut fields = Map::new();
    fields.insert("is_selected".into(), json!(selected));
    uow.update_synced("client_proposal_options", id, &fields)
        .map_err(conflict)?;
    let option = load(uow, "client_proposal_options", id)?;
    let proposal_id = option["proposal_id"].as_str().unwrap_or("");
    let options = rows_eq(uow, "client_proposal_options", "proposal_id", proposal_id)?;
    let sum: i64 = options
        .iter()
        .filter(|row| row["is_selected"].as_i64().unwrap_or(0) != 0)
        .map(|row| row["price_minor"].as_i64().unwrap_or(0))
        .sum();
    let mut proposal = Map::new();
    proposal.insert("selected_options_total_minor".into(), json!(sum));
    uow.update_synced("client_proposals", proposal_id, &proposal)
        .map_err(conflict)?;
    Ok(vec![change(
        "client_proposal_options",
        id,
        "is_selected",
        None,
        Some(&selected.to_string()),
    )])
}

fn send_proposal(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let rendered = render_proposal_uow(uow, id, ResolveMode::Finalize, false)?;
    let pdf = CraftPdf
        .write_lines(&rendered.title, &rendered.lines)
        .map_err(invalid)?;
    let folder = folder_by_key(uow, load(uow, "client_proposals", id)?["job_id"].as_str(), "contracts")?;
    let doc_input = json!({
        "title": format!("{} snapshot", rendered.title),
        "file_name": format!("{}.pdf", rendered.title.replace(' ', "_")),
        "folder_id": folder,
        "doc_kind": "proposal",
        "mime": "application/pdf",
        "content_hex": hex::encode(&pdf),
        "text": rendered.lines.join("\n"),
        "job_id": load(uow, "client_proposals", id)?["job_id"],
    });
    let created = add_document(uow, &doc_input)?;
    let document_id = created[0].row_id.clone();
    let document = load(uow, "documents", &document_id)?;
    if let Some(version_id) = document["current_version_id"].as_str() {
        let mut lock = Map::new();
        lock.insert("is_immutable".into(), json!(1));
        uow.update_synced("document_versions", version_id, &lock)
            .map_err(conflict)?;
    }
    let snapshot = proposal_snapshot(uow, id)?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("sent"));
    fields.insert("sent_at".into(), json!(uow.now_rfc3339()));
    fields.insert("snapshot_json".into(), json!(snapshot.to_string()));
    fields.insert("snapshot_document_id".into(), json!(document_id));
    uow.update_synced("client_proposals", id, &fields).map_err(conflict)?;
    emit(uow, "proposal.sent", "client_proposals", id)?;
    if let Some(job_id) = load(uow, "client_proposals", id)?["job_id"].as_str() {
        let mut job_fields = Map::new();
        job_fields.insert("status".into(), json!("proposed"));
        let _ = uow.update_synced("jobs", job_id, &job_fields);
    }
    Ok(vec![change(
        "client_proposals",
        id,
        "status",
        Some("draft"),
        Some("sent"),
    )])
}

fn decide_proposal(
    uow: &mut SqliteUnitOfWork<'_>,
    input: &Value,
    status: &str,
) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let current = load(uow, "client_proposals", id)?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!(status));
    fields.insert("decided_at".into(), json!(uow.now_rfc3339()));
    uow.update_synced("client_proposals", id, &fields).map_err(conflict)?;
    let event = match status {
        "accepted" => "proposal.accepted",
        "declined" => "proposal.declined",
        _ => "proposal.expired",
    };
    emit(uow, event, "client_proposals", id)?;
    Ok(vec![change(
        "client_proposals",
        id,
        "status",
        current["status"].as_str(),
        Some(status),
    )])
}

fn stage_only_human(uow: &SqliteUnitOfWork<'_>, command: &str) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden(format!(
            "{command} is staged for human approval"
        )));
    }
    require_human(uow)?;
    Ok(Vec::new())
}

fn render_preview_command(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let before = load(uow, "client_proposals", id)?["status"].clone();
    let rendered = render_proposal_uow(uow, id, ResolveMode::Preview, true)?;
    let pdf = CraftPdf
        .write_lines("DRAFT — not sent", &rendered.lines)
        .map_err(invalid)?;
    let _ = store_payload(uow, &pdf, "application/pdf")?;
    let after = load(uow, "client_proposals", id)?["status"].clone();
    if before != after {
        return Err(CommandError::conflict("preview changed proposal status"));
    }
    Ok(vec![change(
        "client_proposals",
        id,
        "status",
        before.as_str(),
        after.as_str(),
    )])
}

fn export_proposal(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let format = opt(input, "format").unwrap_or("pdf");
    let rendered = render_proposal_uow(uow, id, ResolveMode::Preview, false)?;
    let bytes = if format == "docx" {
        CraftDocx.write_text(&rendered.lines.join("\n")).map_err(invalid)?
    } else {
        CraftPdf
            .write_lines(&rendered.title, &rendered.lines)
            .map_err(invalid)?
    };
    let sha = store_payload(
        uow,
        &bytes,
        if format == "docx" {
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        } else {
            "application/pdf"
        },
    )?;
    Ok(vec![change("client_proposals", id, "snapshot_json", None, Some(&sha))])
}

fn create_contract(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    ensure_company_defaults(uow)?;
    let proposal_id = req(input, "proposal_id")?;
    let proposal = load(uow, "client_proposals", proposal_id)?;
    if proposal["status"].as_str() != Some("accepted") && uow.actor().actor_type != ActorType::Agent {
        return Err(CommandError::validation(
            "status",
            "contract requires an accepted proposal",
        ));
    }
    let options = rows_eq(uow, "client_proposal_options", "proposal_id", proposal_id)?;
    let selected: i64 = options
        .iter()
        .filter(|row| row["is_selected"].as_i64().unwrap_or(0) != 0)
        .map(|row| row["price_minor"].as_i64().unwrap_or(0))
        .sum();
    let value = proposal["total_minor"].as_i64().unwrap_or(0) + selected;
    let id = id_or_new(uow, input);
    let number = ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "contract")
        .map_err(conflict)?;
    let template_id = default_template_id(uow, "contract", None)?;
    let mut fields = Map::new();
    fields.insert("job_id".into(), proposal["job_id"].clone());
    fields.insert("proposal_id".into(), json!(proposal_id));
    fields.insert("contract_number".into(), json!(number.clone()));
    fields.insert("version".into(), json!(1));
    fields.insert("status".into(), json!("draft"));
    fields.insert("contract_value_minor".into(), json!(value));
    fields.insert("currency".into(), json!("USD"));
    fields.insert("template_id".into(), json!(template_id));
    fields.insert("terms_snapshot".into(), proposal["terms_text"].clone());
    insert_row(uow, "contracts", &id, fields)?;
    let clauses = list_uow(uow, "contract_clauses")?;
    for clause in clauses {
        let iid = new_id(uow);
        let mut inc = Map::new();
        inc.insert("contract_id".into(), json!(id.clone()));
        inc.insert("clause_id".into(), clause["id"].clone());
        inc.insert("included".into(), json!(1));
        insert_row(uow, "contract_clause_inclusions", &iid, inc)?;
    }
    Ok(vec![change("contracts", &id, "contract_number", None, Some(&number))])
}

fn include_clause(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    add_child(uow, "contract_clause_inclusions", input, &["contract_id", "clause_id"])
}

fn request_signature(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = id_or_new(uow, input);
    let mut fields = Map::new();
    copy_fields(input, &mut fields);
    fields.insert("status".into(), json!("pending"));
    fields.insert("requested_at".into(), json!(uow.now_rfc3339()));
    insert_row(uow, "signature_requests", &id, fields)?;
    append_sig_event(uow, &id, "created")?;
    Ok(vec![change("signature_requests", &id, "status", None, Some("pending"))])
}

pub(crate) fn capture_signature(
    uow: &mut SqliteUnitOfWork<'_>,
    input: &Value,
) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden("human action required"));
    }
    if input.get("consent").and_then(|v| v.as_bool()) != Some(true)
        && opt(input, "consent") != Some("true")
        && input.get("consent").and_then(|v| v.as_i64()) != Some(1)
    {
        return Err(CommandError::validation(
            "consent",
            "signer must check I agree to sign electronically",
        ));
    }
    let request_id = req(input, "signature_request_id")?;
    let request = load(uow, "signature_requests", request_id)?;
    append_sig_event(uow, request_id, "viewed")?;
    let version_id = request["document_version_id"].as_str().unwrap_or("");
    let version = load(uow, "document_versions", version_id)?;
    let before = version["blob_sha256"].as_str().unwrap_or("").to_string();
    let method = opt(input, "method").unwrap_or("typed");
    let typed = opt(input, "typed_name").unwrap_or(request["signer_name"].as_str().unwrap_or("Signer"));
    let device_id = uow.actor().device_id.to_canonical();
    let install = install_id(uow)?;
    let device_hash = hex::encode(Sha256::digest(format!("{device_id}:{install}").as_bytes()));
    let signed_at = uow.now_rfc3339();
    let original = load_payload(uow, &before).unwrap_or_default();
    let original_text = if original.starts_with(b"%PDF") {
        CraftPdf.extract_text(&original).unwrap_or_default()
    } else {
        String::from_utf8_lossy(&original).into_owned()
    };
    let cert = format!(
        "{original_text}\n\nSIGNATURE CERTIFICATE\nSigner: {}\nMethod: {method}\nUTC: {signed_at}\nDevice hash: {device_hash}\nSHA-256 before signing: {before}\nConsent: {CONSENT_TEXT} ({CONSENT_VERSION})\nSigned name: {typed}\n",
        request["signer_name"].as_str().unwrap_or("")
    );
    let pdf = CraftPdf
        .write_lines("Signed snapshot", &cert.lines().map(str::to_string).collect::<Vec<_>>())
        .map_err(invalid)?;
    let document_id = version["document_id"].as_str().unwrap_or("");
    let locked = add_version_for(
        uow,
        document_id,
        &json!({
            "file_name": "signed-snapshot.pdf",
            "mime": "application/pdf",
            "content_hex": hex::encode(&pdf),
            "text": cert,
            "note": "locked signed snapshot"
        }),
        true,
    )?;
    let signed_version = locked[0].row_id.clone();
    let signed_row = load(uow, "document_versions", &signed_version)?;
    let signed_sha = signed_row["blob_sha256"].as_str().unwrap_or("").to_string();
    let sig_id = new_id(uow);
    let mut sig = Map::new();
    sig.insert("signature_request_id".into(), json!(request_id));
    sig.insert("method".into(), json!(method));
    sig.insert("typed_name".into(), json!(typed));
    if let Some(image) = opt(input, "signature_image_blob") {
        sig.insert("signature_image_blob".into(), json!(image));
    }
    sig.insert("signed_at".into(), json!(signed_at.clone()));
    sig.insert("device_id_used".into(), json!(device_id));
    sig.insert("device_hash".into(), json!(device_hash));
    sig.insert("consent_text_version".into(), json!(CONSENT_VERSION));
    sig.insert("document_sha256_before".into(), json!(before));
    insert_row(uow, "signatures", &sig_id, sig)?;
    let mut req_fields = Map::new();
    req_fields.insert("status".into(), json!("signed"));
    req_fields.insert("completed_at".into(), json!(signed_at));
    req_fields.insert("signed_document_version_id".into(), json!(signed_version));
    req_fields.insert("signed_sha256".into(), json!(signed_sha));
    uow.update_synced("signature_requests", request_id, &req_fields)
        .map_err(conflict)?;
    append_sig_event(uow, request_id, "signed")?;
    emit(uow, "signature.completed", "signature_requests", request_id)?;
    if request["subject_table"].as_str() == Some("contracts") {
        finalize_contract(uow, request["subject_id"].as_str().unwrap_or(""), &signed_sha)?;
    }
    Ok(vec![change(
        "signature_requests",
        request_id,
        "status",
        Some("pending"),
        Some("signed"),
    )])
}

fn finalize_contract(uow: &mut SqliteUnitOfWork<'_>, contract_id: &str, signed_sha: &str) -> Result<(), CommandError> {
    let contract = load(uow, "contracts", contract_id)?;
    if contract["status"].as_str() == Some("signed") {
        return Ok(());
    }
    let mut fields = Map::new();
    fields.insert("status".into(), json!("signed"));
    fields.insert("signed_at".into(), json!(uow.now_rfc3339()));
    uow.update_synced("contracts", contract_id, &fields).map_err(conflict)?;
    let job_id = contract["job_id"].as_str().unwrap_or("");
    let job = load(uow, "jobs", job_id)?;
    let from = job["status"].as_str().unwrap_or("");
    if from != "cancelled" && from != "closed" {
        let mut job_fields = Map::new();
        job_fields.insert("status".into(), json!("contracted"));
        job_fields.insert(
            "contract_value_minor".into(),
            json!(contract["contract_value_minor"].as_i64().unwrap_or(0)),
        );
        uow.update_synced("jobs", job_id, &job_fields).map_err(conflict)?;
    }
    let existing = rows_eq(uow, "deposit_invoice_drafts", "contract_id", contract_id)?;
    if existing.is_empty() {
        let milestones = rows_eq(
            uow,
            "payment_milestones",
            "proposal_id",
            contract["proposal_id"].as_str().unwrap_or(""),
        )?;
        let deposit = milestones
            .iter()
            .find(|row| row["trigger"].as_str() == Some("on_signing"))
            .and_then(|row| row["amount_minor"].as_i64())
            .unwrap_or(contract["contract_value_minor"].as_i64().unwrap_or(0) / 10);
        let invoice_id = new_id(uow);
        let invoice_number =
            ca_storage_sqlite::allocate_number(uow.tx(), &uow.actor().company_id.to_canonical(), "invoice")
                .map_err(conflict)?;
        let mut invoice = Map::new();
        invoice.insert("invoice_number".into(), json!(invoice_number));
        invoice.insert("title".into(), json!("Deposit invoice draft"));
        invoice.insert("total_minor".into(), json!(deposit));
        invoice.insert("currency".into(), json!("USD"));
        insert_row(uow, "invoices", &invoice_id, invoice)?;
        let draft_id = new_id(uow);
        let mut draft = Map::new();
        draft.insert("contract_id".into(), json!(contract_id));
        draft.insert("job_id".into(), json!(job_id));
        draft.insert("invoice_id".into(), json!(invoice_id));
        draft.insert("amount_minor".into(), json!(deposit));
        draft.insert("status".into(), json!("draft"));
        insert_row(uow, "deposit_invoice_drafts", &draft_id, draft)?;
    }
    emit(uow, "contract.signed", "contracts", contract_id)?;
    let _ = signed_sha;
    Ok(())
}

fn decline_signature(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("declined"));
    uow.update_synced("signature_requests", id, &fields).map_err(conflict)?;
    append_sig_event(uow, id, "declined")?;
    Ok(vec![change("signature_requests", id, "status", None, Some("declined"))])
}

fn void_signature(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("voided"));
    uow.update_synced("signature_requests", id, &fields).map_err(conflict)?;
    append_sig_event(uow, id, "voided")?;
    Ok(vec![change("signature_requests", id, "status", None, Some("voided"))])
}

fn enqueue_print(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("title".into(), json!(opt(input, "title").unwrap_or("Print job")));
    put_opt(&mut fields, input, "document_version_id");
    put_opt(&mut fields, input, "printer_name");
    fields.insert(
        "copies".into(),
        json!(input.get("copies").and_then(|v| v.as_i64()).unwrap_or(1)),
    );
    put_opt(&mut fields, input, "page_range");
    fields.insert("status".into(), json!("queued"));
    insert_row(uow, "print_jobs", &id, fields)?;
    Ok(vec![change("print_jobs", &id, "status", None, Some("queued"))])
}

fn run_print(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let job = load(uow, "print_jobs", id)?;
    let version_id = job["document_version_id"].as_str().unwrap_or("");
    let bytes = if version_id.is_empty() {
        CraftPdf
            .write_lines(job["title"].as_str().unwrap_or("Print"), &["Saved as PDF".into()])
            .map_err(invalid)?
    } else {
        let version = load(uow, "document_versions", version_id)?;
        load_payload(uow, version["blob_sha256"].as_str().unwrap_or(""))?
    };
    let printer = job["printer_name"].as_str().unwrap_or("");
    let spooler = CraftPrintSpooler;
    let printers = spooler.list_printers().unwrap_or_default();
    let status = if printer.is_empty() || !printers.iter().any(|name| name == printer) {
        "saved"
    } else {
        match spooler.submit_pdf(printer, &bytes) {
            Ok(_) => "done",
            Err(_) => "saved",
        }
    };
    let mut fields = Map::new();
    fields.insert("status".into(), json!(status));
    uow.update_synced("print_jobs", id, &fields).map_err(conflict)?;
    Ok(vec![change("print_jobs", id, "status", Some("queued"), Some(status))])
}

fn list_documents(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    if let Some(job) = input.get("job_id").and_then(|v| v.as_str()) {
        return Ok(Value::Array(
            ca_storage_sqlite::list_rows_eq(conn, scope, "documents", "job_id", job).map_err(conflict)?,
        ));
    }
    list(conn, scope, "documents")
}

fn get_document(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut row = get_row_value(conn, scope, "documents", input)?;
    let versions = ca_storage_sqlite::list_rows_eq(
        conn,
        scope,
        "document_versions",
        "document_id",
        row["id"].as_str().unwrap_or(""),
    )
    .map_err(conflict)?;
    row["versions"] = json!(versions.clone());
    let version_id = row["current_version_id"].as_str().unwrap_or("");
    if let Some(version) = versions.iter().find(|item| item["id"].as_str() == Some(version_id)) {
        row["preview_text"] = version["extracted_text"].clone();
        row["untrusted_content"] = json!(true);
    }
    Ok(row)
}

fn get_document_text(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let doc = get_document(conn, scope, input)?;
    let version_id = doc["current_version_id"].as_str().unwrap_or("");
    let version = ca_storage_sqlite::get_row(conn, scope, "document_versions", version_id)
        .map_err(conflict)?
        .unwrap_or(json!({}));
    let text = version["extracted_text"].as_str().unwrap_or("").to_string();
    Ok(json!({
        "document_id": doc["id"],
        "title": doc["title"],
        "text": text,
        "untrusted_content": true,
        "untrusted": true
    }))
}

fn get_proposal(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut row = get_row_value(conn, scope, "client_proposals", input)?;
    let id = row["id"].as_str().unwrap_or("").to_string();
    row["lines"] = json!(
        ca_storage_sqlite::list_rows_eq(conn, scope, "client_proposal_lines", "proposal_id", &id).map_err(conflict)?
    );
    row["options"] = json!(
        ca_storage_sqlite::list_rows_eq(conn, scope, "client_proposal_options", "proposal_id", &id)
            .map_err(conflict)?
    );
    row["allowances"] = json!(
        ca_storage_sqlite::list_rows_eq(conn, scope, "client_proposal_allowances", "proposal_id", &id)
            .map_err(conflict)?
    );
    row["exclusions"] = json!(
        ca_storage_sqlite::list_rows_eq(conn, scope, "client_proposal_exclusions", "proposal_id", &id)
            .map_err(conflict)?
    );
    row["milestones"] = json!(
        ca_storage_sqlite::list_rows_eq(conn, scope, "payment_milestones", "proposal_id", &id).map_err(conflict)?
    );
    let total = row["total_minor"].as_i64().unwrap_or(0) + row["selected_options_total_minor"].as_i64().unwrap_or(0);
    let milestones = row["milestones"].as_array().cloned().unwrap_or_default();
    let (_, difference) = validate_milestones(&milestones, total);
    row["milestone_difference_minor"] = json!(difference);
    row["milestone_difference"] = json!(format_currency_minor(difference));
    Ok(row)
}

fn preview_proposal(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let proposal = get_proposal(conn, scope, input)?;
    let template_id = proposal["template_id"].as_str().unwrap_or("");
    let template_row = ca_storage_sqlite::get_row(conn, scope, "document_templates", template_id)
        .map_err(conflict)?
        .unwrap_or(
            json!({"body": ca_doc_templates::seed_template_json("proposal", proposal["detail_level"].as_str())}),
        );
    let template = parse_template(template_row["body"].as_str().unwrap_or("{}")).map_err(invalid)?;
    let merge = merge_from_proposal(conn, scope, &proposal)?;
    let rendered = render_template(&template, &merge, &proposal, ResolveMode::Preview).map_err(invalid)?;
    let pdf = CraftPdf
        .write_lines(&rendered.title, &rendered.lines)
        .map_err(invalid)?;
    Ok(json!({
        "title": rendered.title,
        "header": rendered.header,
        "footer": rendered.footer,
        "lines": rendered.lines,
        "text": rendered.lines.join("\n"),
        "pdf_sha256": hex::encode(Sha256::digest(&pdf)),
        "missing": rendered.missing,
        "draft_mark": "DRAFT — not sent"
    }))
}

fn diff_versions(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let left = get_proposal(conn, scope, &json!({"id": req(input, "left_id")?}))?;
    let right = get_proposal(conn, scope, &json!({"id": req(input, "right_id")?}))?;
    Ok(diff_proposals(&left, &right))
}

fn get_contract(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut row = get_row_value(conn, scope, "contracts", input)?;
    let id = row["id"].as_str().unwrap_or("").to_string();
    row["clauses"] = json!(
        ca_storage_sqlite::list_rows_eq(conn, scope, "contract_clause_inclusions", "contract_id", &id)
            .map_err(conflict)?
    );
    Ok(row)
}

fn verify_signature(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let request = get_row_value(conn, scope, "signature_requests", input)?;
    let version_id = request["signed_document_version_id"].as_str().unwrap_or("");
    if version_id.is_empty() {
        return Ok(json!({"status": "unsigned"}));
    }
    let version = ca_storage_sqlite::get_row(conn, scope, "document_versions", version_id)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found("signed version missing"))?;
    let sha = version["blob_sha256"].as_str().unwrap_or("");
    let payload = load_payload_conn(conn, sha)?;
    let recomputed = hex::encode(Sha256::digest(&payload));
    let expected = request["signed_sha256"].as_str().unwrap_or(sha);
    let status = if recomputed == expected && recomputed == sha {
        "valid"
    } else {
        "tampered"
    };
    Ok(json!({"status": status, "sha256": recomputed, "expected": expected}))
}

fn printers() -> Result<Value, CommandError> {
    let names = CraftPrintSpooler.list_printers().unwrap_or_default();
    Ok(json!({"printers": names, "save_as_pdf": true}))
}

fn branding(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Value, CommandError> {
    let rows = ca_storage_sqlite::list_rows(conn, scope, "company_branding", "", &[]).map_err(conflict)?;
    Ok(rows.into_iter().next().unwrap_or(json!({})))
}

/// Milestone validation used by tests and commands.
pub fn validate_milestones(milestones: &[Value], total: i64) -> (bool, i64) {
    if milestones.is_empty() {
        return (false, total);
    }
    let percent_mode = milestones
        .iter()
        .all(|row| row["amount_kind"].as_str() == Some("percent"));
    if percent_mode {
        let sum: f64 = milestones
            .iter()
            .map(|row| {
                row["percent"]
                    .as_str()
                    .and_then(|v| v.parse::<f64>().ok())
                    .or_else(|| row["percent"].as_f64())
                    .unwrap_or(0.0)
            })
            .sum();
        let difference = ((100.0 - sum) * 100.0).round() as i64;
        (difference == 0, difference)
    } else {
        let sum: i64 = milestones
            .iter()
            .map(|row| row["amount_minor"].as_i64().unwrap_or(0))
            .sum();
        (sum == total, total - sum)
    }
}

/// Diff two proposal snapshots.
pub fn diff_proposals(left: &Value, right: &Value) -> Value {
    let left_lines = left["lines"].as_array().cloned().unwrap_or_default();
    let right_lines = right["lines"].as_array().cloned().unwrap_or_default();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed = Vec::new();
    for line in &right_lines {
        let desc = line["description"].as_str().unwrap_or("");
        match left_lines.iter().find(|row| row["description"].as_str() == Some(desc)) {
            None => added.push(line.clone()),
            Some(before) => {
                if before["extended_price_minor"] != line["extended_price_minor"]
                    || before["quantity"] != line["quantity"]
                {
                    changed.push(json!({"description": desc, "before": before, "after": line}));
                }
            }
        }
    }
    for line in &left_lines {
        let desc = line["description"].as_str().unwrap_or("");
        if !right_lines.iter().any(|row| row["description"].as_str() == Some(desc)) {
            removed.push(line.clone());
        }
    }
    json!({
        "added": added,
        "removed": removed,
        "changed": changed,
        "price_changed": left["total_minor"] != right["total_minor"],
        "terms_changed": left["terms_text"] != right["terms_text"],
        "left_total_minor": left["total_minor"],
        "right_total_minor": right["total_minor"],
        "left_terms": left["terms_text"],
        "right_terms": right["terms_text"]
    })
}

fn render_proposal_uow(
    uow: &SqliteUnitOfWork<'_>,
    id: &str,
    mode: ResolveMode,
    draft: bool,
) -> Result<ca_doc_templates::RenderedDocument, CommandError> {
    let proposal = load(uow, "client_proposals", id)?;
    let mut full = proposal.clone();
    full["lines"] = json!(rows_eq(uow, "client_proposal_lines", "proposal_id", id)?);
    let template_id = proposal["template_id"].as_str().unwrap_or("");
    let body = if template_id.is_empty() {
        ca_doc_templates::seed_template_json("proposal", proposal["detail_level"].as_str()).to_string()
    } else {
        load(uow, "document_templates", template_id)?["body"]
            .as_str()
            .unwrap_or("{}")
            .to_string()
    };
    let template = parse_template(&body).map_err(invalid)?;
    let merge = merge_from_uow(uow, &full)?;
    let mut rendered = render_template(&template, &merge, &full, mode).map_err(invalid)?;
    if draft {
        rendered.lines.insert(0, "DRAFT — not sent".into());
    }
    Ok(rendered)
}

fn merge_from_uow(uow: &SqliteUnitOfWork<'_>, proposal: &Value) -> Result<MergeContext, CommandError> {
    let mut ctx = MergeContext {
        required: vec!["client.name".into(), "proposal.number".into()],
        ..MergeContext::default()
    };
    ctx.set("proposal.number", proposal["proposal_number"].as_str().unwrap_or(""));
    ctx.set(
        "proposal.total",
        proposal["total_minor"].as_i64().unwrap_or(0).to_string(),
    );
    ctx.set("proposal.intro", proposal["intro_text"].as_str().unwrap_or(""));
    ctx.set("proposal.terms", proposal["terms_text"].as_str().unwrap_or(""));
    ctx.set("proposal.valid_until", proposal["valid_until"].as_str().unwrap_or(""));
    ctx.set("detail_level", proposal["detail_level"].as_str().unwrap_or("itemized"));
    if let Some(job_id) = proposal["job_id"].as_str()
        && let Ok(job) = load(uow, "jobs", job_id)
    {
        ctx.set("job.number", job["job_number"].as_str().unwrap_or(""));
        ctx.set("job.name", job["name"].as_str().unwrap_or(""));
        if let Some(account_id) = job["account_id"].as_str()
            && let Ok(account) = load(uow, "accounts", account_id)
        {
            ctx.set("client.name", account["name"].as_str().unwrap_or("Client"));
        }
    }
    if ctx.get("client.name").is_none() {
        ctx.set("client.name", "Client");
    }
    if let Some(brand) = list_uow(uow, "company_branding")?.into_iter().next() {
        ctx.set("company.address", brand["address_text"].as_str().unwrap_or(""));
        ctx.set("company.license", brand["license_numbers"].as_str().unwrap_or(""));
        ctx.set("company.footer", brand["footer_text"].as_str().unwrap_or(""));
        ctx.set("company.logo", "Company logo");
    }
    ctx.set("company.name", "Contractor");
    Ok(ctx)
}

fn merge_from_proposal(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    proposal: &Value,
) -> Result<MergeContext, CommandError> {
    let mut ctx = MergeContext {
        required: vec!["client.name".into(), "proposal.number".into()],
        ..MergeContext::default()
    };
    ctx.set("proposal.number", proposal["proposal_number"].as_str().unwrap_or(""));
    ctx.set(
        "proposal.total",
        proposal["total_minor"].as_i64().unwrap_or(0).to_string(),
    );
    ctx.set("proposal.intro", proposal["intro_text"].as_str().unwrap_or(""));
    ctx.set("proposal.terms", proposal["terms_text"].as_str().unwrap_or(""));
    ctx.set("proposal.valid_until", proposal["valid_until"].as_str().unwrap_or(""));
    ctx.set("detail_level", proposal["detail_level"].as_str().unwrap_or("itemized"));
    if let Some(job_id) = proposal["job_id"].as_str()
        && let Ok(Some(job)) = ca_storage_sqlite::get_row(conn, scope, "jobs", job_id)
    {
        ctx.set("job.number", job["job_number"].as_str().unwrap_or(""));
        ctx.set("job.name", job["name"].as_str().unwrap_or(""));
        if let Some(account_id) = job["account_id"].as_str()
            && let Ok(Some(account)) = ca_storage_sqlite::get_row(conn, scope, "accounts", account_id)
        {
            ctx.set("client.name", account["name"].as_str().unwrap_or("Client"));
        }
    }
    if ctx.get("client.name").is_none() {
        ctx.set("client.name", "Client");
    }
    let brands = ca_storage_sqlite::list_rows(conn, scope, "company_branding", "", &[]).unwrap_or_default();
    if let Some(brand) = brands.first() {
        ctx.set("company.address", brand["address_text"].as_str().unwrap_or(""));
        ctx.set("company.license", brand["license_numbers"].as_str().unwrap_or(""));
        ctx.set("company.footer", brand["footer_text"].as_str().unwrap_or(""));
        ctx.set("company.logo", "Company logo");
    }
    ctx.set("company.name", "Contractor");
    Ok(ctx)
}

fn proposal_snapshot(uow: &SqliteUnitOfWork<'_>, id: &str) -> Result<Value, CommandError> {
    let mut proposal = load(uow, "client_proposals", id)?;
    proposal["lines"] = json!(rows_eq(uow, "client_proposal_lines", "proposal_id", id)?);
    proposal["options"] = json!(rows_eq(uow, "client_proposal_options", "proposal_id", id)?);
    proposal["allowances"] = json!(rows_eq(uow, "client_proposal_allowances", "proposal_id", id)?);
    proposal["exclusions"] = json!(rows_eq(uow, "client_proposal_exclusions", "proposal_id", id)?);
    proposal["milestones"] = json!(rows_eq(uow, "payment_milestones", "proposal_id", id)?);
    Ok(proposal)
}

fn store_version(
    uow: &mut SqliteUnitOfWork<'_>,
    document_id: &str,
    version_no: i64,
    input: &Value,
    immutable: bool,
) -> Result<String, CommandError> {
    let bytes = payload_bytes(input)?;
    let mime = opt(input, "mime").unwrap_or("application/octet-stream");
    let sha = store_payload(uow, &bytes, mime)?;
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("document_id".into(), json!(document_id));
    fields.insert("version_no".into(), json!(version_no));
    fields.insert("blob_sha256".into(), json!(sha));
    fields.insert(
        "file_name".into(),
        json!(opt(input, "file_name").unwrap_or("document.bin")),
    );
    fields.insert("mime".into(), json!(mime));
    fields.insert("size".into(), json!(bytes.len() as i64));
    fields.insert("note".into(), json!(opt(input, "note").unwrap_or("")));
    fields.insert("is_immutable".into(), json!(if immutable { 1 } else { 0 }));
    let text = opt(input, "text")
        .map(str::to_string)
        .unwrap_or_else(|| String::from_utf8_lossy(&bytes).into_owned());
    fields.insert("extracted_text".into(), json!(text));
    insert_row(uow, "document_versions", &id, fields)?;
    Ok(id)
}

fn payload_bytes(input: &Value) -> Result<Vec<u8>, CommandError> {
    if let Some(hex_text) = opt(input, "content_hex") {
        return hex::decode(hex_text).map_err(invalid);
    }
    if let Some(text) = opt(input, "text").or_else(|| opt(input, "content")) {
        return Ok(text.as_bytes().to_vec());
    }
    Ok(b"empty".to_vec())
}

fn store_payload(uow: &mut SqliteUnitOfWork<'_>, bytes: &[u8], mime: &str) -> Result<String, CommandError> {
    let sha = hex::encode(Sha256::digest(bytes));
    ca_storage_sqlite::put_document_payload(uow.tx(), &sha, mime, bytes, &uow.now_rfc3339()).map_err(conflict)?;
    Ok(sha)
}

fn load_payload(uow: &SqliteUnitOfWork<'_>, sha: &str) -> Result<Vec<u8>, CommandError> {
    load_payload_conn(uow.tx(), sha)
}

fn load_payload_conn(conn: &ca_storage_sqlite::Connection, sha: &str) -> Result<Vec<u8>, CommandError> {
    ca_storage_sqlite::get_document_payload(conn, sha).map_err(conflict)
}

fn default_folder(uow: &SqliteUnitOfWork<'_>, job_id: Option<&str>) -> Result<String, CommandError> {
    if let Some(job_id) = job_id {
        let folders = rows_eq(uow, "document_folders", "job_id", job_id)?;
        if let Some(folder) = folders.first() {
            return Ok(folder["id"].as_str().unwrap_or("").to_string());
        }
    }
    let folders = list_uow(uow, "document_folders")?;
    folders
        .first()
        .and_then(|row| row["id"].as_str().map(str::to_string))
        .ok_or_else(|| CommandError::validation("folder_id", "create a job folder first"))
}

fn folder_by_key(uow: &mut SqliteUnitOfWork<'_>, job_id: Option<&str>, key: &str) -> Result<String, CommandError> {
    if let Some(job_id) = job_id {
        ensure_job_folders(uow, job_id)?;
        let folders = rows_eq(uow, "document_folders", "job_id", job_id)?;
        if let Some(folder) = folders.iter().find(|row| row["template_key"].as_str() == Some(key)) {
            return Ok(folder["id"].as_str().unwrap_or("").to_string());
        }
    }
    default_folder(uow, job_id)
}

fn find_document_by_name(
    uow: &SqliteUnitOfWork<'_>,
    folder_id: &str,
    file_name: &str,
) -> Result<Option<String>, CommandError> {
    let docs = rows_eq(uow, "documents", "folder_id", folder_id)?;
    for doc in docs {
        let versions = rows_eq(
            uow,
            "document_versions",
            "document_id",
            doc["id"].as_str().unwrap_or(""),
        )?;
        if versions
            .iter()
            .any(|version| version["file_name"].as_str() == Some(file_name))
        {
            return Ok(doc["id"].as_str().map(str::to_string));
        }
    }
    Ok(None)
}

fn default_template_id(uow: &SqliteUnitOfWork<'_>, kind: &str, detail: Option<&str>) -> Result<String, CommandError> {
    let rows = list_uow(uow, "document_templates")?;
    rows.iter()
        .find(|row| {
            row["template_kind"].as_str() == Some(kind)
                && (detail.is_none() || row["detail_level"].as_str() == detail || row["detail_level"].is_null())
        })
        .or_else(|| rows.iter().find(|row| row["template_kind"].as_str() == Some(kind)))
        .and_then(|row| row["id"].as_str().map(str::to_string))
        .ok_or_else(|| CommandError::not_found("template missing"))
}

fn append_sig_event(uow: &mut SqliteUnitOfWork<'_>, request_id: &str, kind: &str) -> Result<(), CommandError> {
    let id = new_id(uow);
    let mut fields = Map::new();
    fields.insert("signature_request_id".into(), json!(request_id));
    fields.insert("event_kind".into(), json!(kind));
    fields.insert("actor_label".into(), json!(uow.actor().actor_id.to_canonical()));
    fields.insert("occurred_at".into(), json!(uow.now_rfc3339()));
    insert_row(uow, "signature_events", &id, fields)?;
    Ok(())
}

fn install_id(uow: &SqliteUnitOfWork<'_>) -> Result<String, CommandError> {
    ca_storage_sqlite::ensure_install_id(uow.tx(), &uow.actor().device_id.to_canonical()).map_err(conflict)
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

fn list(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, table: &str) -> Result<Value, CommandError> {
    Ok(Value::Array(
        ca_storage_sqlite::list_rows(conn, scope, table, "", &[]).map_err(conflict)?,
    ))
}

fn list_named(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    order: &str,
) -> Result<Value, CommandError> {
    Ok(Value::Array(
        ca_storage_sqlite::list_rows_named(conn, scope, table, order).map_err(conflict)?,
    ))
}

fn get_row(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    get_row_value(conn, scope, table, input)
}

fn get_row_value(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    table: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let id = req(input, "id")?;
    ca_storage_sqlite::get_row(conn, scope, table, id)
        .map_err(conflict)?
        .ok_or_else(|| CommandError::not_found(format!("{table} not found")))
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
                "id" | "dry_run" | "idempotency_key" | "content_hex" | "content" | "text" | "consent" | "milestones"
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

fn invalid(err: impl ToString) -> CommandError {
    CommandError::validation("input", err.to_string())
}
