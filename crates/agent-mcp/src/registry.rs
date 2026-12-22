use ca_app_commands::{AppEngine, CommandBus, QueryBus};
use ca_core_domain::ActorContext;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// MCP tool annotations.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolAnnotations {
    /// Read-only hint.
    pub read_only_hint: bool,
    /// Destructive hint.
    pub destructive_hint: bool,
    /// Idempotent hint.
    pub idempotent_hint: bool,
}

/// One registered tool.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolSpec {
    /// `<domain>.<verb>` name.
    pub name: String,
    /// Human description.
    pub description: String,
    /// Input JSON Schema.
    pub input_schema: Value,
    /// Output JSON Schema.
    pub output_schema: Value,
    /// Annotations.
    pub annotations: ToolAnnotations,
    /// True when the tool is a query.
    pub query: bool,
}

/// Standard envelope.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Envelope {
    /// Success flag.
    pub ok: bool,
    /// Data payload.
    pub data: Option<Value>,
    /// Dry-run preview.
    pub preview: Option<Value>,
    /// Staged proposal.
    pub proposal: Option<Value>,
    /// Warnings.
    pub warnings: Vec<String>,
    /// Error object.
    pub error: Option<Value>,
}

/// Tool call result.
pub type ToolResult = Envelope;

/// In-process registry. Dispatch goes to app-commands.
pub struct ToolRegistry {
    tools: Vec<ToolSpec>,
}

