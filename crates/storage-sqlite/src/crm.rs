//! Company-scoped CRM and jobs storage. Every query requires [`CompanyScope`].

use ca_core_domain::{DEFAULT_STAGES, STARTER_COST_CODES};
use ca_storage_core::{OutboxOp, StorageError};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value, json};

use crate::SqliteUnitOfWork;

/// One lead row used by the stale-lead check.
pub type StaleLeadRow = (String, String, Option<String>, i64, Option<i64>, String);

/// Required company scope for every CRM/jobs query (P2-17).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompanyScope {
    company_id: String,
}

impl CompanyScope {
    /// Build a scope. Empty ids are rejected.
    pub fn new(company_id: impl Into<String>) -> Result<Self, StorageError> {
        let company_id = company_id.into();
        if company_id.trim().is_empty() {
            return Err(StorageError::Invalid("company scope is required".into()));
        }
        Ok(Self { company_id })
    }

    /// Canonical company id.
    pub fn company_id(&self) -> &str {
        &self.company_id
    }
}

const SYNCED_TABLES: &[&str] = &[
    "accounts",
    "sites",
    "contacts",
    "site_contacts",
    "lead_sources",
    "pipelines",
    "pipeline_stages",
    "leads",
    "tasks",
    "appointments",
    "communications",
    "jobs",
    "job_contacts",
    "job_team",
    "cost_codes",
    "estimate_lines",
    "import_batches",
    "estimates",
    "vendors",
    "catalog_items",
    "pricebooks",
    "pricebook_entries",
    "labor_rates",
    "assemblies",
    "assembly_components",
    "estimate_sections",
    "estimate_option_groups",
    "estimate_options",
    "estimate_parameters",
    "estimate_templates",
    "tax_exemption_certificates",
    "job_budgets",
    "conversion_drafts",
    "plan_documents",
    "plan_sheets",
    "takeoff_calibrations",
    "takeoff_measurements",
    "company_branding",
    "document_templates",
    "document_folders",
    "documents",
    "document_versions",
    "print_jobs",
    "client_proposals",
    "client_proposal_lines",
    "client_proposal_options",
    "client_proposal_allowances",
    "client_proposal_exclusions",
    "payment_schedules",
    "payment_milestones",
    "contracts",
    "contract_clauses",
    "contract_clause_inclusions",
    "deposit_invoice_drafts",
    "signature_requests",
    "signatures",
    "signature_events",
    "invoices",
    "job_phases",
    "checklist_templates",
    "checklist_template_items",
    "job_checklist_items",
    "daily_logs",
    "daily_log_photos",
    "punch_items",
    "warranty_tickets",
    "rfis",
    "submittals",
    "job_notes",
    "color_schedules",
    "change_orders",
    "change_order_lines",
    "resources",
    "crews",
    "crew_members",
    "schedule_tasks",
    "schedule_dependencies",
    "schedule_assignments",
    "calendar_exceptions",
    "schedule_baselines",
    "shift_notices",
    "ical_overlays",
    "subcontractors",
    "sub_rate_cards",
    "compliance_documents",
    "compliance_overrides",
    "work_orders",
    "work_order_lines",
    "bid_packages",
    "bid_invitations",
    "sub_bids",
    "lien_waivers",
    "preliminary_notices",
    "retainage_ledger",
    "sub_pay_applications",
    "sub_pay_runs",
    "sub_pay_run_items",
    "company_phase5_settings",
    "annotations",
    "annotation_comments",
    "photo_pairs",
    "employees",
    "overtime_rules",
    "prevailing_wage_rates",
    "time_entries",
    "equipment",
    "equipment_usage",
    "equipment_maintenance",
    "company_phase6_settings",
    "purchase_orders",
    "purchase_order_lines",
    "receipts_goods",
    "receipt_lines",
    "vendor_bills",
    "vendor_bill_lines",
    "expenses",
    "job_cost_ledger",
    "job_alerts",
    "job_cost_snapshots",
    "invoice_lines",
    "payments_received",
    "payment_allocations",
    "schedule_of_values",
    "sov_lines",
    "progress_applications",
    "progress_application_lines",
    "invoice_reminders",
    "meta_entities",
    "meta_fields",
    "custom_records",
    "formula_lookup_tables",
    "formula_unit_conversions",
    "formula_library",
    "rate_cards",
    "workflows",
    "workflow_states",
    "workflow_transitions",
    "automations",
    "automation_actions",
    "automation_runs",
    "approval_requests",
    "notification_outbox",
    "form_layouts",
    "saved_views",
    "workspace_layouts",
    "nav_preferences",
    "template_versions",
    "plugins",
    "plugin_logs",
    "webhook_subscriptions",
    "webhook_deliveries",
    "api_tokens",
    "installed_packs",
    "pack_objects",
    "integration_connections",
    "integration_queue",
    "external_links",
    "integration_conflicts",
    "integration_mappings",
    "payment_links",
    "payment_events",
    "comms_messages",
    "comms_opt_outs",
    "notification_templates",
    "calendar_links",
    "portal_users",
    "portal_magic_links",
    "portal_activity",
    "portal_visibility",
    "portal_offline_queue",
];

const INDEXED_TABLES: &[&str] = &[
    "accounts",
    "contacts",
    "sites",
    "leads",
    "jobs",
    "communications",
    "estimates",
    "catalog_items",
    "assemblies",
    "custom_records",
];

