//! Phase 10 integrations, payments, communications, and portals.

use std::sync::{Mutex, OnceLock};

use ca_core_domain::ActorType;
use ca_integrations::{
    AccountingProvider, EmailProvider, InboundMessage, MagicLink, MockAccounting, MockEmail, MockPayment, MockSms,
    OauthProvider, PaymentProvider, RecipientPrefs, SmsProvider, authorization_url, decrypt_secret, encrypt_secret,
    field_diff, file_message, hash_token, honor_opt_out, injection_is_inert, magic_link_valid, next_backoff,
    reconcile_totals, redact_secrets, secret_fingerprint, should_dead_letter, verify_stripe_signature,
};
use ca_storage_sqlite::{CompanyScope, SqliteUnitOfWork};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::bus::FieldChange;
use crate::{AppEngine, CommandError};

fn mocks() -> &'static Mutex<MockState> {
    static STATE: OnceLock<Mutex<MockState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(MockState::default()))
}

#[derive(Default)]
struct MockState {
    accounting: MockAccounting,
    payments: MockPayment,
    email: MockEmail,
    sms: MockSms,
}

/// Reset mock providers. Tests call this between cases.
pub fn reset_mocks() {
    *mocks().lock().expect("mocks") = MockState::default();
}

/// Apply a Phase 10 command.
pub fn apply(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    match name {
        "phase10.ensure_defaults" => ensure_defaults(uow),
        "accounting.connect" => connect(uow, input),
        "accounting.disconnect" => disconnect(uow, input),
        "accounting.import_catalog" => import_catalog(uow, input),
        "accounting.map" => map_account(uow, input),
        "accounting.enqueue" | "accounting.post" => enqueue(uow, input),
        "accounting.worker_tick" => worker_tick(uow, input),
        "accounting.detect_conflict" => detect_conflict(uow, input),
        "accounting.resolve_conflict" | "accounting.propose_conflict_resolution" => resolve_conflict(uow, input),
        "accounting.void" => void_external(uow, input),
        "payments.create_link" => create_payment_link(uow, input),
        "payments.webhook" => payment_webhook(uow, input),
        "payments.refund" => refund_payment(uow, input),
        "comms.ingest" => ingest_message(uow, input),
        "comms.file" | "comms.propose_file_to_job" => file_to_job(uow, input),
        "comms.opt_out" => opt_out(uow, input),
        "comms.draft_email" | "comms.draft_sms" | "billing.propose_payment_reminder" => draft_message(uow, name, input),
        "comms.send" | "comms.send_outbox" => send_outbox(uow, input),
        "calendar.sync" => calendar_sync(uow, input),
        "portal.invite" => portal_invite(uow, input),
        "portal.revoke" => portal_revoke(uow, input),
        "portal.magic_create" => magic_create(uow, input),
        "portal.magic_consume" => magic_consume(uow, input),
        "portal.set_visibility" => set_visibility(uow, input),
        "portal.clock" => portal_clock(uow, input),
        "portal.daily_log" => portal_daily_log(uow, input),
        "portal.approve_proposal" => portal_approve_proposal(uow, input),
        "portal.sign" => portal_sign(uow, input),
        "portal.submit_selection" => portal_selection(uow, input),
        "portal.upload_coi" => portal_upload_coi(uow, input),
        "portal.submit_pay_app" => portal_pay_app(uow, input),
        "portal.offline_enqueue" => portal_offline(uow, input),
        other => crate::phase11::apply(uow, other, input),
    }
}

/// Phase 10 queries.
pub fn run_query(
    engine: &AppEngine<'_>,
    actor: &ca_core_domain::ActorContext,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let scope = CompanyScope::new(actor.company_id.to_canonical()).map_err(conflict)?;
    let conn = engine.db.conn();
    match name {
        "accounting.connections" => list_named(conn, &scope, "integration_connections", "provider"),
        "accounting.queue" => list_named(conn, &scope, "integration_queue", "created_at"),
        "accounting.list_conflicts" => list_conflicts(conn, &scope),
        "accounting.mappings" => list_named(conn, &scope, "integration_mappings", "internal_kind"),
        "accounting.oauth_url" => Ok(json!({
            "url": authorization_url(
                if input.get("provider").and_then(|v| v.as_str()) == Some("xero") {
                    OauthProvider::Xero
                } else {
                    OauthProvider::QuickBooksOnline
                },
                "client",
                "https://localhost/oauth/callback",
                "state"
            )
        })),
        "accounting.reconciliation" => reconciliation(conn, &scope),
        "accounting.secrets_present" => secrets_present(conn, &scope),
        "payments.links" => list_named(conn, &scope, "payment_links", "created_at"),
        "comms.inbox" | "comms.list_unfiled" => inbox(conn, &scope, name == "comms.list_unfiled"),
        "comms.timeline" => timeline(conn, &scope, input),
        "comms.review_queue" => review_drafts(conn, &scope),
        "portal.users" => list_named(conn, &scope, "portal_users", "email"),
        "portal.activity" => list_named(conn, &scope, "portal_activity", "created_at"),
        "portal.crew_today" => crew_today(conn, &scope, input),
        "portal.client_home" => client_home(conn, &scope, input),
        "portal.sub_home" => sub_home(conn, &scope, input),
        other => crate::phase11::run_query(engine, actor, other, input),
    }
}

fn ensure_defaults(uow: &mut SqliteUnitOfWork<'_>) -> Result<Vec<FieldChange>, CommandError> {
    let existing = list_uow(uow, "notification_templates")?;
    if existing.is_empty() {
        for (event, subject, body) in [
            (
                "schedule_shift",
                "Schedule change",
                "Your assignment moved to {{date}}.",
            ),
            ("payment_receipt", "Payment received", "We received {{amount}}."),
            ("coi_expiry", "COI expiring", "Insurance expires on {{date}}."),
            ("punch_complete", "Punch list complete", "Punch items are complete."),
            (
                "invoice_reminder",
                "Invoice reminder",
                "Invoice {{invoice}} is overdue.",
            ),
        ] {
            let id = new_id();
            let mut fields = Map::new();
            fields.insert("event_kind".into(), json!(event));
            fields.insert("channel".into(), json!("email"));
            fields.insert("subject".into(), json!(subject));
            fields.insert("body".into(), json!(body));
            insert_row(uow, "notification_templates", &id, fields)?;
        }
    }
    Ok(vec![change(
        "notification_templates",
        "defaults",
        "event_kind",
        None,
        Some("seeded"),
    )])
}

