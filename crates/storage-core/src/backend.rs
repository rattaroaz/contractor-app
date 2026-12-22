//! Backend-neutral repository traits implemented by SQLite and PostgreSQL.

use serde_json::Value;

use crate::StorageError;

/// Storage backend kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendKind {
    /// Single-node SQLite WAL.
    Sqlite,
    /// PostgreSQL with RLS.
    Postgres,
}

impl BackendKind {
    /// Stable label.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sqlite => "sqlite",
            Self::Postgres => "postgres",
        }
    }
}

/// Per-request tenant session. PostgreSQL applies this with SET LOCAL inside a transaction.
#[derive(Clone, Debug, Default)]
pub struct TenantSession {
    /// Company id. Empty means no tenant rows are visible.
    pub company_id: String,
    /// Acting user id.
    pub user_id: String,
    /// Role name or id.
    pub role: String,
    /// Optional branch restriction.
    pub branch_scope: String,
}

/// Health snapshot used by `/readyz`.
#[derive(Clone, Debug)]
pub struct BackendHealth {
    /// Database reachable.
    pub reachable: bool,
    /// Applied schema version.
    pub schema_version: i64,
    /// Backend kind.
    pub backend: BackendKind,
}

/// One listed entity row.
pub type EntityRow = Value;

/// Backend-neutral store used by the server. Domain services depend on this trait.
pub trait Store: Send {
    /// Backend kind.
    fn kind(&self) -> BackendKind;
    /// Apply migrations.
    fn migrate(&mut self) -> Result<i64, StorageError>;
    /// Health and schema version.
    fn health(&mut self) -> Result<BackendHealth, StorageError>;
    /// Begin a tenant-scoped transaction.
    fn begin_tenant(&mut self, session: &TenantSession) -> Result<(), StorageError>;
    /// Commit the tenant transaction.
    fn commit(&mut self) -> Result<(), StorageError>;
    /// Roll back the tenant transaction.
    fn rollback(&mut self) -> Result<(), StorageError>;
    /// List live rows for a table ordered by id.
    fn list_table(&mut self, table: &str, limit: i64, offset: i64) -> Result<Vec<EntityRow>, StorageError>;
    /// Get one row by id.
    fn get_row(&mut self, table: &str, id: &str) -> Result<Option<EntityRow>, StorageError>;
    /// Insert a row from a JSON object.
    fn insert_row(&mut self, table: &str, row: &EntityRow) -> Result<(), StorageError>;
    /// Update a row when `row_version` matches. Returns false on conflict.
    fn update_row(
        &mut self,
        table: &str,
        id: &str,
        expected_version: i64,
        patch: &EntityRow,
    ) -> Result<bool, StorageError>;
    /// Soft-delete a live row.
    fn soft_delete(&mut self, table: &str, id: &str) -> Result<bool, StorageError>;
    /// Restore a soft-deleted row.
    fn restore(&mut self, table: &str, id: &str) -> Result<bool, StorageError>;
    /// Full-text search.
    fn search(&mut self, query: &str, limit: i64) -> Result<Vec<EntityRow>, StorageError>;
    /// Row count for a table, including soft-deleted rows.
    fn count_table(&mut self, table: &str) -> Result<i64, StorageError>;
    /// Canonical checksum of a table.
    fn checksum_table(&mut self, table: &str) -> Result<String, StorageError>;
    /// Checkpoint WAL when the backend supports it.
    fn checkpoint(&mut self) -> Result<(), StorageError>;
}

/// Tables that both backends expose through the generic entity API.
pub const ENTITY_TABLES: &[&str] = &[
    "companies",
    "branches",
    "accounts",
    "contacts",
    "sites",
    "leads",
    "jobs",
    "custom_records",
    "meta_entities",
    "meta_fields",
    "roles",
    "agent_principals",
    "agent_proposals",
];