impl ToolRegistry {
    /// Phase 0 foundation tools.
    pub fn foundation() -> Self {
        let output = json!({
            "type": "object",
            "properties": {
                "ok": {"type": "boolean"},
                "data": {},
                "preview": {},
                "proposal": {},
                "warnings": {"type": "array"},
                "error": {}
            },
            "required": ["ok"]
        });
        let flags = json!({
            "dry_run": {"type": "boolean"},
            "idempotency_key": {"type": "string"}
        });
        let mk = |name: &str, query: bool, destructive: bool, required: &[&str], props: Value| {
            let mut properties = props;
            if let Some(map) = properties.as_object_mut() {
                map.extend(flags.as_object().cloned().unwrap_or_default());
            }
            ToolSpec {
                name: name.into(),
                description: name.into(),
                input_schema: json!({
                    "type": "object",
                    "properties": properties,
                    "required": required,
                }),
                output_schema: output.clone(),
                annotations: ToolAnnotations {
                    read_only_hint: query,
                    destructive_hint: destructive,
                    idempotent_hint: query,
                },
                query,
            }
        };
        Self {
            tools: vec![
                mk("company.get", true, false, &["id"], json!({"id": {"type": "string"}})),
                mk(
                    "company.update",
                    false,
                    false,
                    &["id", "name", "time_zone"],
                    json!({"id": {"type": "string"}, "name": {"type": "string"}, "time_zone": {"type": "string"}}),
                ),
                mk(
                    "company.delete",
                    false,
                    true,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk("finance.totals", true, false, &[], json!({})),
                mk(
                    "events.list",
                    true,
                    false,
                    &[],
                    json!({"after_seq": {"type": "integer"}}),
                ),
                mk(
                    "estimate.propose_price",
                    false,
                    false,
                    &["id", "total_minor"],
                    json!({"id": {"type": "string"}, "total_minor": {"type": "integer"}}),
                ),
                mk(
                    "invoice.propose_price",
                    false,
                    false,
                    &["id", "total_minor"],
                    json!({"id": {"type": "string"}, "total_minor": {"type": "integer"}}),
                ),
                mk(
                    "agent_proposal.approve",
                    false,
                    false,
                    &["proposal_id"],
                    json!({"proposal_id": {"type": "string"}}),
                ),
                mk(
                    "agent_proposal.reject",
                    false,
                    false,
                    &["proposal_id"],
                    json!({"proposal_id": {"type": "string"}, "note": {"type": "string"}}),
                ),
                mk("system.describe", true, false, &[], json!({})),
                mk("schema.list_entities", true, false, &[], json!({})),
                mk(
                    "schema.describe_entity",
                    true,
                    false,
                    &["entity"],
                    json!({"entity": {"type": "string"}}),
                ),
                mk(
                    "agent_proposal.list_mine",
                    true,
                    false,
                    &[],
                    json!({"status": {"type": "string"}}),
                ),
                mk(
                    "agent_proposal.get",
                    true,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "changes.preview",
                    true,
                    false,
                    &["command", "input"],
                    json!({"command": {"type": "string"}, "input": {"type": "object"}}),
                ),
                mk("crm.search", true, false, &["q"], json!({"q": {"type": "string"}})),
                mk(
                    "crm.get_account",
                    true,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "crm.get_contact",
                    true,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "crm.list_leads",
                    true,
                    false,
                    &[],
                    json!({"stage_id": {"type": "string"}, "owner_user_id": {"type": "string"}, "stale": {"type": "boolean"}}),
                ),
                mk("jobs.get", true, false, &["id"], json!({"id": {"type": "string"}})),
                mk(
                    "jobs.list",
                    true,
                    false,
                    &[],
                    json!({"status": {"type": "string"}, "account_id": {"type": "string"}}),
                ),
                mk(
                    "crm.timeline",
                    true,
                    false,
                    &[],
                    json!({"account_id": {"type": "string"}, "job_id": {"type": "string"}, "lead_id": {"type": "string"}}),
                ),
                mk(
                    "crm.check_duplicates",
                    true,
                    false,
                    &[],
                    json!({"phone": {"type": "string"}, "email": {"type": "string"}, "address": {"type": "string"}}),
                ),
                mk("search.global", true, false, &["q"], json!({"q": {"type": "string"}})),
                mk(
                    "crm.propose_account",
                    false,
                    false,
                    &["name"],
                    json!({"name": {"type": "string"}, "phone": {"type": "string"}, "email": {"type": "string"}}),
                ),
                mk(
                    "crm.propose_contact",
                    false,
                    false,
                    &["first_name", "last_name"],
                    json!({"first_name": {"type": "string"}, "last_name": {"type": "string"}, "phone": {"type": "string"}, "email": {"type": "string"}}),
                ),
                mk(
                    "crm.propose_site",
                    false,
                    false,
                    &["account_id", "name"],
                    json!({"account_id": {"type": "string"}, "name": {"type": "string"}}),
                ),
                mk(
                    "crm.propose_lead",
                    false,
                    false,
                    &["title"],
                    json!({"title": {"type": "string"}}),
                ),
                mk(
                    "crm.propose_stage_change",
                    false,
                    false,
                    &["id", "stage_id"],
                    json!({"id": {"type": "string"}, "stage_id": {"type": "string"}}),
                ),
                mk(
                    "crm.propose_task",
                    false,
                    false,
                    &["title"],
                    json!({"title": {"type": "string"}}),
                ),
                mk(
                    "crm.propose_log_communication",
                    false,
                    false,
                    &["channel"],
                    json!({"channel": {"type": "string"}, "body": {"type": "string"}}),
                ),
                mk(
                    "jobs.propose_create",
                    false,
                    false,
                    &["name", "account_id"],
                    json!({"name": {"type": "string"}, "account_id": {"type": "string"}}),
                ),
                mk(
                    "jobs.propose_status_change",
                    false,
                    false,
                    &["id", "status"],
                    json!({"id": {"type": "string"}, "status": {"type": "string"}}),
                ),
                mk(
                    "crm.propose_merge",
                    false,
                    true,
                    &["surviving_id", "duplicate_id"],
                    json!({"surviving_id": {"type": "string"}, "duplicate_id": {"type": "string"}}),
                ),
                mk(
                    "leads.propose_convert_to_job",
                    false,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "crm.draft_follow_up",
                    false,
                    false,
                    &["lead_id", "body"],
                    json!({"lead_id": {"type": "string"}, "body": {"type": "string"}}),
                ),
                mk("estimates.list", true, false, &[], json!({})),
                mk("estimates.get", true, false, &["id"], json!({"id": {"type": "string"}})),
                mk("catalog.search", true, false, &[], json!({"q": {"type": "string"}})),
                mk(
                    "pricebooks.get_prices",
                    true,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "assemblies.get",
                    true,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "takeoff.list_sheets",
                    true,
                    false,
                    &[],
                    json!({"plan_document_id": {"type": "string"}}),
                ),
                mk(
                    "takeoff.list_measurements",
                    true,
                    false,
                    &[],
                    json!({"sheet_id": {"type": "string"}}),
                ),
                mk(
                    "estimate.draft_lines",
                    false,
                    false,
                    &["estimate_id"],
                    json!({"estimate_id": {"type": "string"}, "lines": {"type": "array"}}),
                ),
                mk(
                    "estimate.propose_markup",
                    false,
                    false,
                    &["estimate_id"],
                    json!({"estimate_id": {"type": "string"}, "default_markup_pct": {"type": "string"}}),
                ),
                mk(
                    "estimate.propose_option_group",
                    false,
                    false,
                    &["estimate_id"],
                    json!({"estimate_id": {"type": "string"}, "name": {"type": "string"}}),
                ),
                mk(
                    "estimate.propose_revision",
                    false,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "takeoff.propose_measurement",
                    false,
                    false,
                    &["sheet_id", "kind"],
                    json!({"sheet_id": {"type": "string"}, "kind": {"type": "string"}, "points": {"type": "array"}}),
                ),
                mk(
                    "takeoff.bind_area",
                    false,
                    false,
                    &["measurement_id"],
                    json!({"measurement_id": {"type": "string"}, "estimate_line_id": {"type": "string"}}),
                ),
                mk(
                    "estimates.propose_convert",
                    false,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk("proposal.get", true, false, &["id"], json!({"id": {"type": "string"}})),
                mk("proposal.list", true, false, &[], json!({})),
                mk(
                    "proposal.diff_versions",
                    true,
                    false,
                    &["left_id", "right_id"],
                    json!({"left_id": {"type": "string"}, "right_id": {"type": "string"}}),
                ),
                mk("contracts.get", true, false, &["id"], json!({"id": {"type": "string"}})),
                mk(
                    "documents.list",
                    true,
                    false,
                    &[],
                    json!({"job_id": {"type": "string"}}),
                ),
                mk(
                    "documents.get_text",
                    true,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk("templates.list", true, false, &[], json!({})),
                mk(
                    "proposal.draft_from_estimate",
                    false,
                    false,
                    &["estimate_id"],
                    json!({"estimate_id": {"type": "string"}, "detail_level": {"type": "string"}}),
                ),
                mk(
                    "proposal.draft_revision",
                    false,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "proposal.draft_text",
                    false,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}, "intro_text": {"type": "string"}, "terms_text": {"type": "string"}}),
                ),
                mk(
                    "contract.draft_from_proposal",
                    false,
                    false,
                    &["proposal_id"],
                    json!({"proposal_id": {"type": "string"}}),
                ),
                mk(
                    "proposal.render_preview",
                    false,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "proposal.propose_send",
                    false,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "proposal.propose_mark_accepted",
                    false,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "jobs.get_execution_status",
                    true,
                    false,
                    &["job_id"],
                    json!({"job_id": {"type": "string"}}),
                ),
                mk(
                    "daily_logs.list",
                    true,
                    false,
                    &[],
                    json!({"job_id": {"type": "string"}}),
                ),
                mk(
                    "change_orders.list",
                    true,
                    false,
                    &[],
                    json!({"job_id": {"type": "string"}}),
                ),
                mk("schedule.get", true, false, &[], json!({"job_id": {"type": "string"}})),
                mk("schedule.list_conflicts", true, false, &[], json!({})),
                mk("subs.list", true, false, &[], json!({})),
                mk(
                    "subs.get_compliance",
                    true,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk("work_orders.list", true, false, &[], json!({})),
                mk(
                    "bids.compare",
                    true,
                    false,
                    &["package_id"],
                    json!({"package_id": {"type": "string"}}),
                ),
                mk("pay_runs.get", true, false, &["id"], json!({"id": {"type": "string"}})),
                mk(
                    "change_order.dry_run",
                    true,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "daily_log.draft",
                    false,
                    false,
                    &["job_id", "log_date"],
                    json!({"job_id": {"type": "string"}, "log_date": {"type": "string"}}),
                ),
                mk(
                    "punch_item.propose",
                    false,
                    false,
                    &["job_id", "description"],
                    json!({"job_id": {"type": "string"}, "description": {"type": "string"}}),
                ),
                mk(
                    "rfi.draft",
                    false,
                    false,
                    &["job_id", "subject", "question"],
                    json!({"job_id": {"type": "string"}, "subject": {"type": "string"}, "question": {"type": "string"}}),
                ),
                mk(
                    "change_order.propose",
                    false,
                    false,
                    &["job_id", "title"],
                    json!({"job_id": {"type": "string"}, "title": {"type": "string"}, "co_kind": {"type": "string"}}),
                ),
                mk(
                    "schedule.propose_reschedule",
                    false,
                    false,
                    &["id", "start_date"],
                    json!({"id": {"type": "string"}, "start_date": {"type": "string"}}),
                ),
                mk(
                    "schedule.propose_assignment",
                    false,
                    false,
                    &["task_id", "resource_id"],
                    json!({"task_id": {"type": "string"}, "resource_id": {"type": "string"}}),
                ),
                mk(
                    "work_order.draft",
                    false,
                    false,
                    &["job_id", "subcontractor_id"],
                    json!({"job_id": {"type": "string"}, "subcontractor_id": {"type": "string"}}),
                ),
                mk(
                    "sub.propose_compliance_update",
                    false,
                    false,
                    &["subcontractor_id", "doc_kind"],
                    json!({"subcontractor_id": {"type": "string"}, "doc_kind": {"type": "string"}}),
                ),
                mk(
                    "pay_run.draft",
                    false,
                    false,
                    &[],
                    json!({"pay_date": {"type": "string"}}),
                ),
                mk(
                    "time.list_entries",
                    true,
                    false,
                    &[],
                    json!({"job_id": {"type": "string"}}),
                ),
                mk("time.summary_by_job", true, false, &[], json!({})),
                mk("po.list", true, false, &[], json!({})),
                mk("po.get", true, false, &["id"], json!({"id": {"type": "string"}})),
                mk("receiving.list", true, false, &[], json!({})),
                mk("bills.list", true, false, &[], json!({})),
                mk(
                    "job_cost.get_five_column",
                    true,
                    false,
                    &[],
                    json!({"job_id": {"type": "string"}}),
                ),
                mk(
                    "job_cost.get_wip",
                    true,
                    false,
                    &[],
                    json!({"job_id": {"type": "string"}}),
                ),
                mk("billing.list_invoices", true, false, &[], json!({})),
                mk(
                    "billing.get_sov",
                    true,
                    false,
                    &[],
                    json!({"job_id": {"type": "string"}}),
                ),
                mk(
                    "billing.ar_aging",
                    true,
                    false,
                    &[],
                    json!({"as_of": {"type": "string"}}),
                ),
                mk("billing.cash_flow_forecast", true, false, &[], json!({})),
                mk(
                    "time.propose_entries",
                    false,
                    false,
                    &[],
                    json!({"entries": {"type": "array"}, "employee_id": {"type": "string"}, "job_id": {"type": "string"}}),
                ),
                mk(
                    "po.draft",
                    false,
                    false,
                    &["vendor_id"],
                    json!({"vendor_id": {"type": "string"}, "job_id": {"type": "string"}, "total_minor": {"type": "integer"}}),
                ),
                mk(
                    "po.match_receipt",
                    false,
                    false,
                    &["bill_id"],
                    json!({"bill_id": {"type": "string"}}),
                ),
                mk(
                    "bill.draft",
                    false,
                    false,
                    &["vendor_id"],
                    json!({"vendor_id": {"type": "string"}, "job_id": {"type": "string"}, "total_minor": {"type": "integer"}}),
                ),
                mk(
                    "job_cost.propose_forecast_adjustment",
                    false,
                    false,
                    &["job_id"],
                    json!({"job_id": {"type": "string"}, "amount_minor": {"type": "integer"}}),
                ),
                mk(
                    "billing.draft_invoice",
                    false,
                    false,
                    &["job_id"],
                    json!({"job_id": {"type": "string"}, "total_minor": {"type": "integer"}, "invoice_kind": {"type": "string"}}),
                ),
                mk(
                    "billing.draft_progress_application",
                    false,
                    false,
                    &["sov_id"],
                    json!({"sov_id": {"type": "string"}}),
                ),
                mk(
                    "billing.draft_credit_memo",
                    false,
                    false,
                    &["invoice_id"],
                    json!({"invoice_id": {"type": "string"}, "amount_minor": {"type": "integer"}}),
                ),
                mk(
                    "schema.describe_workflow",
                    true,
                    false,
                    &["entity"],
                    json!({"entity": {"type": "string"}, "state": {"type": "string"}}),
                ),
                mk("schema.list_formulas", true, false, &[], json!({})),
                mk(
                    "schema.describe_formula",
                    true,
                    false,
                    &["name"],
                    json!({"name": {"type": "string"}}),
                ),
                mk("schema.version", true, false, &[], json!({})),
                mk(
                    "schema.validate_record",
                    true,
                    false,
                    &["entity"],
                    json!({"entity": {"type": "string"}, "record": {"type": "object"}}),
                ),
                mk(
                    "custom.query_records",
                    true,
                    false,
                    &[],
                    json!({"entity_id": {"type": "string"}, "q": {"type": "string"}}),
                ),
                mk(
                    "custom.get_record",
                    true,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}}),
                ),
                mk(
                    "custom.propose_record",
                    false,
                    false,
                    &["entity_id"],
                    json!({"entity_id": {"type": "string"}, "values": {"type": "object"}, "display_name": {"type": "string"}}),
                ),
                mk(
                    "custom.propose_update",
                    false,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}, "values": {"type": "object"}}),
                ),
                mk(
                    "custom.propose_transition",
                    false,
                    false,
                    &["workflow_id", "record_id", "to_state"],
                    json!({"workflow_id": {"type": "string"}, "record_id": {"type": "string"}, "to_state": {"type": "string"}}),
                ),
                mk("pack.list", true, false, &[], json!({})),
                mk(
                    "formula.eval",
                    true,
                    false,
                    &["expression"],
                    json!({"expression": {"type": "string"}}),
                ),
                mk("accounting.list_conflicts", true, false, &[], json!({})),
                mk(
                    "accounting.propose_conflict_resolution",
                    false,
                    false,
                    &["id"],
                    json!({"id": {"type": "string"}, "resolution": {"type": "string"}}),
                ),
                mk(
                    "comms.draft_email",
                    false,
                    false,
                    &["recipient", "body"],
                    json!({"recipient": {"type": "string"}, "subject": {"type": "string"}, "body": {"type": "string"}}),
                ),
                mk(
                    "comms.draft_sms",
                    false,
                    false,
                    &["recipient", "body"],
                    json!({"recipient": {"type": "string"}, "body": {"type": "string"}}),
                ),
                mk("comms.list_unfiled", true, false, &[], json!({})),
                mk(
                    "comms.propose_file_to_job",
                    false,
                    false,
                    &["id", "job_id"],
                    json!({"id": {"type": "string"}, "job_id": {"type": "string"}}),
                ),
                mk(
                    "billing.propose_payment_reminder",
                    false,
                    false,
                    &["recipient"],
                    json!({"recipient": {"type": "string"}, "body": {"type": "string"}}),
                ),
            ],
        }
    }

    /// List tools.
    pub fn list(&self) -> &[ToolSpec] {
        &self.tools
    }

    /// Resolve a presented token, then dispatch. The token must match an active agent.
    pub fn call_with_token(&self, engine: &mut AppEngine<'_>, token: &str, name: &str, args: &Value) -> ToolResult {
        let hash = crate::hash_token(token);
        match ca_app_commands::actor_from_token_hash(engine.db, &hash.0, "mcp") {
            Ok(actor) => self.call(engine, &actor, name, args),
            Err(err) => Envelope {
                ok: false,
                data: None,
                preview: None,
                proposal: None,
                warnings: vec![],
                error: Some(json!({"code": err.code, "message": err.message, "field": err.field})),
            },
        }
    }

    /// Dispatch a tool call. Transports must use [`Self::call_with_token`].
    pub(crate) fn call(
        &self,
        engine: &mut AppEngine<'_>,
        actor: &ActorContext,
        name: &str,
        args: &Value,
    ) -> ToolResult {
        let Some(tool) = self.tools.iter().find(|t| t.name == name) else {
            return Envelope {
                ok: false,
                data: None,
                preview: None,
                proposal: None,
                warnings: vec![],
                error: Some(json!({"code": "not_found", "message": format!("unknown tool {name}")})),
            };
        };
        let mut actor = actor.clone();
        let mut args = args.clone();
        if let Some(map) = args.as_object_mut() {
            map.remove("token");
        }
        if let Some(dry) = args.get("dry_run").and_then(|v| v.as_bool()) {
            actor.dry_run = dry;
        }
        if let Some(key) = args.get("idempotency_key").and_then(|v| v.as_str()) {
            actor.idempotency_key = Some(key.to_string());
        }
        let result = if tool.query {
            QueryBus::execute(engine, &actor, name, &args).map(|data| CommandLike {
                data: Some(data),
                preview: None,
                proposal: None,
            })
        } else if name == "agent_proposal.approve" {
            let id = args.get("proposal_id").and_then(|v| v.as_str()).unwrap_or("");
            ca_app_commands::approve_proposal(engine, &actor, id).map(|data| CommandLike {
                data: Some(data),
                preview: None,
                proposal: None,
            })
        } else if name == "agent_proposal.reject" {
            let id = args.get("proposal_id").and_then(|v| v.as_str()).unwrap_or("");
            let note = args.get("note").and_then(|v| v.as_str()).unwrap_or("");
            ca_app_commands::reject_proposal(engine, &actor, id, note).map(|data| CommandLike {
                data: Some(data),
                preview: None,
                proposal: None,
            })
        } else if name == "changes.preview" {
            let command = args.get("command").and_then(|v| v.as_str()).unwrap_or("");
            let input = args.get("input").cloned().unwrap_or(json!({}));
            let mut dry = actor.clone();
            dry.dry_run = true;
            CommandBus::new()
                .execute(engine, &dry, command, &input)
                .map(|outcome| CommandLike {
                    data: outcome.data,
                    preview: outcome.preview.and_then(|p| serde_json::to_value(p).ok()),
                    proposal: outcome.proposal,
                })
        } else {
            CommandBus::new()
                .execute(engine, &actor, name, &args)
                .map(|outcome| CommandLike {
                    data: outcome.data,
                    preview: outcome.preview.and_then(|p| serde_json::to_value(p).ok()),
                    proposal: outcome.proposal,
                })
        };
        match result {
            Ok(ok) => Envelope {
                ok: true,
                data: ok.data,
                preview: ok.preview,
                proposal: ok.proposal,
                warnings: vec![],
                error: None,
            },
            Err(err) => Envelope {
                ok: false,
                data: None,
                preview: None,
                proposal: None,
                warnings: vec![],
                error: Some(json!({"code": err.code, "message": err.message, "field": err.field})),
            },
        }
    }
}

struct CommandLike {
    data: Option<Value>,
    preview: Option<Value>,
    proposal: Option<Value>,
}