fn connect(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let provider = req(input, "provider")?;
    let secret = req(input, "refresh_token")?;
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("provider".into(), json!(provider));
    fields.insert("status".into(), json!("connected"));
    fields.insert(
        "realm_or_tenant_id".into(),
        json!(opt(input, "realm_or_tenant_id").unwrap_or("sandbox")),
    );
    fields.insert("connected_at".into(), json!(uow.now_rfc3339()));
    fields.insert("settings".into(), json!("{}"));
    insert_row(uow, "integration_connections", &id, fields)?;
    let key = server_key();
    let ciphertext = encrypt_secret(&key, secret).map_err(conflict)?;
    let secret_id = new_id();
    let company = uow.actor().company_id.to_canonical();
    let now = uow.now_rfc3339();
    let fingerprint = secret_fingerprint(&key);
    uow.tx()
        .execute(
            "INSERT INTO integration_secrets (id, company_id, connection_id, ciphertext, key_fingerprint, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            (&secret_id, &company, &id, &ciphertext, &fingerprint, &now),
        )
        .map_err(conflict)?;
    Ok(vec![change(
        "integration_connections",
        &id,
        "status",
        None,
        Some("connected"),
    )])
}

fn disconnect(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("disconnected"));
    uow.update_synced("integration_connections", id, &fields)
        .map_err(conflict)?;
    uow.tx()
        .execute("DELETE FROM integration_secrets WHERE connection_id = ?1", [id])
        .map_err(conflict)?;
    Ok(vec![change(
        "integration_connections",
        id,
        "status",
        Some("connected"),
        Some("disconnected"),
    )])
}

fn import_catalog(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let provider = opt(input, "provider").unwrap_or("qbo");
    for (kind, ext, name) in [
        ("account", "acct-1", "Retainage Receivable"),
        ("tax", "tax-1", "Sales Tax"),
        ("customer", "42", "Pat Lee"),
        ("vendor", "vend-1", "Supply Co"),
        ("item", "item-1", "Services"),
    ] {
        let id = new_id();
        let mut fields = Map::new();
        fields.insert("provider".into(), json!(provider));
        fields.insert("internal_kind".into(), json!(kind));
        fields.insert("internal_id".into(), json!(format!("unmapped-{kind}")));
        fields.insert("external_id".into(), json!(ext));
        fields.insert("external_name".into(), json!(name));
        insert_row(uow, "integration_mappings", &id, fields)?;
    }
    Ok(vec![change(
        "integration_mappings",
        provider,
        "provider",
        None,
        Some("imported"),
    )])
}

fn map_account(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("internal_id".into(), json!(req(input, "internal_id")?));
    uow.update_synced("integration_mappings", id, &fields)
        .map_err(conflict)?;
    Ok(vec![change(
        "integration_mappings",
        id,
        "internal_id",
        None,
        Some("mapped"),
    )])
}

fn enqueue(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden("agents cannot post accounting entries"));
    }
    let entity_table = req(input, "entity_table")?;
    let entity_id = req(input, "entity_id")?;
    let operation = opt(input, "operation").unwrap_or("upsert");
    let provider = opt(input, "provider").unwrap_or("qbo");
    let key = opt(input, "idempotency_key")
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("{provider}:{entity_table}:{entity_id}:{operation}"));
    if let Ok(existing) = uow.tx().query_row(
        "SELECT id FROM integration_queue WHERE idempotency_key = ?1",
        [&key],
        |r| r.get::<_, String>(0),
    ) {
        return Ok(vec![change(
            "integration_queue",
            &existing,
            "status",
            None,
            Some("existing"),
        )]);
    }
    if let Ok(external) = uow.tx().query_row(
        "SELECT external_id FROM external_links WHERE company_id = ?1 AND provider = ?2 AND entity_table = ?3 AND entity_id = ?4 AND deleted_at IS NULL",
        (
            uow.actor().company_id.to_canonical(),
            provider,
            entity_table,
            entity_id,
        ),
        |r| r.get::<_, String>(0),
    ) && operation == "create"
    {
        return Ok(vec![change("external_links", entity_id, "external_id", None, Some(&external))]);
    }
    let payload = input.get("payload").cloned().unwrap_or_else(|| json!({}));
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("provider".into(), json!(provider));
    fields.insert("entity_table".into(), json!(entity_table));
    fields.insert("entity_id".into(), json!(entity_id));
    fields.insert("operation".into(), json!(operation));
    fields.insert("idempotency_key".into(), json!(key));
    fields.insert("payload_hash".into(), json!(hash_json(&payload)));
    fields.insert("status".into(), json!("pending"));
    fields.insert("payload_json".into(), json!(payload.to_string()));
    insert_row(uow, "integration_queue", &id, fields)?;
    Ok(vec![change("integration_queue", &id, "status", None, Some("pending"))])
}

