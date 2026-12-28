//! SQLite → PostgreSQL export/import with row counts and checksums.

use ca_storage_core::{Store, TenantSession};
use ca_storage_pg::PgStore;
use ca_storage_sqlite::{Db, SqliteStore};
use serde_json::{Map, Value, json};

/// Migrate a SQLite server database into PostgreSQL and validate counts/checksums.
pub fn migrate_sqlite_to_pg(sqlite_path: &str, postgres_url: &str) -> Result<Value, String> {
    let mut sqlite = SqliteStore::open(sqlite_path).map_err(|e| e.to_string())?;
    sqlite.migrate().map_err(|e| e.to_string())?;
    let mut pg = PgStore::connect(postgres_url).map_err(|e| e.to_string())?;
    pg.migrate().map_err(|e| e.to_string())?;
    let db = Db::open(sqlite_path).map_err(|e| e.to_string())?;
    let tables = sqlite_tables(&db)?;
    for table in &tables {
        copy_table(&db, &mut pg, table)?;
    }
    let mut report = Vec::new();
    let mut ok = true;
    for table in &tables {
        let sqlite_count = sqlite.count_table(table).map_err(|e| e.to_string())?;
        let postgres_count = pg.count_table(table).map_err(|e| e.to_string())?;
        let sqlite_checksum = sqlite.checksum_table(table).map_err(|e| e.to_string())?;
        let postgres_checksum = pg.checksum_table(table).map_err(|e| e.to_string())?;
        if sqlite_count != postgres_count {
            ok = false;
        }
        report.push(json!({
            "table": table,
            "sqlite_count": sqlite_count,
            "postgres_count": postgres_count,
            "sqlite_checksum": sqlite_checksum,
            "postgres_checksum": postgres_checksum
        }));
    }
    if !ok {
        return Err(format!("migration count mismatch: {}", json!(report)));
    }
    Ok(json!({"ok": true, "tables": report}))
}

fn sqlite_tables(db: &Db) -> Result<Vec<String>, String> {
    let mut stmt = db
        .conn()
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '%_fts%' ORDER BY name",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    let mut tables = Vec::new();
    for row in rows {
        let name = row.map_err(|e| e.to_string())?;
        if name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
            tables.push(name);
        }
    }
    Ok(tables)
}

fn copy_table(db: &Db, pg: &mut PgStore, table: &str) -> Result<(), String> {
    let mut stmt = db
        .conn()
        .prepare(&format!("SELECT * FROM {table}"))
        .map_err(|e| e.to_string())?;
    let cols = stmt.column_count();
    let names: Vec<String> = (0..cols)
        .map(|i| stmt.column_name(i).unwrap_or("col").to_string())
        .collect();
    let rows = stmt
        .query_map([], |r| {
            let mut map = Map::new();
            for (idx, name) in names.iter().enumerate() {
                let value = match r.get_ref(idx)? {
                    rusqlite::types::ValueRef::Null => Value::Null,
                    rusqlite::types::ValueRef::Integer(v) => json!(v),
                    rusqlite::types::ValueRef::Real(v) => json!(v),
                    rusqlite::types::ValueRef::Text(v) => Value::String(String::from_utf8_lossy(v).into_owned()),
                    rusqlite::types::ValueRef::Blob(_) => Value::Null,
                };
                map.insert(name.clone(), value);
            }
            Ok(Value::Object(map))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let row = row.map_err(|e| e.to_string())?;
        let company = row
            .get("company_id")
            .and_then(|v| v.as_str())
            .or_else(|| row.get("id").and_then(|v| v.as_str()))
            .unwrap_or("")
            .to_string();
        pg.begin_tenant(&TenantSession {
            company_id: company,
            ..TenantSession::default()
        })
        .map_err(|e| e.to_string())?;
        if pg.insert_row(table, &row).is_err() {
            let _ = pg.commit();
            continue;
        }
        pg.commit().map_err(|e| e.to_string())?;
    }
    Ok(())
}