fn require_table(table: &str) -> Result<(), StorageError> {
    if SYNCED_TABLES.contains(&table) {
        Ok(())
    } else {
        Err(StorageError::Invalid(format!("unsupported table {table}")))
    }
}

fn map_sql(err: rusqlite::Error) -> StorageError {
    let text = err.to_string();
    if text.contains("FOREIGN KEY") || text.contains("UNIQUE") {
        StorageError::Conflict(text)
    } else {
        StorageError::Engine(text)
    }
}

fn json_text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "1".into() } else { "0".into() }),
        other => Some(other.to_string()),
    }
}

impl SqliteUnitOfWork<'_> {
    /// Insert a synced CRM/jobs row and record change_log + outbox + search index.
    pub fn insert_synced(&mut self, table: &str, id: &str, fields: &Map<String, Value>) -> Result<(), StorageError> {
        require_table(table)?;
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        let actor = self.actor().clone();
        let mut columns = vec![
            "id".to_string(),
            "company_id".to_string(),
            "device_id".to_string(),
            "hlc_ts".to_string(),
            "row_version".to_string(),
            "created_at".to_string(),
            "updated_at".to_string(),
            "created_by".to_string(),
            "updated_by".to_string(),
            "actor_type".to_string(),
            "actor_id".to_string(),
            "approval_status".to_string(),
        ];
        let approval = if actor.actor_type == ca_core_domain::ActorType::Agent {
            "pending_approval"
        } else {
            "approved"
        };
        let mut values: Vec<Value> = vec![
            json!(id),
            json!(actor.company_id.to_canonical()),
            json!(actor.device_id.to_canonical()),
            json!(hlc.encode()),
            json!(1),
            json!(now.clone()),
            json!(now.clone()),
            json!(actor.actor_id.to_canonical()),
            json!(actor.actor_id.to_canonical()),
            json!(actor.actor_type.as_str()),
            json!(actor.actor_id.to_canonical()),
            json!(approval),
        ];
        for (key, value) in fields {
            if matches!(
                key.as_str(),
                "id" | "company_id"
                    | "device_id"
                    | "hlc_ts"
                    | "row_version"
                    | "created_at"
                    | "updated_at"
                    | "deleted_at"
                    | "created_by"
                    | "updated_by"
                    | "actor_type"
                    | "actor_id"
                    | "approval_status"
            ) {
                continue;
            }
            columns.push(key.clone());
            values.push(value.clone());
        }
        let placeholders = vec!["?"; columns.len()].join(", ");
        let sql = format!("INSERT INTO {table} ({}) VALUES ({placeholders})", columns.join(", "));
        let params: Vec<rusqlite::types::Value> = values.iter().map(json_to_sql).collect();
        self.tx()
            .execute(&sql, rusqlite::params_from_iter(params))
            .map_err(map_sql)?;
        for (key, value) in fields {
            self.log_field(table, id, key, None, json_text(value).as_deref(), &hlc, &now)?;
        }
        self.append_outbox(table, id, OutboxOp::Insert, &Value::Object(fields.clone()), &hlc, &now)?;
        self.reindex_row(table, id)?;
        Ok(())
    }

    /// Update synced fields on a live row.
    pub fn update_synced(&mut self, table: &str, id: &str, fields: &Map<String, Value>) -> Result<(), StorageError> {
        require_table(table)?;
        let current = self.load_synced(table, id)?.ok_or(StorageError::NotFound)?;
        if current.get("deleted_at").and_then(|v| v.as_str()).is_some() {
            return Err(StorageError::NotFound);
        }
        let mut changed = Map::new();
        for (key, value) in fields {
            let before = current.get(key).cloned().unwrap_or(Value::Null);
            if &before != value {
                changed.insert(key.clone(), value.clone());
            }
        }
        if changed.is_empty() {
            return Ok(());
        }
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        let actor = self.actor().clone();
        let mut sets = vec![
            "device_id = ?".to_string(),
            "hlc_ts = ?".to_string(),
            "row_version = row_version + 1".to_string(),
            "updated_at = ?".to_string(),
            "updated_by = ?".to_string(),
            "actor_type = ?".to_string(),
            "actor_id = ?".to_string(),
        ];
        let mut params: Vec<rusqlite::types::Value> = vec![
            json_to_sql(&json!(actor.device_id.to_canonical())),
            json_to_sql(&json!(hlc.encode())),
            json_to_sql(&json!(now.clone())),
            json_to_sql(&json!(actor.actor_id.to_canonical())),
            json_to_sql(&json!(actor.actor_type.as_str())),
            json_to_sql(&json!(actor.actor_id.to_canonical())),
        ];
        for (key, value) in &changed {
            sets.push(format!("{key} = ?"));
            params.push(json_to_sql(value));
        }
        params.push(json_to_sql(&json!(id)));
        params.push(json_to_sql(&json!(actor.company_id.to_canonical())));
        let sql = format!(
            "UPDATE {table} SET {} WHERE id = ? AND company_id = ? AND deleted_at IS NULL",
            sets.join(", ")
        );
        self.tx()
            .execute(&sql, rusqlite::params_from_iter(params))
            .map_err(map_sql)?;
        for (key, value) in &changed {
            let before = current.get(key).and_then(json_text);
            self.log_field(
                table,
                id,
                key,
                before.as_deref(),
                json_text(value).as_deref(),
                &hlc,
                &now,
            )?;
        }
        self.append_outbox(table, id, OutboxOp::Update, &Value::Object(changed), &hlc, &now)?;
        self.reindex_row(table, id)?;
        Ok(())
    }

    /// Soft-delete a synced row and drop it from the search index.
    pub fn soft_delete_synced(&mut self, table: &str, id: &str) -> Result<(), StorageError> {
        require_table(table)?;
        let current = self.load_synced(table, id)?.ok_or(StorageError::NotFound)?;
        if current.get("deleted_at").and_then(|v| v.as_str()).is_some() {
            return Ok(());
        }
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        let actor = self.actor().clone();
        self.tx()
            .execute(
                &format!(
                    "UPDATE {table} SET deleted_at = ?1, device_id = ?2, hlc_ts = ?3,
                        row_version = row_version + 1, updated_at = ?1, updated_by = ?4,
                        actor_type = ?5, actor_id = ?4
                     WHERE id = ?6 AND company_id = ?7"
                ),
                params![
                    now,
                    actor.device_id.to_canonical(),
                    hlc.encode(),
                    actor.actor_id.to_canonical(),
                    actor.actor_type.as_str(),
                    id,
                    actor.company_id.to_canonical(),
                ],
            )
            .map_err(map_sql)?;
        self.tx()
            .execute(
                "INSERT INTO tombstones (table_name, row_id, company_id, deleted_at, hlc_ts, device_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(table_name, row_id) DO UPDATE SET deleted_at = excluded.deleted_at, hlc_ts = excluded.hlc_ts",
                params![
                    table,
                    id,
                    actor.company_id.to_canonical(),
                    now,
                    hlc.encode(),
                    actor.device_id.to_canonical()
                ],
            )
            .map_err(map_sql)?;
        self.log_field(table, id, "deleted_at", None, Some(&now), &hlc, &now)?;
        self.append_outbox(table, id, OutboxOp::SoftDelete, &json!({"deleted_at": now}), &hlc, &now)?;
        self.drop_index_row(table, id)?;
        Ok(())
    }

    /// Restore a soft-deleted row and re-add it to the search index.
    pub fn restore_synced(&mut self, table: &str, id: &str) -> Result<(), StorageError> {
        require_table(table)?;
        let current = self.load_synced(table, id)?.ok_or(StorageError::NotFound)?;
        let Some(old) = current.get("deleted_at").and_then(|v| v.as_str()).map(str::to_string) else {
            return Ok(());
        };
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        let actor = self.actor().clone();
        self.tx()
            .execute(
                &format!(
                    "UPDATE {table} SET deleted_at = NULL, device_id = ?1, hlc_ts = ?2,
                        row_version = row_version + 1, updated_at = ?3, updated_by = ?4,
                        actor_type = ?5, actor_id = ?4
                     WHERE id = ?6 AND company_id = ?7"
                ),
                params![
                    actor.device_id.to_canonical(),
                    hlc.encode(),
                    now,
                    actor.actor_id.to_canonical(),
                    actor.actor_type.as_str(),
                    id,
                    actor.company_id.to_canonical(),
                ],
            )
            .map_err(map_sql)?;
        self.tx()
            .execute(
                "DELETE FROM tombstones WHERE table_name = ?1 AND row_id = ?2 AND company_id = ?3",
                params![table, id, actor.company_id.to_canonical()],
            )
            .map_err(map_sql)?;
        self.log_field(table, id, "deleted_at", Some(&old), None, &hlc, &now)?;
        self.append_outbox(table, id, OutboxOp::Restore, &json!({"deleted_at": null}), &hlc, &now)?;
        self.reindex_row(table, id)?;
        Ok(())
    }

    /// Load one row as JSON, including soft-deleted.
    pub fn load_synced(&self, table: &str, id: &str) -> Result<Option<Map<String, Value>>, StorageError> {
        require_table(table)?;
        row_json(
            self.tx(),
            &format!("SELECT * FROM {table} WHERE id = ?1 AND company_id = ?2"),
            params![id, self.actor().company_id.to_canonical()],
        )
    }

    fn reindex_row(&mut self, table: &str, id: &str) -> Result<(), StorageError> {
        if !INDEXED_TABLES.contains(&table) {
            return Ok(());
        }
        let Some(row) = self.load_synced(table, id)? else {
            return Ok(());
        };
        if row.get("deleted_at").and_then(|v| v.as_str()).is_some() {
            return self.drop_index_row(table, id);
        }
        let (title, body) = index_text(table, &row);
        self.drop_index_row(table, id)?;
        self.tx()
            .execute(
                "INSERT INTO search_index (entity_table, entity_id, company_id, title, body)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![table, id, self.actor().company_id.to_canonical(), title, body],
            )
            .map_err(map_sql)?;
        Ok(())
    }

    fn drop_index_row(&mut self, table: &str, id: &str) -> Result<(), StorageError> {
        if !INDEXED_TABLES.contains(&table) {
            return Ok(());
        }
        self.tx()
            .execute(
                "DELETE FROM search_index WHERE entity_table = ?1 AND entity_id = ?2 AND company_id = ?3",
                params![table, id, self.actor().company_id.to_canonical()],
            )
            .map_err(map_sql)?;
        Ok(())
    }

    /// Append lead stage history.
    pub fn append_lead_stage_history(
        &mut self,
        id: &str,
        lead_id: &str,
        from_stage_id: Option<&str>,
        to_stage_id: &str,
    ) -> Result<(), StorageError> {
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        let actor = self.actor().clone();
        self.tx()
            .execute(
                "INSERT INTO lead_stage_history (
                    id, company_id, lead_id, from_stage_id, to_stage_id, changed_at, changed_by,
                    actor_type, actor_id, hlc_ts
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?7, ?9)",
                params![
                    id,
                    actor.company_id.to_canonical(),
                    lead_id,
                    from_stage_id,
                    to_stage_id,
                    now,
                    actor.actor_id.to_canonical(),
                    actor.actor_type.as_str(),
                    hlc.encode(),
                ],
            )
            .map_err(map_sql)?;
        Ok(())
    }

    /// Append job status history.
    pub fn append_job_status_history(
        &mut self,
        id: &str,
        job_id: &str,
        from_status: Option<&str>,
        to_status: &str,
    ) -> Result<(), StorageError> {
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        let actor = self.actor().clone();
        self.tx()
            .execute(
                "INSERT INTO job_status_history (
                    id, company_id, job_id, from_status, to_status, changed_at, changed_by,
                    actor_type, actor_id, hlc_ts
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?7, ?9)",
                params![
                    id,
                    actor.company_id.to_canonical(),
                    job_id,
                    from_status,
                    to_status,
                    now,
                    actor.actor_id.to_canonical(),
                    actor.actor_type.as_str(),
                    hlc.encode(),
                ],
            )
            .map_err(map_sql)?;
        Ok(())
    }
}