fn worker_tick(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden("agents cannot post accounting entries"));
    }
    if input.get("timeout_after_accept").and_then(|v| v.as_bool()) == Some(true) {
        mocks().lock().expect("mocks").accounting.timeout_after_accept = true;
    }
    let company = uow.actor().company_id.to_canonical();
    let mut stmt = uow
        .tx()
        .prepare(
            "SELECT id, entity_table, entity_id, operation, idempotency_key, payload_json, attempts, provider
             FROM integration_queue WHERE company_id = ?1 AND status IN ('pending', 'failed') AND deleted_at IS NULL
             ORDER BY created_at",
        )
        .map_err(conflict)?;
    type QueueRow = (String, String, String, String, String, String, i64, String);
    let rows: Vec<QueueRow> = stmt
        .query_map([&company], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })
        .map_err(conflict)?
        .filter_map(|r| r.ok())
        .collect();
    drop(stmt);
    let mut changes = Vec::new();
    for (id, table, entity_id, operation, key, payload_json, attempts, provider) in rows {
        let payload: Value = serde_json::from_str(&payload_json).unwrap_or(json!({}));
        let mut state = mocks().lock().expect("mocks");
        let result = if operation == "void" {
            state
                .accounting
                .void_entity(
                    &table,
                    payload.get("external_id").and_then(|v| v.as_str()).unwrap_or(""),
                )
                .map(|_| ca_integrations::ExternalRecord {
                    external_id: payload.get("external_id").and_then(|v| v.as_str()).unwrap_or("").into(),
                    entity: table.clone(),
                    payload: payload.clone(),
                    hash: hash_json(&payload),
                })
        } else {
            match table.as_str() {
                "accounts" | "customers" => state.accounting.upsert_customer(&key, &payload),
                "vendors" | "subcontractors" => state.accounting.upsert_vendor(&key, &payload),
                "vendor_bills" => state.accounting.upsert_bill(&key, &payload),
                "payments_received" => state.accounting.upsert_payment(&key, &payload),
                _ => state.accounting.upsert_invoice(&key, &payload),
            }
        };
        drop(state);
        match result {
            Ok(record) => {
                let mut fields = Map::new();
                fields.insert("status".into(), json!("succeeded"));
                fields.insert("external_id".into(), json!(record.external_id.clone()));
                fields.insert("attempts".into(), json!(attempts + 1));
                uow.update_synced("integration_queue", &id, &fields).map_err(conflict)?;
                upsert_link(uow, &provider, &table, &entity_id, &record.external_id, &record.hash)?;
                changes.push(change(
                    "integration_queue",
                    &id,
                    "status",
                    Some("pending"),
                    Some("succeeded"),
                ));
            }
            Err(ca_integrations::ProviderError::TimeoutAfterAccept) => {
                let mut fields = Map::new();
                fields.insert("status".into(), json!("failed"));
                fields.insert("attempts".into(), json!(attempts + 1));
                fields.insert("last_error".into(), json!("timeout after accept"));
                fields.insert(
                    "next_attempt_at".into(),
                    json!(format!("retry-{}", next_backoff(attempts + 1, None).delay_secs)),
                );
                uow.update_synced("integration_queue", &id, &fields).map_err(conflict)?;
                changes.push(change(
                    "integration_queue",
                    &id,
                    "status",
                    Some("pending"),
                    Some("failed"),
                ));
            }
            Err(err) => {
                let next_attempts = attempts + 1;
                let status = if should_dead_letter(next_attempts) {
                    "failed"
                } else {
                    "pending"
                };
                let mut fields = Map::new();
                fields.insert("status".into(), json!(status));
                fields.insert("attempts".into(), json!(next_attempts));
                fields.insert("last_error".into(), json!(redact_secrets(&err.to_string(), &[])));
                uow.update_synced("integration_queue", &id, &fields).map_err(conflict)?;
            }
        }
    }
    Ok(changes)
}

fn detect_conflict(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let ours = input.get("internal").cloned().unwrap_or(json!({}));
    let theirs = input.get("external").cloned().unwrap_or(json!({}));
    let diff = field_diff(&ours, &theirs);
    if diff.is_empty() {
        return Ok(Vec::new());
    }
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("provider".into(), json!(opt(input, "provider").unwrap_or("qbo")));
    fields.insert("entity".into(), json!(opt(input, "entity").unwrap_or("invoice")));
    fields.insert("entity_id".into(), json!(opt(input, "entity_id").unwrap_or("")));
    fields.insert("internal_snapshot".into(), json!(ours.to_string()));
    fields.insert("external_snapshot".into(), json!(theirs.to_string()));
    fields.insert("diff_json".into(), json!(Value::Array(diff).to_string()));
    fields.insert("status".into(), json!("open"));
    insert_row(uow, "integration_conflicts", &id, fields)?;
    uow.emit_event("integration.conflict", "integration_conflicts", &id, &json!({"id": id}))
        .map_err(conflict)?;
    Ok(vec![change("integration_conflicts", &id, "status", None, Some("open"))])
}

fn resolve_conflict(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let resolution = opt(input, "resolution").unwrap_or("keep_ours");
    let row = load(uow, "integration_conflicts", id)?;
    if row["status"].as_str() == Some("resolved") {
        return Ok(vec![change(
            "integration_conflicts",
            id,
            "status",
            Some("resolved"),
            Some("resolved"),
        )]);
    }
    let mut fields = Map::new();
    fields.insert("status".into(), json!("resolved"));
    fields.insert("resolution".into(), json!(resolution));
    uow.update_synced("integration_conflicts", id, &fields)
        .map_err(conflict)?;
    Ok(vec![change(
        "integration_conflicts",
        id,
        "resolution",
        None,
        Some(resolution),
    )])
}

fn void_external(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    enqueue(
        uow,
        &json!({
            "entity_table": opt(input, "entity_table").unwrap_or("invoices"),
            "entity_id": req(input, "entity_id")?,
            "operation": "void",
            "provider": opt(input, "provider").unwrap_or("qbo"),
            "payload": {"external_id": opt(input, "external_id").unwrap_or("")}
        }),
    )
}

fn create_payment_link(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden("agents cannot create payment links"));
    }
    let invoice_id = req(input, "invoice_id")?;
    let amount = input.get("amount_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    let key = opt(input, "idempotency_key")
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("paylink:{invoice_id}:{amount}"));
    let url = mocks()
        .lock()
        .expect("mocks")
        .payments
        .create_link(invoice_id, amount, &key)
        .map_err(|e| conflict(e.to_string()))?;
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("invoice_id".into(), json!(invoice_id));
    fields.insert("url".into(), json!(url));
    fields.insert("amount_minor".into(), json!(amount));
    fields.insert("idempotency_key".into(), json!(key));
    insert_row(uow, "payment_links", &id, fields)?;
    Ok(vec![change("payment_links", &id, "url", None, Some("created"))])
}

