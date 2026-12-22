use ca_core_domain::{ActorContext, ActorType, ApprovalStatus};
use ca_storage_core::{Clock, Hlc, OutboxOp, StorageError, UnitOfWork};
use ca_sync_protocol::content_hash;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::{Map, Value, json};

/// Company row used by foundation writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompanyRow {
    /// Id.
    pub id: String,
    /// Name.
    pub name: String,
    /// Legal name.
    pub legal_name: Option<String>,
    /// Currency.
    pub default_currency: String,
    /// IANA time zone.
    pub time_zone: String,
    /// Row version.
    pub row_version: i64,
    /// HLC.
    pub hlc_ts: String,
    /// Soft delete.
    pub deleted_at: Option<String>,
    /// Approval.
    pub approval_status: String,
}

/// SQLite unit of work. All synced writes go through this type.
pub struct SqliteUnitOfWork<'a> {
    tx: Option<Transaction<'a>>,
    actor: ActorContext,
    clock: &'a dyn Clock,
    last_hlc: Hlc,
    proposal_id: Option<String>,
    approved_by: Option<String>,
    approved_at: Option<String>,
}

impl<'a> SqliteUnitOfWork<'a> {
    /// Begin an immediate transaction and load the persisted HLC.
    pub fn begin(conn: &'a mut Connection, actor: ActorContext, clock: &'a dyn Clock) -> Result<Self, StorageError> {
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        let saved_device: Option<String> = tx
            .query_row("SELECT value FROM app_meta WHERE key = 'device_id'", [], |r| r.get(0))
            .optional()
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        match saved_device.as_deref() {
            Some(saved) if saved != actor.device_id.to_canonical() => {
                return Err(StorageError::Invalid(
                    "device_id does not match app_meta.device_id".into(),
                ));
            }
            Some(_) => {}
            None => {
                return Err(StorageError::Invalid("app_meta.device_id is not initialized".into()));
            }
        }
        let last_hlc = load_or_init_hlc(&tx, &actor, clock)?;
        Ok(Self {
            tx: Some(tx),
            actor,
            clock,
            last_hlc,
            proposal_id: None,
            approved_by: None,
            approved_at: None,
        })
    }

    /// Stamp later change_log rows with proposal approval fields (G-14).
    pub fn set_approval_audit(&mut self, proposal_id: &str, approved_by: &str, approved_at: &str) {
        self.proposal_id = Some(proposal_id.to_string());
        self.approved_by = Some(approved_by.to_string());
        self.approved_at = Some(approved_at.to_string());
    }