fn json_to_sql(value: &Value) -> rusqlite::types::Value {
    match value {
        Value::Null => rusqlite::types::Value::Null,
        Value::Bool(b) => rusqlite::types::Value::Integer(i64::from(*b)),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                rusqlite::types::Value::Integer(i)
            } else {
                rusqlite::types::Value::Real(n.as_f64().unwrap_or(0.0))
            }
        }
        Value::String(s) => rusqlite::types::Value::Text(s.clone()),
        other => rusqlite::types::Value::Text(other.to_string()),
    }
}

fn index_text(table: &str, row: &Map<String, Value>) -> (String, String) {
    let get = |key: &str| row.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string();
    match table {
        "accounts" => (
            get("name"),
            format!(
                "{} {} {} {}",
                get("legal_name"),
                get("phone_e164"),
                get("email_normalized"),
                get("notes")
            ),
        ),
        "contacts" => (
            format!("{} {}", get("first_name"), get("last_name")),
            format!(
                "{} {} {}",
                get("phone_e164"),
                get("mobile_e164"),
                get("email_normalized")
            ),
        ),
        "sites" => (get("name"), format!("{} {}", get("address_normalized"), get("city"))),
        "leads" => (get("title"), get("lost_reason")),
        "jobs" => (format!("{} {}", get("job_number"), get("name")), get("description")),
        "communications" => (get("subject"), get("body")),
        "estimates" => (format!("{} {}", get("estimate_number"), get("title")), get("notes")),
        "catalog_items" => (format!("{} {}", get("sku"), get("name")), get("description")),
        "assemblies" => (format!("{} {}", get("code"), get("name")), get("unit")),
        _ => (get("name"), String::new()),
    }
}

