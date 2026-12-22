//! Server-mode SQLite helpers: lock file, tenant isolation, and Store implementation.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use ca_storage_core::{BackendHealth, BackendKind, EntityRow, StorageError, Store, TenantSession, table_checksum};
use rusqlite::{Connection, OptionalExtension, params_from_iter};
use serde_json::{Map, Value, json};

use crate::{Db, migrate, refuse_network_path, schema_version};

/// Exclusive lock held for the lifetime of a SQLite server process.
pub struct ServerLock {
    path: PathBuf,
    _file: File,
}

impl ServerLock {
    /// Acquire `<db>.server.lock`. A second instance fails with an explanation.
    pub fn acquire(db_path: &Path) -> Result<Self, StorageError> {
        refuse_network_path(db_path)?;
        let path = lock_path(db_path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| StorageError::Engine(e.to_string()))?;
        }
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                let pid = std::process::id();
                writeln!(file, "{pid}").map_err(|e| StorageError::Engine(e.to_string()))?;
                Ok(Self { path, _file: file })
            }
            Err(_) => Err(StorageError::Conflict(format!(
                "another ca-server process already owns {}",
                db_path.display()
            ))),
        }
    }
}

impl Drop for ServerLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn lock_path(db_path: &Path) -> PathBuf {
    let mut path = db_path.as_os_str().to_os_string();
    path.push(".server.lock");
    PathBuf::from(path)
}

/// Detect network filesystems, with an optional mock override for tests.
pub fn refuse_network_path_with_mock(path: &Path, mock_fstype: Option<&str>) -> Result<(), StorageError> {
    if let Some(fstype) = mock_fstype {
        let lower = fstype.to_ascii_lowercase();
        if matches!(lower.as_str(), "nfs" | "nfs4" | "cifs" | "smb" | "smb2" | "smbfs") {
            return Err(StorageError::NetworkFilesystem(format!(
                "{} is on {fstype}",
                path.display()
            )));
        }
        return Ok(());
    }
    refuse_network_path(path)
}

/// SQLite store used by the server.
pub struct SqliteStore {
    db: Db,
    session: TenantSession,
    in_tx: bool,
}

impl SqliteStore {
    /// Open a server database.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        Ok(Self {
            db: Db::open(path)?,
            session: TenantSession::default(),
            in_tx: false,
        })
    }

    /// Borrow the database.
    pub fn db(&self) -> &Db {
        &self.db
    }

    /// Mutable database.
    pub fn db_mut(&mut self) -> &mut Db {
        &mut self.db
    }

    fn conn(&self) -> &Connection {
        self.db.conn()
    }

    fn require_company(&self) -> Result<&str, StorageError> {
        if self.session.company_id.trim().is_empty() {
            return Err(StorageError::Invalid("company scope is required".into()));
        }
        Ok(self.session.company_id.as_str())
    }
}

impl Store for SqliteStore {
    fn kind(&self) -> BackendKind {
        BackendKind::Sqlite
    }

    fn migrate(&mut self) -> Result<i64, StorageError> {
        let path = self.db.path().to_path_buf();
        migrate(self.db.conn_mut(), &path)?;
        schema_version(self.db.conn())
    }

    fn health(&mut self) -> Result<BackendHealth, StorageError> {
        let version = schema_version(self.db.conn())?;
        Ok(BackendHealth {
            reachable: true,
            schema_version: version,
            backend: BackendKind::Sqlite,
        })
    }

    fn begin_tenant(&mut self, session: &TenantSession) -> Result<(), StorageError> {
        if self.in_tx {
            self.rollback()?;
        }
        self.session = session.clone();
        self.db
            .conn()
            .execute_batch("BEGIN IMMEDIATE")
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        self.in_tx = true;
        Ok(())
    }

    fn commit(&mut self) -> Result<(), StorageError> {
        if self.in_tx {
            self.db
                .conn()
                .execute_batch("COMMIT")
                .map_err(|e| StorageError::Engine(e.to_string()))?;
            self.in_tx = false;
        }
        Ok(())
    }

    fn rollback(&mut self) -> Result<(), StorageError> {
        if self.in_tx {
            self.db
                .conn()
                .execute_batch("ROLLBACK")
                .map_err(|e| StorageError::Engine(e.to_string()))?;
            self.in_tx = false;
        }
        Ok(())
    }