    fn tx_ref(&self) -> &Transaction<'a> {
        self.tx.as_ref().expect("unit of work is open")
    }

    /// Current actor.
    pub fn actor(&self) -> &ActorContext {
        &self.actor
    }

    /// Borrow the transaction connection.
    pub fn tx(&self) -> &Transaction<'a> {
        self.tx_ref()
    }

    /// Next local HLC, persisted to app_meta.
    pub fn tick(&mut self) -> Result<Hlc, StorageError> {
        let next = Hlc::tick_local(&self.last_hlc, self.clock, self.actor.device_id);
        self.last_hlc = next.clone();
        self.tx_ref()
            .execute(
                "INSERT INTO app_meta (key, value) VALUES ('last_hlc', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [next.encode()],
            )
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        Ok(next)
    }

    /// RFC 3339 UTC timestamp with milliseconds from the injected clock.
    pub fn now_rfc3339(&self) -> String {
        rfc3339_ms(self.clock.now_ms())
    }

    /// Insert a company and record change_log + outbox.
    pub fn insert_company(&mut self, row: &CompanyRow) -> Result<(), StorageError> {
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        self.tx_ref()
            .execute(
                "INSERT INTO companies (
                    id, company_id, name, legal_name, default_currency, time_zone,
                    device_id, hlc_ts, row_version, created_at, updated_at, deleted_at,
                    created_by, updated_by, actor_type, actor_id, approval_status, proposal_id
                ) VALUES (?1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?8, NULL, ?9, ?9, ?10, ?9, ?11, NULL)",
                params![
                    row.id,
                    row.name,
                    row.legal_name,
                    row.default_currency,
                    row.time_zone,
                    self.actor.device_id.to_canonical(),
                    hlc.encode(),
                    now,
                    self.actor.actor_id.to_canonical(),
                    self.actor.actor_type.as_str(),
                    row.approval_status,
                ],
            )
            .map_err(map_sql)?;
        self.log_field("companies", &row.id, "name", None, Some(&row.name), &hlc, &now)?;
        self.log_field(
            "companies",
            &row.id,
            "time_zone",
            None,
            Some(&row.time_zone),
            &hlc,
            &now,
        )?;
        self.append_outbox(
            "companies",
            &row.id,
            OutboxOp::Insert,
            &json!({"name": row.name, "time_zone": row.time_zone, "default_currency": row.default_currency}),
            &hlc,
            &now,
        )?;
        Ok(())
    }

    /// Update company fields. Unchanged values produce no log entries.
    pub fn update_company(&mut self, id: &str, name: &str, time_zone: &str) -> Result<bool, StorageError> {
        let current = self.get_company(id)?.ok_or(StorageError::NotFound)?;
        if current.deleted_at.is_some() {
            return Err(StorageError::NotFound);
        }
        let mut changes = Map::new();
        if current.name != name {
            changes.insert("name".into(), json!(name));
        }
        if current.time_zone != time_zone {
            changes.insert("time_zone".into(), json!(time_zone));
        }
        if changes.is_empty() {
            return Ok(false);
        }
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        self.tx_ref()
            .execute(
                "UPDATE companies SET name = ?1, time_zone = ?2, device_id = ?3, hlc_ts = ?4,
                    row_version = row_version + 1, updated_at = ?5, updated_by = ?6,
                    actor_type = ?7, actor_id = ?6
                 WHERE id = ?8 AND company_id = ?9 AND deleted_at IS NULL",
                params![
                    name,
                    time_zone,
                    self.actor.device_id.to_canonical(),
                    hlc.encode(),
                    now,
                    self.actor.actor_id.to_canonical(),
                    self.actor.actor_type.as_str(),
                    id,
                    self.actor.company_id.to_canonical(),
                ],
            )
            .map_err(map_sql)?;
        if current.name != name {
            self.log_field("companies", id, "name", Some(&current.name), Some(name), &hlc, &now)?;
        }
        if current.time_zone != time_zone {
            self.log_field(
                "companies",
                id,
                "time_zone",
                Some(&current.time_zone),
                Some(time_zone),
                &hlc,
                &now,
            )?;
        }
        self.append_outbox("companies", id, OutboxOp::Update, &Value::Object(changes), &hlc, &now)?;
        Ok(true)
    }

    /// Soft-delete a company.
    pub fn soft_delete_company(&mut self, id: &str) -> Result<(), StorageError> {
        let current = self.get_company(id)?.ok_or(StorageError::NotFound)?;
        if current.deleted_at.is_some() {
            return Ok(());
        }
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        self.tx_ref()
            .execute(
                "UPDATE companies SET deleted_at = ?1, device_id = ?2, hlc_ts = ?3,
                    row_version = row_version + 1, updated_at = ?1, updated_by = ?4,
                    actor_type = ?5, actor_id = ?4
                 WHERE id = ?6 AND company_id = ?7",
                params![
                    now,
                    self.actor.device_id.to_canonical(),
                    hlc.encode(),
                    self.actor.actor_id.to_canonical(),
                    self.actor.actor_type.as_str(),
                    id,
                    self.actor.company_id.to_canonical(),
                ],
            )
            .map_err(map_sql)?;
        self.tx_ref()
            .execute(
                "INSERT INTO tombstones (table_name, row_id, company_id, deleted_at, hlc_ts, device_id)
                 VALUES ('companies', ?1, ?1, ?2, ?3, ?4)
                 ON CONFLICT(table_name, row_id) DO UPDATE SET deleted_at = excluded.deleted_at, hlc_ts = excluded.hlc_ts",
                params![id, now, hlc.encode(), self.actor.device_id.to_canonical()],
            )
            .map_err(map_sql)?;
        self.log_field("companies", id, "deleted_at", None, Some(&now), &hlc, &now)?;
        self.append_outbox(
            "companies",
            id,
            OutboxOp::SoftDelete,
            &json!({"deleted_at": now}),
            &hlc,
            &now,
        )?;
        Ok(())
    }

    /// Restore a soft-deleted company.
    pub fn restore_company(&mut self, id: &str) -> Result<(), StorageError> {
        let current = self.get_company(id)?.ok_or(StorageError::NotFound)?;
        let Some(old) = current.deleted_at.clone() else {
            return Ok(());
        };
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        self.tx_ref()
            .execute(
                "UPDATE companies SET deleted_at = NULL, device_id = ?1, hlc_ts = ?2,
                    row_version = row_version + 1, updated_at = ?3, updated_by = ?4,
                    actor_type = ?5, actor_id = ?4
                 WHERE id = ?6 AND company_id = ?7",
                params![
                    self.actor.device_id.to_canonical(),
                    hlc.encode(),
                    now,
                    self.actor.actor_id.to_canonical(),
                    self.actor.actor_type.as_str(),
                    id,
                    self.actor.company_id.to_canonical(),
                ],
            )
            .map_err(map_sql)?;
        self.tx_ref()
            .execute(
                "DELETE FROM tombstones WHERE table_name = 'companies' AND row_id = ?1 AND company_id = ?2",
                params![id, self.actor.company_id.to_canonical()],
            )
            .map_err(map_sql)?;
        self.log_field("companies", id, "deleted_at", Some(&old), None, &hlc, &now)?;
        self.append_outbox(
            "companies",
            id,
            OutboxOp::Restore,
            &json!({"deleted_at": null}),
            &hlc,
            &now,
        )?;
        Ok(())
    }

    /// Load a company, including soft-deleted rows.
    pub fn get_company(&self, id: &str) -> Result<Option<CompanyRow>, StorageError> {
        self.tx_ref()
            .query_row(
                "SELECT id, name, legal_name, default_currency, time_zone, row_version, hlc_ts, deleted_at, approval_status
                 FROM companies WHERE id = ?1 AND company_id = ?2",
                params![id, self.actor.company_id.to_canonical()],
                |r| {
                    Ok(CompanyRow {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        legal_name: r.get(2)?,
                        default_currency: r.get(3)?,
                        time_zone: r.get(4)?,
                        row_version: r.get(5)?,
                        hlc_ts: r.get(6)?,
                        deleted_at: r.get(7)?,
                        approval_status: r.get(8)?,
                    })
                },
            )
            .optional()
            .map_err(map_sql)
    }

    /// Default query: live companies only.
    pub fn list_live_companies(&self) -> Result<Vec<CompanyRow>, StorageError> {
        let mut stmt = self
            .tx_ref()
            .prepare(
                "SELECT id, name, legal_name, default_currency, time_zone, row_version, hlc_ts, deleted_at, approval_status
                 FROM companies WHERE deleted_at IS NULL AND company_id = ?1 ORDER BY name",
            )
            .map_err(map_sql)?;
        let rows = stmt
            .query_map([self.actor.company_id.to_canonical()], |r| {
                Ok(CompanyRow {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    legal_name: r.get(2)?,
                    default_currency: r.get(3)?,
                    time_zone: r.get(4)?,
                    row_version: r.get(5)?,
                    hlc_ts: r.get(6)?,
                    deleted_at: r.get(7)?,
                    approval_status: r.get(8)?,
                })
            })
            .map_err(map_sql)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_sql)?);
        }
        Ok(out)
    }

    /// Insert a foundation estimate (Phase 0 financial-boundary fixture).
    pub fn insert_estimate(
        &mut self,
        id: &str,
        number: &str,
        title: &str,
        total_minor: i64,
        approval: ApprovalStatus,
    ) -> Result<(), StorageError> {
        self.insert_financial("estimates", "estimate_number", id, number, title, total_minor, approval)
    }

    /// Insert a foundation invoice.
    pub fn insert_invoice(
        &mut self,
        id: &str,
        number: &str,
        title: &str,
        total_minor: i64,
        approval: ApprovalStatus,
    ) -> Result<(), StorageError> {
        self.insert_financial("invoices", "invoice_number", id, number, title, total_minor, approval)
    }

    #[allow(clippy::too_many_arguments)]
    fn insert_financial(
        &mut self,
        table: &str,
        number_col: &str,
        id: &str,
        number: &str,
        title: &str,
        total_minor: i64,
        approval: ApprovalStatus,
    ) -> Result<(), StorageError> {
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        let sql = format!(
            "INSERT INTO {table} (
                id, company_id, {number_col}, title, total_minor, currency,
                device_id, hlc_ts, row_version, created_at, updated_at,
                actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, ?3, ?4, ?5, 'USD', ?6, ?7, 1, ?8, ?8, ?9, ?10, ?11)"
        );
        self.tx_ref()
            .execute(
                &sql,
                params![
                    id,
                    self.actor.company_id.to_canonical(),
                    number,
                    title,
                    total_minor,
                    self.actor.device_id.to_canonical(),
                    hlc.encode(),
                    now,
                    self.actor.actor_type.as_str(),
                    self.actor.actor_id.to_canonical(),
                    approval.as_str(),
                ],
            )
            .map_err(map_sql)?;
        self.log_field(
            table,
            id,
            "total_minor",
            None,
            Some(&total_minor.to_string()),
            &hlc,
            &now,
        )?;
        self.append_outbox(
            table,
            id,
            OutboxOp::Insert,
            &json!({"total_minor": total_minor, "title": title}),
            &hlc,
            &now,
        )?;
        Ok(())
    }

    /// Update a financial document total. Used when an approved proposal is applied.
    pub fn update_financial_total(&mut self, table: &str, id: &str, total_minor: i64) -> Result<(), StorageError> {
        if table != "estimates" && table != "invoices" {
            return Err(StorageError::Invalid("unknown financial table".into()));
        }
        let sql_get = format!(
            "SELECT total_minor, approval_status FROM {table} WHERE id = ?1 AND company_id = ?2 AND deleted_at IS NULL"
        );
        let (old, status): (i64, String) = self
            .tx_ref()
            .query_row(&sql_get, params![id, self.actor.company_id.to_canonical()], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(map_sql)?;
        if old == total_minor {
            return Ok(());
        }
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        let sql = format!(
            "UPDATE {table} SET total_minor = ?1, device_id = ?2, hlc_ts = ?3, row_version = row_version + 1,
                updated_at = ?4, updated_by = ?5, actor_type = ?6, actor_id = ?5
             WHERE id = ?7 AND company_id = ?8 AND deleted_at IS NULL"
        );
        self.tx_ref()
            .execute(
                &sql,
                params![
                    total_minor,
                    self.actor.device_id.to_canonical(),
                    hlc.encode(),
                    now,
                    self.actor.actor_id.to_canonical(),
                    self.actor.actor_type.as_str(),
                    id,
                    self.actor.company_id.to_canonical(),
                ],
            )
            .map_err(map_sql)?;
        // Pending agent edits must never change approval_status; this path is the approved apply.
        let _ = status;
        self.log_field(
            table,
            id,
            "total_minor",
            Some(&old.to_string()),
            Some(&total_minor.to_string()),
            &hlc,
            &now,
        )?;
        self.append_outbox(
            table,
            id,
            OutboxOp::Update,
            &json!({"total_minor": total_minor}),
            &hlc,
            &now,
        )?;
        Ok(())
    }

    /// Read HLC and content hash for a row, used by proposal staleness.
    pub fn row_version_stamp(&self, table: &str, id: &str) -> Result<(String, String, i64), StorageError> {
        let allowed = [
            "companies",
            "branches",
            "local_users",
            "estimates",
            "invoices",
            "agent_principals",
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
            "client_proposals",
            "contracts",
            "documents",
            "schedule_tasks",
            "change_orders",
            "work_orders",
            "sub_pay_runs",
            "subcontractors",
            "employees",
            "time_entries",
            "equipment",
            "purchase_orders",
            "vendor_bills",
            "job_cost_ledger",
            "payments_received",
            "schedule_of_values",
            "progress_applications",
        ];
        if !allowed.contains(&table) {
            return Err(StorageError::Invalid(format!("unsupported table {table}")));
        }
        let sql = format!("SELECT hlc_ts, row_version FROM {table} WHERE id = ?1 AND company_id = ?2");
        let (hlc, version): (String, i64) = self
            .tx_ref()
            .query_row(&sql, params![id, self.actor.company_id.to_canonical()], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(map_sql)?;
        let hash = content_hash_row(self.tx_ref(), table, id)?;
        Ok((hlc, hash, version))
    }

    /// Append a domain event in this transaction.
    pub fn emit_event(
        &mut self,
        event_type: &str,
        subject_table: &str,
        subject_id: &str,
        payload: &Value,
    ) -> Result<i64, StorageError> {
        let hlc = self.tick()?;
        let now = self.now_rfc3339();
        let mut ids = ca_core_domain::SystemIdGen;
        let id = ca_core_domain::IdGen::next_v7(&mut ids, self.clock.now_ms()).to_canonical();
        self.tx_ref()
            .execute(
                "INSERT INTO domain_events (
                    id, company_id, event_type, subject_table, subject_id, payload_json,
                    actor_type, actor_id, hlc_ts, occurred_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    id,
                    self.actor.company_id.to_canonical(),
                    event_type,
                    subject_table,
                    subject_id,
                    payload.to_string(),
                    self.actor.actor_type.as_str(),
                    self.actor.actor_id.to_canonical(),
                    hlc.encode(),
                    now,
                ],
            )
            .map_err(map_sql)?;
        Ok(self.tx_ref().last_insert_rowid())
    }

    /// Force a failure after writes, used by rollback tests.
    pub fn fail_for_test(&self) -> Result<(), StorageError> {
        Err(StorageError::Engine("forced failure".into()))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn log_field(
        &self,
        table: &str,
        row_id: &str,
        column: &str,
        old: Option<&str>,
        new: Option<&str>,
        hlc: &Hlc,
        now: &str,
    ) -> Result<(), StorageError> {
        if old == new {
            return Ok(());
        }
        self.tx_ref()
            .execute(
                "INSERT INTO change_log (
                    company_id, table_name, row_id, column_name, old_value, new_value,
                    hlc_ts, device_id, user_id, changed_at, actor_type, actor_id,
                    proposal_id, approved_by, approved_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?9, ?12, ?13, ?14)",
                params![
                    self.actor.company_id.to_canonical(),
                    table,
                    row_id,
                    column,
                    old,
                    new,
                    hlc.encode(),
                    self.actor.device_id.to_canonical(),
                    self.actor.actor_id.to_canonical(),
                    now,
                    self.actor.actor_type.as_str(),
                    self.proposal_id,
                    self.approved_by,
                    self.approved_at,
                ],
            )
            .map_err(map_sql)?;
        Ok(())
    }

    pub(crate) fn append_outbox(
        &self,
        table: &str,
        row_id: &str,
        op: OutboxOp,
        payload: &Value,
        hlc: &Hlc,
        now: &str,
    ) -> Result<(), StorageError> {
        self.tx_ref()
            .execute(
                "INSERT INTO sync_outbox (
                    company_id, table_name, row_id, op, payload_json, hlc_ts, device_id, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    self.actor.company_id.to_canonical(),
                    table,
                    row_id,
                    op.as_str(),
                    payload.to_string(),
                    hlc.encode(),
                    self.actor.device_id.to_canonical(),
                    now,
                ],
            )
            .map_err(map_sql)?;
        Ok(())
    }
}