fn row_json(
    conn: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> Result<Option<Map<String, Value>>, StorageError> {
    let mut stmt = conn.prepare(sql).map_err(map_sql)?;
    let names: Vec<String> = stmt.column_names().map(|n| n.to_string()).collect();
    let mut rows = stmt.query(params).map_err(map_sql)?;
    let Some(row) = rows.next().map_err(map_sql)? else {
        return Ok(None);
    };
    Ok(Some(read_map(row, &names)?))
}

fn read_map(row: &rusqlite::Row<'_>, names: &[String]) -> Result<Map<String, Value>, StorageError> {
    let mut map = Map::new();
    for (i, name) in names.iter().enumerate() {
        let value = match row.get_ref(i).map_err(map_sql)? {
            rusqlite::types::ValueRef::Null => Value::Null,
            rusqlite::types::ValueRef::Integer(v) => json!(v),
            rusqlite::types::ValueRef::Real(v) => json!(v),
            rusqlite::types::ValueRef::Text(v) => json!(String::from_utf8_lossy(v)),
            rusqlite::types::ValueRef::Blob(_) => Value::Null,
        };
        map.insert(name.clone(), value);
    }
    Ok(map)
}

/// List live companies for the switcher.
pub fn list_companies(conn: &Connection) -> Result<Vec<Value>, StorageError> {
    let mut stmt = conn
        .prepare("SELECT id, name, time_zone FROM companies WHERE deleted_at IS NULL ORDER BY name")
        .map_err(map_sql)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "time_zone": r.get::<_, String>(2)?}))
        })
        .map_err(map_sql)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(map_sql)?);
    }
    Ok(out)
}

/// Default country from app settings, falling back to US.
pub fn company_default_country(conn: &Connection) -> String {
    conn.query_row("SELECT value FROM app_meta WHERE key = 'default_country'", [], |r| {
        r.get::<_, String>(0)
    })
    .optional()
    .ok()
    .flatten()
    .filter(|v| !v.is_empty())
    .unwrap_or_else(|| ca_core_domain::DEFAULT_COUNTRY.to_string())
}