    fn list_table(&mut self, table: &str, limit: i64, offset: i64) -> Result<Vec<EntityRow>, StorageError> {
        let table = sanitize_table(table)?;
        let company = self.require_company()?.to_string();
        let sql = if table == "companies" {
            format!("SELECT * FROM {table} WHERE id = ?1 AND deleted_at IS NULL ORDER BY id LIMIT ?2 OFFSET ?3")
        } else if has_column(self.conn(), table, "deleted_at")? {
            format!("SELECT * FROM {table} WHERE company_id = ?1 AND deleted_at IS NULL ORDER BY id LIMIT ?2 OFFSET ?3")
        } else if has_column(self.conn(), table, "company_id")? {
            format!("SELECT * FROM {table} WHERE company_id = ?1 ORDER BY id LIMIT ?2 OFFSET ?3")
        } else {
            format!("SELECT * FROM {table} ORDER BY id LIMIT ?1 OFFSET ?2")
        };
        let mut stmt = self
            .conn()
            .prepare(&sql)
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        let rows = if sql.contains("?3") {
            stmt.query_map(
                params_from_iter([json_text(&company), limit.to_string(), offset.to_string()]),
                row_to_json,
            )
        } else {
            stmt.query_map(params_from_iter([limit.to_string(), offset.to_string()]), row_to_json)
        }
        .map_err(|e| StorageError::Engine(e.to_string()))?;
        collect_rows(rows)
    }

    fn get_row(&mut self, table: &str, id: &str) -> Result<Option<EntityRow>, StorageError> {
        let table = sanitize_table(table)?;
        let company = self.require_company()?.to_string();
        let sql = if table == "companies" {
            format!("SELECT * FROM {table} WHERE id = ?1")
        } else {
            format!("SELECT * FROM {table} WHERE id = ?1 AND company_id = ?2")
        };
        let mut stmt = self
            .conn()
            .prepare(&sql)
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        let row = if table == "companies" {
            stmt.query_row([id], row_to_json).optional()
        } else {
            stmt.query_row([id, company.as_str()], row_to_json).optional()
        }
        .map_err(|e| StorageError::Engine(e.to_string()))?;
        if table == "companies"
            && let Some(value) = &row
            && value.get("id").and_then(|v| v.as_str()) != Some(company.as_str())
        {
            return Ok(None);
        }
        Ok(row)
    }