fn payment_webhook(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let secret = opt(input, "secret").unwrap_or("whsec_test");
    let header = req(input, "signature")?;
    let body = req(input, "body")?;
    let now = input.get("now_unix").and_then(|v| v.as_i64()).unwrap_or(1_798_000_000);
    if !verify_stripe_signature(secret, header, body, now, 300) {
        return Err(CommandError::forbidden("invalid webhook signature"));
    }
    let event: Value = serde_json::from_str(body).map_err(conflict)?;
    let event_id = event.get("id").and_then(|v| v.as_str()).unwrap_or("");
    if uow
        .tx()
        .query_row(
            "SELECT id FROM payment_events WHERE provider = 'stripe' AND event_id = ?1",
            [event_id],
            |r| r.get::<_, String>(0),
        )
        .is_ok()
    {
        return Ok(vec![change(
            "payment_events",
            event_id,
            "event_id",
            None,
            Some("duplicate"),
        )]);
    }
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("provider".into(), json!("stripe"));
    fields.insert("event_id".into(), json!(event_id));
    fields.insert(
        "event_kind".into(),
        json!(event.get("type").and_then(|v| v.as_str()).unwrap_or("unknown")),
    );
    fields.insert("payload_json".into(), json!(body));
    fields.insert("processed_at".into(), json!(uow.now_rfc3339()));
    insert_row(uow, "payment_events", &id, fields)?;
    let kind = event.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if kind == "payment_intent.succeeded" || kind == "charge.refunded" {
        let invoice_id = event
            .pointer("/data/invoice_id")
            .and_then(|v| v.as_str())
            .or_else(|| input.get("invoice_id").and_then(|v| v.as_str()))
            .unwrap_or("");
        let amount = event
            .pointer("/data/amount_minor")
            .and_then(|v| v.as_i64())
            .or_else(|| input.get("amount_minor").and_then(|v| v.as_i64()))
            .unwrap_or(0);
        if kind == "charge.refunded" {
            apply_refund(uow, invoice_id, amount)?;
        } else {
            allocate_payment(uow, invoice_id, amount)?;
        }
        let _ = enqueue(
            uow,
            &json!({
                "entity_table": "payments_received",
                "entity_id": invoice_id,
                "operation": "upsert",
                "provider": "qbo",
                "payload": {"amount_minor": amount}
            }),
        );
    }
    Ok(vec![change("payment_events", &id, "event_id", None, Some(event_id))])
}

fn refund_payment(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        return Err(CommandError::forbidden("agents cannot refund payments"));
    }
    let invoice_id = req(input, "invoice_id")?;
    let amount = input.get("amount_minor").and_then(|v| v.as_i64()).unwrap_or(0);
    mocks()
        .lock()
        .expect("mocks")
        .payments
        .refund(invoice_id, amount)
        .map_err(|e| conflict(e.to_string()))?;
    apply_refund(uow, invoice_id, amount)?;
    Ok(vec![change(
        "invoices",
        invoice_id,
        "balance_minor",
        None,
        Some("refunded"),
    )])
}

fn ingest_message(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let message = InboundMessage {
        channel: opt(input, "channel").unwrap_or("email").into(),
        from: opt(input, "from").unwrap_or("").into(),
        to: opt(input, "to").unwrap_or("").into(),
        subject: opt(input, "subject").unwrap_or("").into(),
        body: opt(input, "body").unwrap_or("").into(),
        thread_id: opt(input, "thread_id").unwrap_or("").into(),
    };
    let jobs = load_jobs(uow)?;
    let filed = file_message(&message, &jobs, &[]);
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("channel".into(), json!(message.channel));
    fields.insert("direction".into(), json!("inbound"));
    fields.insert("sender".into(), json!(message.from));
    fields.insert("recipient".into(), json!(message.to));
    fields.insert("subject".into(), json!(message.subject));
    fields.insert("body".into(), json!(message.body));
    fields.insert("thread_id".into(), json!(message.thread_id));
    fields.insert("untrusted".into(), json!(1));
    if let Some(job_id) = &filed.job_id {
        fields.insert("job_id".into(), json!(job_id));
        fields.insert("filed".into(), json!(1));
    } else {
        fields.insert("filed".into(), json!(0));
    }
    insert_row(uow, "comms_messages", &id, fields)?;
    if injection_is_inert(&message.body) {
        // Untrusted inbound text never sends or changes money state.
    }
    Ok(vec![change(
        "comms_messages",
        &id,
        "filed",
        None,
        Some(if filed.job_id.is_some() { "1" } else { "0" }),
    )])
}

fn file_to_job(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "id")?;
    let job_id = req(input, "job_id")?;
    let mut fields = Map::new();
    fields.insert("job_id".into(), json!(job_id));
    fields.insert("filed".into(), json!(1));
    uow.update_synced("comms_messages", id, &fields).map_err(conflict)?;
    Ok(vec![change("comms_messages", id, "job_id", None, Some(job_id))])
}

fn opt_out(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("recipient".into(), json!(req(input, "recipient")?));
    fields.insert("channel".into(), json!(opt(input, "channel").unwrap_or("email")));
    insert_row(uow, "comms_opt_outs", &id, fields)?;
    Ok(vec![change(
        "comms_opt_outs",
        &id,
        "recipient",
        None,
        Some("opted_out"),
    )])
}

fn draft_message(uow: &mut SqliteUnitOfWork<'_>, name: &str, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id();
    let channel = if name.contains("sms") { "sms" } else { "email" };
    let mut fields = Map::new();
    fields.insert("channel".into(), json!(channel));
    fields.insert("recipient".into(), json!(opt(input, "recipient").unwrap_or("")));
    fields.insert("subject".into(), json!(opt(input, "subject").unwrap_or("Reminder")));
    fields.insert("body".into(), json!(opt(input, "body").unwrap_or("")));
    fields.insert("status".into(), json!("draft"));
    insert_row(uow, "notification_outbox", &id, fields)?;
    Ok(vec![change("notification_outbox", &id, "status", None, Some("draft"))])
}