/// Get one live row in a company scope.
pub fn get_row(conn: &Connection, scope: &CompanyScope, table: &str, id: &str) -> Result<Option<Value>, StorageError> {
    require_table(table)?;
    let row = row_json(
        conn,
        &format!("SELECT * FROM {table} WHERE id = ?1 AND company_id = ?2 AND deleted_at IS NULL"),
        params![id, scope.company_id()],
    )?;
    Ok(row.map(Value::Object))
}

/// List live rows, optionally filtered by one equality column.
pub fn list_rows_eq(
    conn: &Connection,
    scope: &CompanyScope,
    table: &str,
    column: &str,
    value: &str,
) -> Result<Vec<Value>, StorageError> {
    let extra = format!("AND {column} = ?2");
    list_rows(conn, scope, table, &extra, &[&value])
}

/// List live rows for a table in company scope.
pub fn list_rows(
    conn: &Connection,
    scope: &CompanyScope,
    table: &str,
    extra_where: &str,
    extra_params: &[&dyn rusqlite::types::ToSql],
) -> Result<Vec<Value>, StorageError> {
    require_table(table)?;
    let sql = format!(
        "SELECT * FROM {table} WHERE company_id = ?1 AND deleted_at IS NULL {extra_where} ORDER BY updated_at DESC, id ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sql)?;
    let names: Vec<String> = stmt.column_names().map(|n| n.to_string()).collect();
    let mut params: Vec<&dyn rusqlite::types::ToSql> = vec![&scope.company_id];
    params.extend_from_slice(extra_params);
    let mut rows = stmt.query(params.as_slice()).map_err(map_sql)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(map_sql)? {
        out.push(Value::Object(read_map(row, &names)?));
    }
    Ok(out)
}

/// List live rows ordered by a trusted column, then id.
pub fn list_rows_named(
    conn: &Connection,
    scope: &CompanyScope,
    table: &str,
    order_column: &str,
) -> Result<Vec<Value>, StorageError> {
    require_table(table)?;
    if !order_column.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(StorageError::Invalid("invalid order column".into()));
    }
    let sql = format!(
        "SELECT * FROM {table} WHERE company_id = ?1 AND deleted_at IS NULL ORDER BY {order_column} ASC, id ASC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_sql)?;
    let names: Vec<String> = stmt.column_names().map(|n| n.to_string()).collect();
    let mut rows = stmt.query([scope.company_id()]).map_err(map_sql)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(map_sql)? {
        out.push(Value::Object(read_map(row, &names)?));
    }
    Ok(out)
}

/// Duplicate candidates by phone, email, or site address.
pub fn check_duplicates(
    conn: &Connection,
    scope: &CompanyScope,
    phone_e164: Option<&str>,
    email: Option<&str>,
    address: Option<&str>,
    exclude_id: Option<&str>,
) -> Result<Vec<Value>, StorageError> {
    let mut out = Vec::new();
    if let Some(phone) = phone_e164.filter(|v| !v.is_empty()) {
        collect_dup(
            conn,
            scope,
            "SELECT id, name, phone_e164, email_normalized FROM accounts WHERE company_id = ?1 AND deleted_at IS NULL AND phone_e164 = ?2",
            phone,
            exclude_id,
            "account",
            "phone",
            &mut out,
        )?;
        collect_dup(
            conn,
            scope,
            "SELECT id, first_name || ' ' || last_name, phone_e164, email_normalized FROM contacts WHERE company_id = ?1 AND deleted_at IS NULL AND (phone_e164 = ?2 OR mobile_e164 = ?2)",
            phone,
            exclude_id,
            "contact",
            "phone",
            &mut out,
        )?;
    }
    if let Some(email) = email.filter(|v| !v.is_empty()) {
        collect_dup(
            conn,
            scope,
            "SELECT id, name, phone_e164, email_normalized FROM accounts WHERE company_id = ?1 AND deleted_at IS NULL AND email_normalized = ?2",
            email,
            exclude_id,
            "account",
            "email",
            &mut out,
        )?;
        collect_dup(
            conn,
            scope,
            "SELECT id, first_name || ' ' || last_name, phone_e164, email_normalized FROM contacts WHERE company_id = ?1 AND deleted_at IS NULL AND email_normalized = ?2",
            email,
            exclude_id,
            "contact",
            "email",
            &mut out,
        )?;
    }
    if let Some(address) = address.filter(|v| !v.is_empty()) {
        collect_dup(
            conn,
            scope,
            "SELECT id, name, address_normalized, '' FROM sites WHERE company_id = ?1 AND deleted_at IS NULL AND address_normalized = ?2",
            address,
            exclude_id,
            "site",
            "address",
            &mut out,
        )?;
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn collect_dup(
    conn: &Connection,
    scope: &CompanyScope,
    sql: &str,
    value: &str,
    exclude_id: Option<&str>,
    kind: &str,
    reason: &str,
    out: &mut Vec<Value>,
) -> Result<(), StorageError> {
    let mut stmt = conn.prepare(sql).map_err(map_sql)?;
    let rows = stmt
        .query_map(params![scope.company_id(), value], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })
        .map_err(map_sql)?;
    for row in rows {
        let (id, name, phone, email) = row.map_err(map_sql)?;
        if exclude_id == Some(id.as_str()) {
            continue;
        }
        out.push(json!({
            "id": id,
            "kind": kind,
            "name": name,
            "phone_e164": phone,
            "email_normalized": email,
            "reason": reason
        }));
    }
    Ok(())
}

/// Company-scoped FTS query. Supports prefixes, AND terms, quoted phrases, and phone digits.
pub fn search_index(conn: &Connection, scope: &CompanyScope, query: &str) -> Result<Vec<Value>, StorageError> {
    let fts = fts_query(query);
    if fts.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare(
            "SELECT entity_table, entity_id, title, body FROM search_index
             WHERE search_index MATCH ?1 AND company_id = ?2
             ORDER BY rank LIMIT 50",
        )
        .map_err(map_sql)?;
    let rows = stmt
        .query_map(params![fts, scope.company_id()], |r| {
            Ok(json!({
                "entity_table": r.get::<_, String>(0)?,
                "entity_id": r.get::<_, String>(1)?,
                "title": r.get::<_, String>(2)?,
                "body": r.get::<_, String>(3)?,
            }))
        })
        .map_err(map_sql)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(map_sql)?);
    }
    let digits = ca_core_domain::phone_digits(query);
    if digits.len() >= 7 {
        phone_fallback(conn, scope, &digits, &mut out)?;
    }
    Ok(out)
}