    fn insert_row(&mut self, table: &str, row: &EntityRow) -> Result<(), StorageError> {
        let table = sanitize_table(table)?;
        let company = self.require_company()?.to_string();
        let obj = row
            .as_object()
            .ok_or_else(|| StorageError::Invalid("row must be an object".into()))?;
        if table != "companies" {
            match obj.get("company_id").and_then(|v| v.as_str()) {
                Some(value) if value == company => {}
                _ => return Err(StorageError::Invalid("company_id mismatch".into())),
            }
        } else if obj.get("id").and_then(|v| v.as_str()) != Some(company.as_str()) {
            return Err(StorageError::Invalid("company_id mismatch".into()));
        }
        let cols: Vec<&String> = obj.keys().collect();
        let placeholders: Vec<String> = (1..=cols.len()).map(|i| format!("?{i}")).collect();
        let sql = format!(
            "INSERT INTO {table} ({}) VALUES ({})",
            cols.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", "),
            placeholders.join(", ")
        );
        let values: Vec<String> = cols.iter().map(|c| json_to_sql(&obj[*c])).collect();
        self.conn()
            .execute(&sql, params_from_iter(values))
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        Ok(())
    }

    fn update_row(
        &mut self,
        table: &str,
        id: &str,
        expected_version: i64,
        patch: &EntityRow,
    ) -> Result<bool, StorageError> {
        let table = sanitize_table(table)?;
        let company = self.require_company()?.to_string();
        let obj = patch
            .as_object()
            .ok_or_else(|| StorageError::Invalid("patch must be an object".into()))?;
        let mut assignments = Vec::new();
        let mut values = Vec::new();
        for (idx, (key, value)) in obj.iter().enumerate() {
            if key == "id" || key == "company_id" {
                continue;
            }
            assignments.push(format!("{key} = ?{}", idx + 1));
            values.push(json_to_sql(value));
        }
        if assignments.is_empty() {
            return Ok(true);
        }
        let next = values.len();
        values.push(id.to_string());
        values.push(company);
        values.push(expected_version.to_string());
        let sql = format!(
            "UPDATE {table} SET {}, row_version = row_version + 1 WHERE id = ?{} AND company_id = ?{} AND row_version = ?{}",
            assignments.join(", "),
            next + 1,
            next + 2,
            next + 3
        );
        let changed = self
            .conn()
            .execute(&sql, params_from_iter(values))
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        Ok(changed == 1)
    }

    fn soft_delete(&mut self, table: &str, id: &str) -> Result<bool, StorageError> {
        let table = sanitize_table(table)?;
        let company = self.require_company()?.to_string();
        let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let changed = self
            .conn()
            .execute(
                &format!(
                    "UPDATE {table} SET deleted_at = ?1, row_version = row_version + 1 WHERE id = ?2 AND company_id = ?3 AND deleted_at IS NULL"
                ),
                rusqlite::params![now, id, company],
            )
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        Ok(changed == 1)
    }

    fn restore(&mut self, table: &str, id: &str) -> Result<bool, StorageError> {
        let table = sanitize_table(table)?;
        let company = self.require_company()?.to_string();
        let changed = self
            .conn()
            .execute(
                &format!(
                    "UPDATE {table} SET deleted_at = NULL, row_version = row_version + 1 WHERE id = ?1 AND company_id = ?2 AND deleted_at IS NOT NULL"
                ),
                rusqlite::params![id, company],
            )
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        Ok(changed == 1)
    }

    fn search(&mut self, query: &str, limit: i64) -> Result<Vec<EntityRow>, StorageError> {
        let company = self.require_company()?.to_string();
        let mut rows = crate::search_index(self.conn(), &crate::CompanyScope::new(company)?, query)
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        rows.truncate(limit.max(0) as usize);
        Ok(rows)
    }

    fn count_table(&mut self, table: &str) -> Result<i64, StorageError> {
        let table = sanitize_table(table)?;
        self.conn()
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .map_err(|e| StorageError::Engine(e.to_string()))
    }

    fn checksum_table(&mut self, table: &str) -> Result<String, StorageError> {
        let table = sanitize_table(table)?;
        let mut stmt = self
            .conn()
            .prepare(&format!("SELECT * FROM {table} ORDER BY id"))
            .or_else(|_| self.conn().prepare(&format!("SELECT * FROM {table}")))
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        let rows = stmt
            .query_map([], row_to_json)
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        let collected = collect_rows(rows)?;
        Ok(table_checksum(&collected))
    }

    fn checkpoint(&mut self) -> Result<(), StorageError> {
        crate::checkpoint_truncate(self.db.conn())
    }
}

fn sanitize_table(table: &str) -> Result<&str, StorageError> {
    if table.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Ok(table)
    } else {
        Err(StorageError::Invalid("invalid table".into()))
    }
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, StorageError> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    for name in names {
        if name.map_err(|e| StorageError::Engine(e.to_string()))? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn row_to_json(row: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    let mut map = Map::new();
    let stmt = row.as_ref();
    for idx in 0..stmt.column_count() {
        let name = stmt.column_name(idx).unwrap_or("col").to_string();
        let value = match row.get_ref(idx)? {
            rusqlite::types::ValueRef::Null => Value::Null,
            rusqlite::types::ValueRef::Integer(v) => {
                if name.starts_with("is_") || name.ends_with("_enabled") || name == "posted" || name == "taxable" {
                    Value::Bool(v != 0)
                } else {
                    json!(v)
                }
            }
            rusqlite::types::ValueRef::Real(v) => json!(v),
            rusqlite::types::ValueRef::Text(v) => Value::String(String::from_utf8_lossy(v).into_owned()),
            rusqlite::types::ValueRef::Blob(v) => Value::String(hex::encode(v)),
        };
        map.insert(name, value);
    }
    Ok(Value::Object(map))
}

fn collect_rows(
    rows: rusqlite::MappedRows<'_, impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<Value>>,
) -> Result<Vec<Value>, StorageError> {
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| StorageError::Engine(e.to_string()))?);
    }
    Ok(out)
}

fn json_to_sql(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(flag) => {
            if *flag {
                "1".into()
            } else {
                "0".into()
            }
        }
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn json_text(text: &str) -> String {
    text.to_string()
}

/// Count helper used by isolation tests that omit company filters in SQL but still go through Store.
pub fn isolated_count(store: &mut SqliteStore, table: &str) -> Result<i64, StorageError> {
    Ok(store.list_table(table, 10_000, 0)?.len() as i64)
}