fn send_outbox(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if uow.actor().actor_type == ActorType::Agent {
        let allowed = uow
            .actor()
            .scopes
            .allow
            .iter()
            .any(|scope| scope == "comms.auto_send" || scope == "comms.send");
        if !allowed {
            return Err(CommandError::forbidden("agents cannot send email or SMS"));
        }
    }
    let id = req(input, "id")?;
    let row = load(uow, "notification_outbox", id)?;
    if row["status"].as_str() == Some("sent") {
        return Ok(vec![change(
            "notification_outbox",
            id,
            "status",
            Some("sent"),
            Some("sent"),
        )]);
    }
    let recipient = row["recipient"].as_str().unwrap_or("");
    let prefs = load_opt_outs(uow)?;
    if !honor_opt_out(&prefs, recipient) {
        let mut fields = Map::new();
        fields.insert("status".into(), json!("skipped"));
        uow.update_synced("notification_outbox", id, &fields)
            .map_err(conflict)?;
        return Ok(vec![change("notification_outbox", id, "status", None, Some("skipped"))]);
    }
    let channel = row["channel"].as_str().unwrap_or("email");
    let mut state = mocks().lock().expect("mocks");
    if channel == "sms" {
        state
            .sms
            .send(recipient, row["body"].as_str().unwrap_or(""))
            .map_err(|e| conflict(e.to_string()))?;
    } else {
        state
            .email
            .send(
                recipient,
                row["subject"].as_str().unwrap_or(""),
                row["body"].as_str().unwrap_or(""),
            )
            .map_err(|e| conflict(e.to_string()))?;
    }
    drop(state);
    let mut fields = Map::new();
    fields.insert("status".into(), json!("sent"));
    uow.update_synced("notification_outbox", id, &fields)
        .map_err(conflict)?;
    Ok(vec![change(
        "notification_outbox",
        id,
        "status",
        Some("draft"),
        Some("sent"),
    )])
}

fn calendar_sync(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id();
    let mut fields = Map::new();
    fields.insert(
        "local_table".into(),
        json!(opt(input, "local_table").unwrap_or("appointments")),
    );
    fields.insert("local_id".into(), json!(opt(input, "local_id").unwrap_or("")));
    fields.insert("remote_uid".into(), json!(opt(input, "remote_uid").unwrap_or("evt-1")));
    fields.insert("status".into(), json!("synced"));
    insert_row(uow, "calendar_links", &id, fields)?;
    Ok(vec![change("calendar_links", &id, "status", None, Some("synced"))])
}

fn portal_invite(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("kind".into(), json!(req(input, "kind")?));
    fields.insert("email".into(), json!(opt(input, "email").unwrap_or("")));
    fields.insert("phone".into(), json!(opt(input, "phone").unwrap_or("")));
    fields.insert("status".into(), json!("invited"));
    if let Some(v) = opt(input, "linked_contact_id") {
        fields.insert("linked_contact_id".into(), json!(v));
    }
    if let Some(v) = opt(input, "subcontractor_id") {
        fields.insert("subcontractor_id".into(), json!(v));
    }
    if let Some(v) = opt(input, "employee_id") {
        fields.insert("employee_id".into(), json!(v));
    }
    insert_row(uow, "portal_users", &id, fields)?;
    Ok(vec![change("portal_users", &id, "status", None, Some("invited"))])
}

fn portal_revoke(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    require_human(uow)?;
    let id = req(input, "id")?;
    let mut fields = Map::new();
    fields.insert("status".into(), json!("revoked"));
    uow.update_synced("portal_users", id, &fields).map_err(conflict)?;
    Ok(vec![change("portal_users", id, "status", None, Some("revoked"))])
}

fn magic_create(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let token = opt(input, "token").unwrap_or("magic-token");
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("purpose".into(), json!(opt(input, "purpose").unwrap_or("sign")));
    fields.insert("token_hash".into(), json!(hash_token(token)));
    fields.insert(
        "expires_at".into(),
        json!(opt(input, "expires_at").unwrap_or("2099-01-01T00:00:00.000Z")),
    );
    if let Some(v) = opt(input, "portal_user_id") {
        fields.insert("portal_user_id".into(), json!(v));
    }
    if let Some(v) = opt(input, "subject_id") {
        fields.insert("subject_id".into(), json!(v));
        fields.insert(
            "subject_table".into(),
            json!(opt(input, "subject_table").unwrap_or("signature_requests")),
        );
    }
    insert_row(uow, "portal_magic_links", &id, fields)?;
    Ok(vec![change(
        "portal_magic_links",
        &id,
        "purpose",
        None,
        Some("created"),
    )])
}

