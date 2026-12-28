//! SQLite implementation: connection pragmas, migrations, UnitOfWork, outbox, change_log.

mod admin;
mod backup;
mod conn;
mod crm;
mod documents;
mod engine;
mod maintenance;
mod migrate;
mod netfs;
mod proposals;
mod queue;
mod rbac;
mod restore;
mod server;
mod uow;

pub use admin::{
    company_count, company_name, ensure_device, first_company_and_user, get_setting, insert_branch, insert_local_user,
    seed_default_sequences, update_branch, update_local_user, upsert_setting,
};
pub use backup::{
    BackupKind, BackupManifest, RetentionPolicy, apply_retention, export_csv_tables, export_json, export_sql_dump,
    online_backup,
};
pub use conn::{Db, OpenOptions, PragmaSnapshot, apply_connection_pragmas};
pub use crm::{
    CompanyScope, check_duplicates, company_default_country, get_row, list_companies, list_rows, list_rows_eq,
    list_rows_named, read_meta_schema_version, rebuild_search_index, search_index, seed_company_defaults,
    seed_missing_defaults,
};
pub use documents::{ensure_install_id, get_document_payload, put_document_payload};
pub use engine::{
    Engine, QueryTimer, WriteQueue, checkpoint_passive, checkpoint_truncate, integrity_check, quick_check,
};
pub use maintenance::{purge_tombstones, retain_standalone_outbox};
pub use migrate::{Migration, max_supported_schema, migrate, migration_files, refuse_newer_schema, schema_version};
pub use netfs::refuse_network_path;
pub use proposals::{
    ProposalRecord, count_calls_since, count_proposals_since, count_recent_calls, event_exists, insert_proposal,
    insert_tool_call, insert_tool_call_on, insert_tool_call_timed, install_device_id, list_events, load_agent_limits,
    load_agent_scopes, load_proposal, logical_snapshot, lookup_idempotency, mark_proposal, resolve_agent, row_hlc,
    store_idempotency, sum_proposal_amounts_since,
};
pub use proposals::{financial_total, get_live_company};
pub use queue::{
    attachment_hashes, change_log_for_proposal, expire_due_proposals, insert_agent, insert_attachment, insert_blob,
    list_activity, list_agents, list_proposal_events, list_proposals, proposal_risk, replace_scopes,
    rotate_agent_token, set_agent_status, update_limits,
};
pub use rbac::{
    add_permission, invite_user, list_audit, list_change_log, list_role_permissions, list_roles, list_users, seed_roles,
};
pub use restore::{RestoreReport, restore_backup};
/// Re-export so command queries can name the connection type without a direct rusqlite dependency.
pub use rusqlite::Connection;
pub use server::{ServerLock, SqliteStore, isolated_count, refuse_network_path_with_mock};
pub use uow::{
    CompanyRow, SqliteUnitOfWork, allocate_number, content_hash_row, financial_totals, persist_install_meta,
};

/// Embedded migration SQL, applied in order.
pub const MIGRATION_0001: &str = include_str!("../../../migrations/sqlite/0001_foundation.sql");
/// Agent foundation migration.
pub const MIGRATION_0002: &str = include_str!("../../../migrations/sqlite/0002_agent_foundation.sql");
/// Settings, blobs, and backup catalog.
pub const MIGRATION_0003: &str = include_str!("../../../migrations/sqlite/0003_settings_and_backups.sql");
/// CRM schema.
pub const MIGRATION_0004: &str = include_str!("../../../migrations/sqlite/0004_crm.sql");
/// Jobs backbone.
pub const MIGRATION_0005: &str = include_str!("../../../migrations/sqlite/0005_jobs.sql");
/// Full-text search index.
pub const MIGRATION_0006: &str = include_str!("../../../migrations/sqlite/0006_search_fts.sql");
/// Catalog, pricebooks, and assemblies.
pub const MIGRATION_0007: &str = include_str!("../../../migrations/sqlite/0007_catalog_pricebooks.sql");
/// Estimate expansion, tax, budgets, and conversion drafts.
pub const MIGRATION_0008: &str = include_str!("../../../migrations/sqlite/0008_estimates.sql");
/// Plan takeoff.
pub const MIGRATION_0009: &str = include_str!("../../../migrations/sqlite/0009_takeoff.sql");
/// Documents foundation.
pub const MIGRATION_0010: &str = include_str!("../../../migrations/sqlite/0010_documents.sql");
/// Customer proposals and contracts.
pub const MIGRATION_0011: &str = include_str!("../../../migrations/sqlite/0011_proposals_contracts.sql");
/// E-signatures.
pub const MIGRATION_0012: &str = include_str!("../../../migrations/sqlite/0012_signatures.sql");
/// Job execution.
pub const MIGRATION_0013: &str = include_str!("../../../migrations/sqlite/0013_execution.sql");
/// Change orders.
pub const MIGRATION_0014: &str = include_str!("../../../migrations/sqlite/0014_change_orders.sql");
/// Scheduling.
pub const MIGRATION_0015: &str = include_str!("../../../migrations/sqlite/0015_scheduling.sql");
/// Subcontractors and pay runs.
pub const MIGRATION_0016: &str = include_str!("../../../migrations/sqlite/0016_subcontractors.sql");
/// Document markup.
pub const MIGRATION_0017: &str = include_str!("../../../migrations/sqlite/0017_doc_markup.sql");
/// Time tracking and equipment.
pub const MIGRATION_0018: &str = include_str!("../../../migrations/sqlite/0018_time_equipment.sql");
/// Purchasing, receiving, and vendor bills.
pub const MIGRATION_0019: &str = include_str!("../../../migrations/sqlite/0019_purchasing.sql");
/// Job cost ledger, alerts, and snapshots.
pub const MIGRATION_0020: &str = include_str!("../../../migrations/sqlite/0020_job_costing.sql");
/// Billing, SOV, AIA applications, and payments.
pub const MIGRATION_0021: &str = include_str!("../../../migrations/sqlite/0021_billing.sql");
/// Custom metadata and records.
pub const MIGRATION_0022: &str = include_str!("../../../migrations/sqlite/0022_custom_metadata.sql");
/// Workflows and automations.
pub const MIGRATION_0023: &str = include_str!("../../../migrations/sqlite/0023_workflows_automations.sql");
/// Form layouts, saved views, and navigation.
pub const MIGRATION_0024: &str = include_str!("../../../migrations/sqlite/0024_views_layouts.sql");
/// Plugins, webhooks, and API tokens.
pub const MIGRATION_0025: &str = include_str!("../../../migrations/sqlite/0025_plugins_webhooks.sql");
/// Trade packs.
pub const MIGRATION_0026: &str = include_str!("../../../migrations/sqlite/0026_trade_packs.sql");
/// Auth, RBAC, and audit.
pub const MIGRATION_0027: &str = include_str!("../../../migrations/sqlite/0027_auth_rbac.sql");
/// Bidirectional sync storage.
pub const MIGRATION_0028: &str = include_str!("../../../migrations/sqlite/0028_sync.sql");
/// Accounting, payments, and integration queue.
pub const MIGRATION_0029: &str = include_str!("../../../migrations/sqlite/0029_integrations.sql");
/// Portals and job communications.
pub const MIGRATION_0030: &str = include_str!("../../../migrations/sqlite/0030_portals_comms.sql");
/// Tombstone purge, outbox archive, and resumable blob uploads.
pub const MIGRATION_0031: &str = include_str!("../../../migrations/sqlite/0031_maintenance.sql");