fn phone_fallback(
    conn: &Connection,
    scope: &CompanyScope,
    digits: &str,
    out: &mut Vec<Value>,
) -> Result<(), StorageError> {
    let like = format!("%{digits}%");
    for (table, title_sql) in [
        (
            "accounts",
            "SELECT id, name FROM accounts WHERE company_id = ?1 AND deleted_at IS NULL AND replace(replace(replace(ifnull(phone_e164,''),'+',''),'-',''),' ','') LIKE ?2",
        ),
        (
            "contacts",
            "SELECT id, first_name || ' ' || last_name FROM contacts WHERE company_id = ?1 AND deleted_at IS NULL AND (replace(replace(replace(ifnull(phone_e164,''),'+',''),'-',''),' ','') LIKE ?2 OR replace(replace(replace(ifnull(mobile_e164,''),'+',''),'-',''),' ','') LIKE ?2)",
        ),
    ] {
        let mut stmt = conn.prepare(title_sql).map_err(map_sql)?;
        let rows = stmt
            .query_map(params![scope.company_id(), like], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(map_sql)?;
        for row in rows {
            let (id, title) = row.map_err(map_sql)?;
            if out.iter().any(|v| v["entity_id"] == id) {
                continue;
            }
            out.push(json!({
                "entity_table": table,
                "entity_id": id,
                "title": title,
                "body": digits
            }));
        }
    }
    Ok(())
}

fn fts_query(query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.contains('"') {
        return trimmed.to_string();
    }
    trimmed
        .split_whitespace()
        .map(|term| {
            let cleaned: String = term
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '+' || *c == '@' || *c == '.')
                .collect();
            if cleaned.is_empty() {
                String::new()
            } else if cleaned.chars().all(|c| c.is_ascii_digit() || c == '+') {
                cleaned
            } else {
                format!("{cleaned}*")
            }
        })
        .filter(|term| !term.is_empty())
        .collect::<Vec<_>>()
        .join(" AND ")
}

/// Rebuild the FTS index from live rows.
pub fn rebuild_search_index(conn: &Connection, scope: &CompanyScope) -> Result<i64, StorageError> {
    conn.execute("DELETE FROM search_index WHERE company_id = ?1", [scope.company_id()])
        .map_err(map_sql)?;
    let mut count = 0i64;
    for table in INDEXED_TABLES {
        let rows = list_rows(conn, scope, table, "", &[])?;
        for row in rows {
            let Some(map) = row.as_object() else { continue };
            let id = map.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let (title, body) = index_text(table, map);
            conn.execute(
                "INSERT INTO search_index (entity_table, entity_id, company_id, title, body) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![table, id, scope.company_id(), title, body],
            )
            .map_err(map_sql)?;
            count += 1;
        }
    }
    Ok(count)
}

/// Seed default pipeline, stages, and cost codes for a company if missing.
pub fn seed_company_defaults(
    uow: &mut SqliteUnitOfWork<'_>,
    ids: &mut dyn FnMut() -> String,
) -> Result<(), StorageError> {
    let company = uow.actor().company_id.to_canonical();
    let existing: i64 = uow
        .tx()
        .query_row(
            "SELECT count(*) FROM pipelines WHERE company_id = ?1 AND deleted_at IS NULL",
            [&company],
            |r| r.get(0),
        )
        .map_err(map_sql)?;
    if existing == 0 {
        let pipeline_id = ids();
        let mut fields = Map::new();
        fields.insert("name".into(), json!("Default"));
        fields.insert("entity".into(), json!("lead"));
        fields.insert("is_default".into(), json!(1));
        uow.insert_synced("pipelines", &pipeline_id, &fields)?;
        for (index, (name, kind, probability, stale)) in DEFAULT_STAGES.iter().enumerate() {
            let mut stage = Map::new();
            stage.insert("pipeline_id".into(), json!(pipeline_id));
            stage.insert("name".into(), json!(name));
            stage.insert("sort_order".into(), json!(index as i64));
            stage.insert("stage_kind".into(), json!(kind));
            stage.insert("probability_pct".into(), json!(probability));
            if let Some(days) = stale {
                stage.insert("stale_after_days".into(), json!(days));
            }
            uow.insert_synced("pipeline_stages", &ids(), &stage)?;
        }
    }
    let codes: i64 = uow
        .tx()
        .query_row(
            "SELECT count(*) FROM cost_codes WHERE company_id = ?1 AND deleted_at IS NULL",
            [&company],
            |r| r.get(0),
        )
        .map_err(map_sql)?;
    if codes == 0 {
        for (code, name, cost_type) in STARTER_COST_CODES {
            let mut fields = Map::new();
            fields.insert("code".into(), json!(code));
            fields.insert("name".into(), json!(name));
            fields.insert("cost_type".into(), json!(cost_type));
            uow.insert_synced("cost_codes", &ids(), &fields)?;
        }
    }
    Ok(())
}