impl UnitOfWork for SqliteUnitOfWork<'_> {
    fn commit(&mut self) -> Result<(), StorageError> {
        let tx = self
            .tx
            .take()
            .ok_or_else(|| StorageError::Engine("unit of work already finished".into()))?;
        tx.commit().map_err(map_sql)
    }

    fn rollback(&mut self) -> Result<(), StorageError> {
        if let Some(tx) = self.tx.take() {
            tx.rollback().map_err(map_sql)?;
        }
        Ok(())
    }
}

impl SqliteUnitOfWork<'_> {
    /// Commit and consume the unit of work.
    pub fn commit_owned(mut self) -> Result<(), StorageError> {
        self.commit()
    }
}

/// Allocate the next human-readable number inside the current connection/transaction.
pub fn allocate_number(conn: &Connection, company_id: &str, sequence_name: &str) -> Result<String, StorageError> {
    let changed = conn
        .execute(
            "UPDATE number_sequences SET next_value = next_value + 1
             WHERE company_id = ?1 AND sequence_name = ?2",
            params![company_id, sequence_name],
        )
        .map_err(map_sql)?;
    if changed == 0 {
        conn.execute(
            "INSERT INTO number_sequences (company_id, sequence_name, prefix, next_value, padding)
             VALUES (?1, ?2, '', 2, 4)",
            params![company_id, sequence_name],
        )
        .map_err(map_sql)?;
        return Ok(format!("{sequence_name}-0001"));
    }
    let (prefix, next, padding): (String, i64, i64) = conn
        .query_row(
            "SELECT prefix, next_value, padding FROM number_sequences WHERE company_id = ?1 AND sequence_name = ?2",
            params![company_id, sequence_name],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(map_sql)?;
    let allocated = next - 1;
    Ok(format!("{prefix}{allocated:0width$}", width = padding as usize))
}

/// Content hash of the current row payload.
pub fn content_hash_row(conn: &Connection, table: &str, id: &str) -> Result<String, StorageError> {
    let sql = match table {
        "companies" => {
            "SELECT id || '|' || name || '|' || time_zone || '|' || hlc_ts || '|' || row_version || '|' || approval_status || '|' || ifnull(deleted_at, '') FROM companies WHERE id = ?1"
        }
        "estimates" => {
            "SELECT id || '|' || title || '|' || total_minor || '|' || hlc_ts || '|' || row_version || '|' || approval_status || '|' || ifnull(deleted_at, '') FROM estimates WHERE id = ?1"
        }
        "invoices" => {
            "SELECT id || '|' || title || '|' || total_minor || '|' || hlc_ts || '|' || row_version || '|' || approval_status || '|' || ifnull(deleted_at, '') FROM invoices WHERE id = ?1"
        }
        "branches" => {
            "SELECT id || '|' || name || '|' || hlc_ts || '|' || row_version || '|' || ifnull(deleted_at, '') FROM branches WHERE id = ?1"
        }
        "local_users" => {
            "SELECT id || '|' || display_name || '|' || role || '|' || hlc_ts || '|' || row_version FROM local_users WHERE id = ?1"
        }
        "agent_principals" => {
            "SELECT id || '|' || name || '|' || status || '|' || hlc_ts || '|' || row_version FROM agent_principals WHERE id = ?1"
        }
        "accounts"
        | "sites"
        | "contacts"
        | "site_contacts"
        | "lead_sources"
        | "pipelines"
        | "pipeline_stages"
        | "leads"
        | "tasks"
        | "appointments"
        | "communications"
        | "jobs"
        | "job_contacts"
        | "job_team"
        | "cost_codes"
        | "estimate_lines"
        | "import_batches"
        | "vendors"
        | "catalog_items"
        | "pricebooks"
        | "pricebook_entries"
        | "labor_rates"
        | "assemblies"
        | "assembly_components"
        | "estimate_sections"
        | "estimate_option_groups"
        | "estimate_options"
        | "estimate_parameters"
        | "estimate_templates"
        | "tax_exemption_certificates"
        | "job_budgets"
        | "conversion_drafts"
        | "plan_documents"
        | "plan_sheets"
        | "takeoff_calibrations"
        | "takeoff_measurements"
        | "company_branding"
        | "document_templates"
        | "document_folders"
        | "documents"
        | "document_versions"
        | "print_jobs"
        | "client_proposals"
        | "client_proposal_lines"
        | "client_proposal_options"
        | "client_proposal_allowances"
        | "client_proposal_exclusions"
        | "payment_schedules"
        | "payment_milestones"
        | "contracts"
        | "contract_clauses"
        | "contract_clause_inclusions"
        | "deposit_invoice_drafts"
        | "signature_requests"
        | "signatures"
        | "signature_events"
        | "schedule_tasks"
        | "change_orders"
        | "work_orders"
        | "sub_pay_runs"
        | "subcontractors"
        | "employees"
        | "overtime_rules"
        | "prevailing_wage_rates"
        | "time_entries"
        | "equipment"
        | "equipment_usage"
        | "equipment_maintenance"
        | "company_phase6_settings"
        | "purchase_orders"
        | "purchase_order_lines"
        | "receipts_goods"
        | "receipt_lines"
        | "vendor_bills"
        | "vendor_bill_lines"
        | "expenses"
        | "job_cost_ledger"
        | "job_alerts"
        | "job_cost_snapshots"
        | "invoice_lines"
        | "payments_received"
        | "payment_allocations"
        | "schedule_of_values"
        | "sov_lines"
        | "progress_applications"
        | "progress_application_lines"
        | "invoice_reminders" => {
            // Generic stamp for Phase 2 tables.
            ""
        }
        _ => return Err(StorageError::Invalid(format!("unsupported table {table}"))),
    };
    if sql.is_empty() {
        let generic = format!(
            "SELECT id || '|' || hlc_ts || '|' || row_version || '|' || ifnull(deleted_at, '') FROM {table} WHERE id = ?1"
        );
        let payload: String = conn.query_row(&generic, [id], |r| r.get(0)).map_err(map_sql)?;
        return Ok(content_hash(payload.as_bytes()));
    }
    let payload: String = conn.query_row(sql, [id], |r| r.get(0)).map_err(map_sql)?;
    Ok(content_hash(payload.as_bytes()))
}

/// Sum approved, live financial documents. Draft and pending rows are excluded (G-15).
pub fn financial_totals(conn: &Connection, company_id: &str) -> Result<(i64, i64), StorageError> {
    let estimates: i64 = conn
        .query_row(
            "SELECT coalesce(sum(total_minor), 0) FROM estimates
             WHERE company_id = ?1 AND deleted_at IS NULL AND approval_status = 'approved'",
            [company_id],
            |r| r.get(0),
        )
        .map_err(map_sql)?;
    let invoices: i64 = conn
        .query_row(
            "SELECT coalesce(sum(total_minor), 0) FROM invoices
             WHERE company_id = ?1 AND deleted_at IS NULL AND approval_status = 'approved'",
            [company_id],
            |r| r.get(0),
        )
        .map_err(map_sql)?;
    Ok((estimates, invoices))
}

/// Persist device_id once and load last HLC. If saved clock is ahead of system time, continue from saved.
pub fn load_or_init_hlc(conn: &Connection, actor: &ActorContext, clock: &dyn Clock) -> Result<Hlc, StorageError> {
    let device = actor.device_id;
    let saved: Option<String> = conn
        .query_row("SELECT value FROM app_meta WHERE key = 'last_hlc'", [], |r| r.get(0))
        .optional()
        .map_err(map_sql)?;
    let now = clock.now_ms().max(0);
    match saved {
        Some(text) => {
            let last = Hlc::parse(&text)?;
            let _ = now;
            Ok(last)
        }
        None => Hlc::new(now, 0, device),
    }
}

/// Ensure device_id and last_hlc exist in app_meta.
pub fn persist_install_meta(conn: &Connection, device_id: &str, hlc: &Hlc) -> Result<(), StorageError> {
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES ('device_id', ?1)
         ON CONFLICT(key) DO NOTHING",
        [device_id],
    )
    .map_err(map_sql)?;
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES ('last_hlc', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [hlc.encode()],
    )
    .map_err(map_sql)?;
    Ok(())
}

fn rfc3339_ms(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let millis = ms.rem_euclid(1000);
    // time crate formatting without depending on local TZ.
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = tod / 3600;
    let min = (tod % 3600) / 60;
    let sec = tod % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}.{millis:03}Z")
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    // Howard Hinnant civil_from_days, Unix epoch.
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

fn map_sql(err: rusqlite::Error) -> StorageError {
    let text = err.to_string();
    if text.contains("FOREIGN KEY") || text.contains("UNIQUE") {
        StorageError::Conflict(text)
    } else {
        StorageError::Engine(text)
    }
}

// Silence unused import warning if ActorType is only used indirectly.
#[allow(dead_code)]
fn _actor_type_used(t: ActorType) -> &'static str {
    t.as_str()
}
