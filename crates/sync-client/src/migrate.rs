//! Standalone to server migration helpers.

use std::collections::BTreeMap;

use ca_storage_core::table_checksum;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::apply::snapshot_tables;

/// One migration upload plan.
#[derive(Clone, Debug)]
pub struct MigrationPlan {
    /// Tables in dependency order.
    pub tables: Vec<String>,
    /// Per-table row counts.
    pub counts: BTreeMap<String, i64>,
}

/// Parent tables first.
pub fn dependency_order(tables: &[String]) -> Vec<String> {
    let preferred = [
        "companies",
        "branches",
        "devices",
        "local_users",
        "users",
        "roles",
        "accounts",
        "contacts",
        "sites",
        "jobs",
        "estimates",
        "invoices",
        "agent_principals",
        "agent_scopes",
        "agent_limits",
        "agent_proposals",
        "agent_proposal_events",
        "domain_events",
        "change_log",
    ];
    let mut ordered = Vec::new();
    for name in preferred {
        if tables.iter().any(|table| table == name) {
            ordered.push(name.to_string());
        }
    }
    for table in tables {
        if !ordered.iter().any(|name| name == table) {
            ordered.push(table.clone());
        }
    }
    ordered
}

/// Export every row of every synced table, including tombstones.
pub fn export_company_rows(conn: &Connection, company_id: &str) -> Result<BTreeMap<String, Vec<Value>>, String> {
    let tables = dependency_order(&snapshot_tables(conn)?);
    let mut out = BTreeMap::new();
    for table in tables {
        if !has_column(conn, &table, "id")? {
            continue;
        }
        let sql = if has_column(conn, &table, "company_id")? {
            format!("SELECT * FROM {table} WHERE company_id = ?1 ORDER BY id")
        } else {
            format!("SELECT * FROM {table} ORDER BY id")
        };
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
        let mut rows = Vec::new();
        let mut query = if has_column(conn, &table, "company_id")? {
            stmt.query([company_id]).map_err(|e| e.to_string())?
        } else {
            stmt.query([]).map_err(|e| e.to_string())?
        };
        while let Some(row) = query.next().map_err(|e| e.to_string())? {
            let mut map = serde_json::Map::new();
            for (i, name) in names.iter().enumerate() {
                let value = match row.get_ref(i).map_err(|e| e.to_string())? {
                    rusqlite::types::ValueRef::Null => Value::Null,
                    rusqlite::types::ValueRef::Integer(v) => Value::from(v),
                    rusqlite::types::ValueRef::Real(v) => Value::from(v),
                    rusqlite::types::ValueRef::Text(v) => Value::String(String::from_utf8_lossy(v).into_owned()),
                    rusqlite::types::ValueRef::Blob(v) => Value::String(hex::encode(v)),
                };
                map.insert(name.clone(), value);
            }
            rows.push(Value::Object(map));
        }
        out.insert(table, rows);
    }
    Ok(out)
}

/// Import exported rows, preserving ids.
pub fn import_rows(conn: &Connection, tables: &BTreeMap<String, Vec<Value>>) -> Result<i64, String> {
    conn.execute_batch("PRAGMA defer_foreign_keys = ON;")
        .map_err(|e| e.to_string())?;
    let mut imported = 0i64;
    for (table, rows) in tables {
        for row in rows {
            insert_json(conn, table, row)?;
            imported += 1;
        }
    }
    Ok(imported)
}

/// Per-table counts and checksums.
pub fn checksum_tables(conn: &Connection, company_id: &str) -> Result<Value, String> {
    let exported = export_company_rows(conn, company_id)?;
    let mut report = serde_json::Map::new();
    for (table, rows) in exported {
        report.insert(
            table,
            json!({
                "count": rows.len(),
                "checksum": table_checksum(&rows)
            }),
        );
    }
    Ok(Value::Object(report))
}

fn insert_json(conn: &Connection, table: &str, row: &Value) -> Result<(), String> {
    let Some(map) = row.as_object() else {
        return Ok(());
    };
    let columns: Vec<String> = map.keys().cloned().collect();
    let placeholders = (1..=columns.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "INSERT OR IGNORE INTO {table} ({}) VALUES ({placeholders})",
        columns.join(", ")
    );
    let values: Vec<Box<dyn rusqlite::types::ToSql>> = columns
        .iter()
        .map(|column| match &map[column] {
            Value::Null => Box::new(rusqlite::types::Null) as Box<dyn rusqlite::types::ToSql>,
            Value::Bool(flag) => Box::new(if *flag { 1 } else { 0 }),
            Value::Number(number) => {
                if let Some(int) = number.as_i64() {
                    Box::new(int) as Box<dyn rusqlite::types::ToSql>
                } else {
                    Box::new(number.as_f64().unwrap_or(0.0))
                }
            }
            Value::String(text) => Box::new(text.clone()),
            other => Box::new(other.to_string()),
        })
        .collect();
    let refs: Vec<&dyn rusqlite::types::ToSql> = values.iter().map(|v| v.as_ref()).collect();
    conn.execute(&sql, refs.as_slice()).map_err(|e| e.to_string())?;
    Ok(())
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| e.to_string())?;
    let names: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    Ok(names.iter().any(|name| name == column))
}