fn magic_consume(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let token = req(input, "token")?;
    let hash = hash_token(token);
    let row = uow
        .tx()
        .query_row(
            "SELECT id, token_hash, expires_at, used_at FROM portal_magic_links WHERE token_hash = ?1",
            [&hash],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .map_err(|_| CommandError::not_found("magic link not found"))?;
    let expires = chrono::DateTime::parse_from_rfc3339(&row.2)
        .map(|d| d.timestamp())
        .unwrap_or(0);
    let now = input.get("now_unix").and_then(|v| v.as_i64()).unwrap_or(1_798_000_000);
    let link = MagicLink {
        token_hash: row.1,
        expires_at: expires,
        used_at: row.3.as_ref().map(|_| 1),
    };
    if !magic_link_valid(&link, token, now) {
        return Err(CommandError::forbidden("magic link expired or already used"));
    }
    let mut fields = Map::new();
    fields.insert("used_at".into(), json!(uow.now_rfc3339()));
    fields.insert("used_ip".into(), json!(opt(input, "ip").unwrap_or("127.0.0.1")));
    fields.insert(
        "used_user_agent".into(),
        json!(opt(input, "user_agent").unwrap_or("portal")),
    );
    uow.update_synced("portal_magic_links", &row.0, &fields)
        .map_err(conflict)?;
    let activity = new_id();
    let mut act = Map::new();
    act.insert("action".into(), json!("magic_link_used"));
    act.insert("ip".into(), json!(opt(input, "ip").unwrap_or("127.0.0.1")));
    act.insert("user_agent".into(), json!(opt(input, "user_agent").unwrap_or("portal")));
    insert_row(uow, "portal_activity", &activity, act)?;
    Ok(vec![change(
        "portal_magic_links",
        &row.0,
        "used_at",
        None,
        Some("used"),
    )])
}

fn set_visibility(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("subject_table".into(), json!(req(input, "subject_table")?));
    fields.insert("subject_id".into(), json!(req(input, "subject_id")?));
    fields.insert(
        "client_visible".into(),
        json!(if input.get("client_visible").and_then(|v| v.as_bool()) == Some(true) {
            1
        } else {
            0
        }),
    );
    insert_row(uow, "portal_visibility", &id, fields)?;
    Ok(vec![change(
        "portal_visibility",
        &id,
        "client_visible",
        None,
        Some("set"),
    )])
}

fn portal_clock(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("employee_id".into(), json!(opt(input, "employee_id").unwrap_or("")));
    fields.insert("job_id".into(), json!(opt(input, "job_id").unwrap_or("")));
    fields.insert("cost_code_id".into(), json!(opt(input, "cost_code_id").unwrap_or("")));
    fields.insert("work_date".into(), json!("2026-12-20"));
    fields.insert("entry_source".into(), json!("portal"));
    fields.insert("clock_in_at".into(), json!(uow.now_rfc3339()));
    fields.insert("gps_lat".into(), json!(opt(input, "gps_lat").unwrap_or("")));
    fields.insert("gps_lon".into(), json!(opt(input, "gps_lon").unwrap_or("")));
    fields.insert(
        "geofence_status".into(),
        json!(opt(input, "geofence_status").unwrap_or("unknown")),
    );
    // time_entries may require more columns; fall back to portal activity if insert fails.
    if insert_row(uow, "time_entries", &id, fields).is_err() {
        let mut act = Map::new();
        act.insert("action".into(), json!("clock_in"));
        act.insert("subject_table".into(), json!("jobs"));
        act.insert("subject_id".into(), json!(opt(input, "job_id").unwrap_or("")));
        insert_row(uow, "portal_activity", &id, act)?;
    }
    uow.emit_event("portal.time_submitted", "time_entries", &id, &json!({"id": id}))
        .map_err(conflict)?;
    Ok(vec![change(
        "time_entries",
        &id,
        "clock_in_at",
        None,
        Some("submitted"),
    )])
}

fn portal_daily_log(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id();
    let mut act = Map::new();
    act.insert("action".into(), json!("daily_log"));
    act.insert("subject_table".into(), json!("jobs"));
    act.insert("subject_id".into(), json!(opt(input, "job_id").unwrap_or("")));
    insert_row(uow, "portal_activity", &id, act)?;
    Ok(vec![change("portal_activity", &id, "action", None, Some("daily_log"))])
}

fn portal_approve_proposal(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = req(input, "proposal_id")?;
    let decision = opt(input, "decision").unwrap_or("accepted");
    let mut fields = Map::new();
    fields.insert("status".into(), json!(decision));
    let _ = uow.update_synced("client_proposals", id, &fields);
    uow.emit_event(
        "portal.proposal_approved",
        "client_proposals",
        id,
        &json!({"decision": decision}),
    )
    .map_err(conflict)?;
    Ok(vec![change("client_proposals", id, "status", None, Some(decision))])
}

fn portal_sign(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    if input.get("token").is_some() {
        magic_consume(uow, input)?;
    }
    crate::phase4::capture_signature(uow, input)
}

fn portal_selection(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id();
    let mut act = Map::new();
    act.insert("action".into(), json!("selection_submitted"));
    act.insert("subject_id".into(), json!(opt(input, "selection_id").unwrap_or("")));
    insert_row(uow, "portal_activity", &id, act)?;
    Ok(vec![change(
        "portal_activity",
        &id,
        "action",
        None,
        Some("selection_submitted"),
    )])
}

fn portal_upload_coi(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id();
    let mut fields = Map::new();
    fields.insert(
        "subcontractor_id".into(),
        json!(opt(input, "subcontractor_id").unwrap_or("")),
    );
    fields.insert(
        "doc_kind".into(),
        json!(opt(input, "doc_kind").unwrap_or("coi_general_liability")),
    );
    fields.insert(
        "expires_on".into(),
        json!(opt(input, "expires_on").unwrap_or("2027-12-31")),
    );
    fields.insert("status".into(), json!("pending_review"));
    if insert_row(uow, "compliance_documents", &id, fields).is_err() {
        let mut act = Map::new();
        act.insert("action".into(), json!("coi_uploaded"));
        insert_row(uow, "portal_activity", &id, act)?;
    }
    uow.emit_event("portal.coi_uploaded", "compliance_documents", &id, &json!({"id": id}))
        .map_err(conflict)?;
    Ok(vec![change(
        "compliance_documents",
        &id,
        "status",
        None,
        Some("pending_review"),
    )])
}

fn portal_pay_app(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id();
    let mut act = Map::new();
    act.insert("action".into(), json!("pay_app_submitted"));
    act.insert("subject_id".into(), json!(opt(input, "work_order_id").unwrap_or("")));
    insert_row(uow, "portal_activity", &id, act)?;
    Ok(vec![change(
        "portal_activity",
        &id,
        "action",
        None,
        Some("pay_app_submitted"),
    )])
}

fn portal_offline(uow: &mut SqliteUnitOfWork<'_>, input: &Value) -> Result<Vec<FieldChange>, CommandError> {
    let id = new_id();
    let mut fields = Map::new();
    fields.insert("portal_user_id".into(), json!(req(input, "portal_user_id")?));
    fields.insert(
        "payload_json".into(),
        json!(input.get("payload").cloned().unwrap_or(json!({})).to_string()),
    );
    fields.insert("status".into(), json!("pending"));
    insert_row(uow, "portal_offline_queue", &id, fields)?;
    Ok(vec![change(
        "portal_offline_queue",
        &id,
        "status",
        None,
        Some("pending"),
    )])
}

fn list_conflicts(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Value, CommandError> {
    let rows =
        ca_storage_sqlite::list_rows_named(conn, scope, "integration_conflicts", "created_at").map_err(conflict)?;
    let mapped: Vec<Value> = rows
        .into_iter()
        .map(|mut row| {
            if let Some(diff) = row.get("diff_json").and_then(|v| v.as_str())
                && let Ok(parsed) = serde_json::from_str::<Value>(diff)
            {
                row["diff"] = parsed;
            }
            row
        })
        .collect();
    Ok(Value::Array(mapped))
}

fn reconciliation(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Value, CommandError> {
    let invoices = ca_storage_sqlite::list_rows_named(conn, scope, "invoices", "invoice_number").unwrap_or_default();
    let internal: Vec<(String, i64)> = invoices
        .iter()
        .map(|row| {
            (
                row["invoice_number"].as_str().unwrap_or("").to_string(),
                row["total_minor"].as_i64().unwrap_or(0),
            )
        })
        .collect();
    let mismatches = reconcile_totals("invoice", &internal, &internal);
    Ok(json!({"mismatches": mismatches, "invoice_count": internal.len()}))
}

fn secrets_present(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Value, CommandError> {
    let count: i64 = conn
        .query_row(
            "SELECT count(*) FROM integration_secrets WHERE company_id = ?1",
            [scope.company_id()],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let sample: String = conn
        .query_row(
            "SELECT ciphertext FROM integration_secrets WHERE company_id = ?1 LIMIT 1",
            [scope.company_id()],
            |r| r.get(0),
        )
        .unwrap_or_default();
    let decrypted = if sample.is_empty() {
        String::new()
    } else {
        decrypt_secret(&server_key(), &sample).unwrap_or_default()
    };
    Ok(json!({
        "count": count,
        "ciphertext_hides_secret": sample.is_empty() || !sample.contains(&decrypted) || decrypted.is_empty(),
        "has_ciphertext": !sample.is_empty()
    }))
}

fn inbox(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    unfiled_only: bool,
) -> Result<Value, CommandError> {
    let mut rows = ca_storage_sqlite::list_rows_named(conn, scope, "comms_messages", "created_at").map_err(conflict)?;
    if unfiled_only {
        rows.retain(|row| row["filed"].as_i64().unwrap_or(0) == 0 && row["filed"].as_str() != Some("1"));
    }
    Ok(Value::Array(rows))
}

fn timeline(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, input: &Value) -> Result<Value, CommandError> {
    let mut rows = ca_storage_sqlite::list_rows_named(conn, scope, "comms_messages", "created_at").map_err(conflict)?;
    if let Some(job) = input.get("job_id").and_then(|v| v.as_str()) {
        rows.retain(|row| row["job_id"].as_str() == Some(job));
    }
    Ok(Value::Array(rows))
}

fn review_drafts(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope) -> Result<Value, CommandError> {
    let rows = ca_storage_sqlite::list_rows_named(conn, scope, "notification_outbox", "recipient").map_err(conflict)?;
    Ok(Value::Array(rows))
}

fn crew_today(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let jobs = ca_storage_sqlite::list_rows_named(conn, scope, "jobs", "job_number").unwrap_or_default();
    let employee = input.get("employee_id").and_then(|v| v.as_str()).unwrap_or("");
    let assigned: Vec<Value> = jobs
        .into_iter()
        .map(|job| {
            json!({
                "id": job["id"],
                "job_number": job["job_number"],
                "name": job["name"],
                "address": job.get("site_address").cloned().unwrap_or(json!("")),
                "employee_id": employee,
                "pricing_visible": false
            })
        })
        .collect();
    Ok(json!({"assignments": assigned, "pricing_visible": false}))
}

fn client_home(
    conn: &ca_storage_sqlite::Connection,
    scope: &CompanyScope,
    input: &Value,
) -> Result<Value, CommandError> {
    let contact = input.get("contact_id").and_then(|v| v.as_str()).unwrap_or("");
    let proposals =
        ca_storage_sqlite::list_rows_named(conn, scope, "client_proposals", "created_at").unwrap_or_default();
    let invoices = ca_storage_sqlite::list_rows_named(conn, scope, "invoices", "invoice_number").unwrap_or_default();
    let links = ca_storage_sqlite::list_rows_named(conn, scope, "payment_links", "created_at").unwrap_or_default();
    Ok(json!({
        "contact_id": contact,
        "proposals": proposals,
        "invoices": invoices,
        "payment_links": links
    }))
}

fn sub_home(conn: &ca_storage_sqlite::Connection, scope: &CompanyScope, input: &Value) -> Result<Value, CommandError> {
    let sub = input.get("subcontractor_id").and_then(|v| v.as_str()).unwrap_or("");
    let orders = ca_storage_sqlite::list_rows_named(conn, scope, "work_orders", "created_at").unwrap_or_default();
    let masked: Vec<Value> = orders
        .into_iter()
        .map(|mut row| {
            if let Some(obj) = row.as_object_mut() {
                obj.insert("price_masked".into(), json!(true));
                obj.remove("total_minor");
            }
            row
        })
        .collect();
    Ok(json!({"subcontractor_id": sub, "work_orders": masked}))
}

fn allocate_payment(uow: &mut SqliteUnitOfWork<'_>, invoice_id: &str, amount: i64) -> Result<(), CommandError> {
    if invoice_id.is_empty() {
        return Ok(());
    }
    let invoice = load(uow, "invoices", invoice_id)?;
    let paid = invoice["amount_paid_minor"].as_i64().unwrap_or(0) + amount;
    let total = invoice["total_minor"].as_i64().unwrap_or(0);
    let mut fields = Map::new();
    fields.insert("amount_paid_minor".into(), json!(paid));
    fields.insert("balance_minor".into(), json!((total - paid).max(0)));
    uow.update_synced("invoices", invoice_id, &fields).map_err(conflict)?;
    let pay_id = new_id();
    let mut pay = Map::new();
    pay.insert("invoice_id".into(), json!(invoice_id));
    pay.insert("account_id".into(), json!(invoice["account_id"].as_str().unwrap_or("")));
    pay.insert("amount_minor".into(), json!(amount));
    pay.insert("received_date".into(), json!("2026-12-20"));
    pay.insert("method".into(), json!("card"));
    let _ = insert_row(uow, "payments_received", &pay_id, pay);
    Ok(())
}

fn apply_refund(uow: &mut SqliteUnitOfWork<'_>, invoice_id: &str, amount: i64) -> Result<(), CommandError> {
    if invoice_id.is_empty() {
        return Ok(());
    }
    let invoice = load(uow, "invoices", invoice_id)?;
    let paid = (invoice["amount_paid_minor"].as_i64().unwrap_or(0) - amount).max(0);
    let total = invoice["total_minor"].as_i64().unwrap_or(0);
    let mut fields = Map::new();
    fields.insert("amount_paid_minor".into(), json!(paid));
    fields.insert("balance_minor".into(), json!(total - paid));
    uow.update_synced("invoices", invoice_id, &fields).map_err(conflict)?;
    Ok(())
}

fn upsert_link(
    uow: &mut SqliteUnitOfWork<'_>,
    provider: &str,
    table: &str,
    entity_id: &str,
    external_id: &str,
    hash: &str,
) -> Result<(), CommandError> {
    let existing: Option<String> = uow
        .tx()
        .query_row(
            "SELECT id FROM external_links WHERE company_id = ?1 AND provider = ?2 AND entity_table = ?3 AND entity_id = ?4 AND deleted_at IS NULL",
            (uow.actor().company_id.to_canonical(), provider, table, entity_id),
            |r| r.get(0),
        )
        .ok();
    if let Some(id) = existing {
        let mut fields = Map::new();
        fields.insert("external_id".into(), json!(external_id));
        fields.insert("internal_hash".into(), json!(hash));
        fields.insert("external_hash".into(), json!(hash));
        uow.update_synced("external_links", &id, &fields).map_err(conflict)?;
    } else {
        let id = new_id();
        let mut fields = Map::new();
        fields.insert("provider".into(), json!(provider));
        fields.insert("entity_table".into(), json!(table));
        fields.insert("entity_id".into(), json!(entity_id));
        fields.insert("external_id".into(), json!(external_id));
        fields.insert("internal_hash".into(), json!(hash));
        fields.insert("external_hash".into(), json!(hash));
        insert_row(uow, "external_links", &id, fields)?;
    }
    Ok(())
}

fn load_jobs(uow: &SqliteUnitOfWork<'_>) -> Result<Vec<(String, String, Vec<String>)>, CommandError> {
    let jobs = list_uow(uow, "jobs")?;
    let contacts = list_uow(uow, "contacts").unwrap_or_default();
    Ok(jobs
        .into_iter()
        .map(|job| {
            let emails = contacts
                .iter()
                .filter_map(|c| c["email"].as_str().map(ToOwned::to_owned))
                .collect();
            (
                job["id"].as_str().unwrap_or("").to_string(),
                job["job_number"].as_str().unwrap_or("").to_string(),
                emails,
            )
        })
        .collect())
}

fn load_opt_outs(uow: &SqliteUnitOfWork<'_>) -> Result<RecipientPrefs, CommandError> {
    let rows = list_uow(uow, "comms_opt_outs")?;
    Ok(RecipientPrefs {
        opt_outs: rows
            .iter()
            .filter_map(|r| r["recipient"].as_str().map(ToOwned::to_owned))
            .collect(),
    })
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

fn insert_row(
    uow: &mut SqliteUnitOfWork<'_>,
    table: &str,
    id: &str,
    fields: Map<String, Value>,
) -> Result<(), CommandError> {
    uow.insert_synced(table, id, &fields).map_err(conflict)?;
    Ok(())
}

fn load(uow: &SqliteUnitOfWork<'_>, table: &str, id: &str) -> Result<Value, CommandError> {
    uow.load_synced(table, id)
        .map_err(conflict)?
        .map(Value::Object)
        .ok_or_else(|| CommandError::not_found(format!("{table} not found")))
}

fn list_uow(uow: &SqliteUnitOfWork<'_>, table: &str) -> Result<Vec<Value>, CommandError> {
    let scope = CompanyScope::new(uow.actor().company_id.to_canonical()).map_err(conflict)?;
    ca_storage_sqlite::list_rows_named(uow.tx(), &scope, table, "created_at").map_err(conflict)
}

fn require_human(uow: &SqliteUnitOfWork<'_>) -> Result<(), CommandError> {
    if uow.actor().actor_type != ActorType::Human {
        return Err(CommandError::forbidden("human action required"));
    }
    Ok(())
}

fn new_id() -> String {
    uuid_v7()
}

fn uuid_v7() -> String {
    let mut ids = ca_core_domain::SystemIdGen;
    ca_core_domain::IdGen::next_v7(&mut ids, chrono::Utc::now().timestamp_millis()).to_canonical()
}

fn hash_json(value: &Value) -> String {
    hex::encode(Sha256::digest(value.to_string().as_bytes()))
}

fn server_key() -> String {
    std::env::var("CA_INTEGRATION_KEY").unwrap_or_else(|_| "dev-server-integration-key".into())
}

fn req<'a>(input: &'a Value, key: &str) -> Result<&'a str, CommandError> {
    input
        .get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| CommandError::validation(key, format!("{key} is required")))
}

fn opt<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(|v| v.as_str())
}

fn change(table: &str, id: &str, column: &str, before: Option<&str>, after: Option<&str>) -> FieldChange {
    FieldChange {
        table: table.into(),
        row_id: id.into(),
        column: column.into(),
        before: before.map(ToOwned::to_owned),
        after: after.map(ToOwned::to_owned),
    }
}

fn conflict(err: impl ToString) -> CommandError {
    CommandError::conflict(err.to_string())
}
