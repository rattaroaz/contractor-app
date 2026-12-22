//! Online SQLite backup, retention, and data export.

use std::path::{Path, PathBuf};

use ca_storage_core::StorageError;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Why a backup was taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupKind {
    /// User clicked Back Up Now.
    Manual,
    /// Daily schedule.
    Scheduled,
    /// Taken before applying migrations.
    PreMigrate,
    /// Taken before restore.
    PreRestore,
    /// Safety copy of the live DB before swap.
    Safety,
}

impl BackupKind {
    /// Storage text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Scheduled => "scheduled",
            Self::PreMigrate => "pre_migrate",
            Self::PreRestore => "pre_restore",
            Self::Safety => "safety",
        }
    }
}

/// Manifest written next to a backup database.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupManifest {
    /// App version.
    pub app_version: String,
    /// Schema version.
    pub schema_version: i64,
    /// SHA-256 of the backup DB file.
    pub db_sha256: String,
    /// Blob count referenced by the DB.
    pub blob_count: i64,
    /// Every blob SHA-256 referenced by attachments.
    pub blob_sha256: Vec<String>,
    /// Backup kind.
    pub kind: String,
    /// RFC 3339 timestamp.
    pub created_at: String,
}

/// Default keep 7 daily, 4 weekly, 12 monthly.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RetentionPolicy {
    /// Daily backups to keep.
    pub daily: usize,
    /// Weekly backups to keep.
    pub weekly: usize,
    /// Monthly backups to keep.
    pub monthly: usize,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            daily: 7,
            weekly: 4,
            monthly: 12,
        }
    }
}

/// Copy the live database with SQLite's online backup API and write a manifest.
pub fn online_backup(
    conn: &Connection,
    dest_db: &Path,
    app_version: &str,
    schema_version: i64,
    kind: BackupKind,
    created_at: &str,
) -> Result<BackupManifest, StorageError> {
    if let Some(parent) = dest_db.parent() {
        std::fs::create_dir_all(parent).map_err(|e| StorageError::Engine(e.to_string()))?;
    }
    let tmp = dest_db.with_extension("sqlite.tmp");
    conn.backup(rusqlite::MAIN_DB, &tmp, None::<fn(rusqlite::backup::Progress)>)
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    std::fs::rename(&tmp, dest_db).map_err(|e| StorageError::Engine(e.to_string()))?;
    let bytes = std::fs::read(dest_db).map_err(|e| StorageError::Engine(e.to_string()))?;
    let db_sha256 = hex::encode(Sha256::digest(&bytes));
    let blob_sha256 = list_blob_hashes(conn)?;
    let manifest = BackupManifest {
        app_version: app_version.into(),
        schema_version,
        db_sha256,
        blob_count: blob_sha256.len() as i64,
        blob_sha256,
        kind: kind.as_str().into(),
        created_at: created_at.into(),
    };
    let manifest_path = dest_db.with_extension("manifest.json");
    let json = serde_json::to_vec_pretty(&manifest).map_err(|e| StorageError::Engine(e.to_string()))?;
    std::fs::write(&manifest_path, json).map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(manifest)
}

fn list_blob_hashes(conn: &Connection) -> Result<Vec<String>, StorageError> {
    let exists: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'attachments'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if exists == 0 {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare("SELECT DISTINCT blob_sha256 FROM attachments WHERE deleted_at IS NULL ORDER BY blob_sha256")
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| StorageError::Engine(e.to_string()))?);
    }
    Ok(out)
}

/// Delete backups beyond policy. Never deletes the newest backup.
pub fn apply_retention(backups_dir: &Path, policy: &RetentionPolicy) -> Result<Vec<PathBuf>, StorageError> {
    let mut entries: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    if !backups_dir.exists() {
        return Ok(Vec::new());
    }
    for entry in std::fs::read_dir(backups_dir).map_err(|e| StorageError::Engine(e.to_string()))? {
        let entry = entry.map_err(|e| StorageError::Engine(e.to_string()))?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("sqlite") {
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            entries.push((modified, path));
        }
    }
    entries.sort_by_key(|b| std::cmp::Reverse(b.0));
    let keep = policy.daily + policy.weekly + policy.monthly;
    let mut removed = Vec::new();
    for (_, path) in entries.into_iter().skip(keep.max(1)) {
        let manifest = path.with_extension("manifest.json");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&manifest);
        removed.push(path);
    }
    Ok(removed)
}