impl SqliteUnitOfWork<'_> {
    /// Insert an imported estimate header through the unit of work.
    pub fn insert_imported_estimate(
        &mut self,
        id: &str,
        number: &str,
        title: &str,
        total_minor: i64,
    ) -> Result<(), StorageError> {
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        let actor = self.actor().clone();
        self.tx()
            .execute(
                "INSERT INTO estimates (
                    id, company_id, estimate_number, title, total_minor, currency, device_id, hlc_ts, row_version,
                    created_at, updated_at, actor_type, actor_id, approval_status
                ) VALUES (?1, ?2, ?3, ?4, ?5, 'USD', ?6, ?7, 1, ?8, ?8, ?9, ?10, 'approved')",
                params![
                    id,
                    actor.company_id.to_canonical(),
                    number,
                    title,
                    total_minor,
                    actor.device_id.to_canonical(),
                    hlc.encode(),
                    now,
                    actor.actor_type.as_str(),
                    actor.actor_id.to_canonical()
                ],
            )
            .map_err(map_sql)?;
        self.log_field("estimates", id, "estimate_number", None, Some(number), &hlc, &now)?;
        self.append_outbox(
            "estimates",
            id,
            OutboxOp::Insert,
            &json!({"estimate_number": number, "title": title, "total_minor": total_minor}),
            &hlc,
            &now,
        )?;
        Ok(())
    }

    /// Soft-delete an estimate during import rollback.
    pub fn soft_delete_estimate(&mut self, id: &str) -> Result<(), StorageError> {
        let now = self.now_rfc3339();
        self.tx()
            .execute(
                "UPDATE estimates SET deleted_at = ?1 WHERE id = ?2 AND company_id = ?3",
                params![now, id, self.actor().company_id.to_canonical()],
            )
            .map_err(map_sql)?;
        Ok(())
    }

    /// Pin lead communications onto the converted job.
    pub fn pin_lead_communications(&mut self, lead_id: &str, job_id: &str) -> Result<(), StorageError> {
        self.tx()
            .execute(
                "UPDATE communications SET job_id = ?1 WHERE lead_id = ?2 AND company_id = ?3 AND deleted_at IS NULL",
                params![job_id, lead_id, self.actor().company_id.to_canonical()],
            )
            .map_err(map_sql)?;
        Ok(())
    }

    /// Record one imported row against a batch.
    pub fn insert_import_row(
        &mut self,
        id: &str,
        batch_id: &str,
        table: &str,
        row_id: &str,
    ) -> Result<(), StorageError> {
        self.tx()
            .execute(
                "INSERT INTO import_batch_rows (id, company_id, batch_id, table_name, row_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    self.actor().company_id.to_canonical(),
                    batch_id,
                    table,
                    row_id,
                    self.now_rfc3339()
                ],
            )
            .map_err(map_sql)?;
        Ok(())
    }

    /// Rows created by an import batch.
    pub fn list_import_rows(&self, batch_id: &str) -> Result<Vec<(String, String)>, StorageError> {
        let mut stmt = self
            .tx()
            .prepare("SELECT table_name, row_id FROM import_batch_rows WHERE batch_id = ?1 AND company_id = ?2")
            .map_err(map_sql)?;
        let rows = stmt
            .query_map(params![batch_id, self.actor().company_id.to_canonical()], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(map_sql)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_sql)?);
        }
        Ok(out)
    }

    /// Live estimate id for a human-readable number.
    pub fn estimate_id_by_number(&self, number: &str) -> Result<Option<String>, StorageError> {
        self.tx()
            .query_row(
                "SELECT id FROM estimates WHERE company_id = ?1 AND estimate_number = ?2 AND deleted_at IS NULL",
                params![self.actor().company_id.to_canonical(), number],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql)
    }

    /// Default pipeline and first stage.
    pub fn default_pipeline_stage(&self) -> Result<(String, String), StorageError> {
        let pipeline: String = self
            .tx()
            .query_row(
                "SELECT id FROM pipelines WHERE company_id = ?1 AND deleted_at IS NULL ORDER BY is_default DESC LIMIT 1",
                [self.actor().company_id.to_canonical()],
                |r| r.get(0),
            )
            .map_err(map_sql)?;
        let stage: String = self
            .tx()
            .query_row(
                "SELECT id FROM pipeline_stages WHERE pipeline_id = ?1 AND deleted_at IS NULL ORDER BY sort_order LIMIT 1",
                [&pipeline],
                |r| r.get(0),
            )
            .map_err(map_sql)?;
        Ok((pipeline, stage))
    }

    /// Stage kind for a pipeline stage.
    pub fn stage_kind(&self, stage_id: &str) -> Result<String, StorageError> {
        self.tx()
            .query_row(
                "SELECT stage_kind FROM pipeline_stages WHERE id = ?1",
                [stage_id],
                |r| r.get(0),
            )
            .map_err(map_sql)
    }

    /// Live account id by exact name.
    pub fn account_id_by_name(&self, name: &str) -> Result<String, StorageError> {
        self.tx()
            .query_row(
                "SELECT id FROM accounts WHERE company_id = ?1 AND name = ?2 AND deleted_at IS NULL LIMIT 1",
                params![self.actor().company_id.to_canonical(), name],
                |r| r.get(0),
            )
            .map_err(map_sql)
    }

    /// Live row ids whose column equals `from`.
    pub fn ids_where(&self, table: &str, column: &str, from: &str) -> Result<Vec<String>, StorageError> {
        require_table(table)?;
        let sql = format!("SELECT id FROM {table} WHERE {column} = ?1 AND company_id = ?2 AND deleted_at IS NULL");
        let mut stmt = self.tx().prepare(&sql).map_err(map_sql)?;
        let rows = stmt
            .query_map(params![from, self.actor().company_id.to_canonical()], |r| {
                r.get::<_, String>(0)
            })
            .map_err(map_sql)?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row.map_err(map_sql)?);
        }
        Ok(ids)
    }

    /// Company IANA time zone.
    pub fn company_time_zone(&self) -> Result<String, StorageError> {
        self.tx()
            .query_row(
                "SELECT time_zone FROM companies WHERE id = ?1",
                [self.actor().company_id.to_canonical()],
                |r| r.get(0),
            )
            .map_err(map_sql)
    }

    /// Approved live leads with stage stale settings.
    pub fn stale_lead_rows(&self) -> Result<Vec<StaleLeadRow>, StorageError> {
        let mut stmt = self
            .tx()
            .prepare(
                "SELECT l.id, l.title, l.last_activity_at, l.stale_episode, s.stale_after_days, s.stage_kind
                 FROM leads l JOIN pipeline_stages s ON s.id = l.stage_id
                 WHERE l.company_id = ?1 AND l.deleted_at IS NULL AND l.approval_status = 'approved'",
            )
            .map_err(map_sql)?;
        let rows = stmt
            .query_map([self.actor().company_id.to_canonical()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })
            .map_err(map_sql)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_sql)?);
        }
        Ok(out)
    }
}