/// Full JSON export of user tables.
pub fn export_json(conn: &Connection, dest: &Path) -> Result<(), StorageError> {
    let tables = user_tables(conn)?;
    let mut root = serde_json::Map::new();
    for table in tables {
        root.insert(table.clone(), serde_json::Value::Array(table_rows(conn, &table)?));
    }
    let json = serde_json::to_vec_pretty(&root).map_err(|e| StorageError::Engine(e.to_string()))?;
    std::fs::write(dest, json).map_err(|e| StorageError::Engine(e.to_string()))
}

/// Per-table CSV export into `dest_dir`.
pub fn export_csv_tables(conn: &Connection, dest_dir: &Path) -> Result<Vec<PathBuf>, StorageError> {
    std::fs::create_dir_all(dest_dir).map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut written = Vec::new();
    for table in user_tables(conn)? {
        let rows = table_rows(conn, &table)?;
        let path = dest_dir.join(format!("{table}.csv"));
        let mut csv = String::new();
        if let Some(first) = rows.first().and_then(|v| v.as_object()) {
            let headers: Vec<_> = first.keys().cloned().collect();
            csv.push_str(&headers.join(","));
            csv.push('\n');
            for row in &rows {
                let obj = row.as_object().cloned().unwrap_or_default();
                let line: Vec<String> = headers
                    .iter()
                    .map(|h| csv_escape(&obj.get(h).cloned().unwrap_or(serde_json::Value::Null)))
                    .collect();
                csv.push_str(&line.join(","));
                csv.push('\n');
            }
        }
        std::fs::write(&path, csv).map_err(|e| StorageError::Engine(e.to_string()))?;
        written.push(path);
    }
    Ok(written)
}

/// Raw SQL dump of schema and rows.
pub fn export_sql_dump(conn: &Connection, dest: &Path) -> Result<(), StorageError> {
    let mut dump = String::from("BEGIN;\n");
    let mut stmt = conn
        .prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY name")
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    for row in rows {
        dump.push_str(&row.map_err(|e| StorageError::Engine(e.to_string()))?);
        dump.push_str(";\n");
    }
    for table in user_tables(conn)? {
        let values = table_rows(conn, &table)?;
        for row in values {
            let obj = row.as_object().cloned().unwrap_or_default();
            let cols: Vec<_> = obj.keys().cloned().collect();
            let vals: Vec<String> = cols
                .iter()
                .map(|c| sql_literal(&obj.get(c).cloned().unwrap_or(serde_json::Value::Null)))
                .collect();
            dump.push_str(&format!(
                "INSERT INTO {table} ({}) VALUES ({});\n",
                cols.join(", "),
                vals.join(", ")
            ));
        }
    }
    dump.push_str("COMMIT;\n");
    std::fs::write(dest, dump).map_err(|e| StorageError::Engine(e.to_string()))
}

fn user_tables(conn: &Connection) -> Result<Vec<String>, StorageError> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| StorageError::Engine(e.to_string()))?);
    }
    Ok(out)
}

fn table_rows(conn: &Connection, table: &str) -> Result<Vec<serde_json::Value>, StorageError> {
    let mut stmt = conn
        .prepare(&format!("SELECT * FROM {table}"))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
    let mut rows = stmt.query([]).map_err(|e| StorageError::Engine(e.to_string()))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| StorageError::Engine(e.to_string()))? {
        let mut obj = serde_json::Map::new();
        for (i, name) in names.iter().enumerate() {
            let value: rusqlite::types::Value = row.get(i).map_err(|e| StorageError::Engine(e.to_string()))?;
            obj.insert(name.clone(), sql_to_json(value));
        }
        out.push(serde_json::Value::Object(obj));
    }
    Ok(out)
}

fn sql_to_json(value: rusqlite::types::Value) -> serde_json::Value {
    match value {
        rusqlite::types::Value::Null => serde_json::Value::Null,
        rusqlite::types::Value::Integer(i) => serde_json::json!(i),
        rusqlite::types::Value::Real(f) => serde_json::json!(f),
        rusqlite::types::Value::Text(t) => serde_json::json!(t),
        rusqlite::types::Value::Blob(b) => serde_json::json!(hex::encode(b)),
    }
}

fn csv_escape(value: &serde_json::Value) -> String {
    let text = match value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    if text.contains(',') || text.contains('"') || text.contains('\n') {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

fn sql_literal(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => "NULL".into(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => format!("'{}'", s.replace('\'', "''")),
        other => format!("'{}'", other.to_string().replace('\'', "''")),
    }
}