/// Current metadata schema version for a company, or 0.
pub fn read_meta_schema_version(conn: &Connection, company_id: &str) -> Result<i64, StorageError> {
    conn.query_row(
        "SELECT version FROM meta_schema_state WHERE company_id = ?1",
        [company_id],
        |r| r.get(0),
    )
    .optional()
    .map(|value| value.unwrap_or(0))
    .map_err(map_sql)
}

impl SqliteUnitOfWork<'_> {
    /// Upsert one custom field index row.
    pub fn upsert_custom_field_index(
        &mut self,
        company_id: &str,
        entity_id: &str,
        record_id: &str,
        field_id: &str,
        value_text: &str,
        value_num: Option<f64>,
    ) -> Result<(), StorageError> {
        self.tx()
            .execute(
                "INSERT INTO custom_field_index (company_id, entity_id, record_id, field_id, value_text, value_num)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(company_id, entity_id, record_id, field_id)
                 DO UPDATE SET value_text = excluded.value_text, value_num = excluded.value_num",
                params![company_id, entity_id, record_id, field_id, value_text, value_num],
            )
            .map_err(map_sql)?;
        Ok(())
    }

    /// Insert or bump the company metadata schema version.
    pub fn bump_meta_schema(&mut self) -> Result<i64, StorageError> {
        let company = self.actor().company_id.to_canonical();
        let now = self.now_rfc3339();
        let current = read_meta_schema_version(self.tx(), &company)?;
        let next = current + 1;
        self.tx()
            .execute(
                "INSERT INTO meta_schema_state (company_id, version, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(company_id) DO UPDATE SET version = excluded.version, updated_at = excluded.updated_at",
                params![company, next, now],
            )
            .map_err(map_sql)?;
        Ok(next)
    }
}

/// Seed defaults for every live company missing them. Used after migrate.
pub fn seed_missing_defaults(
    conn: &mut Connection,
    actor: ca_core_domain::ActorContext,
    clock: &dyn ca_storage_core::Clock,
) -> Result<(), StorageError> {
    let companies = list_companies(conn)?;
    for company in companies {
        let Some(id) = company.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let mut scoped = actor.clone();
        scoped.company_id = ca_core_domain::CompanyId::parse(id).map_err(|e| StorageError::Invalid(e.to_string()))?;
        let mut uow = SqliteUnitOfWork::begin(conn, scoped, clock)?;
        let mut n = 0u32;
        let now = clock.now_ms();
        let mut ids = || {
            n += 1;
            let mut ids_gen = ca_core_domain::SystemIdGen;
            let _ = now;
            ca_core_domain::IdGen::next_v7(&mut ids_gen, clock.now_ms()).to_canonical()
        };
        seed_company_defaults(&mut uow, &mut ids)?;
        uow.commit_owned()?;
    }
    Ok(())
}
