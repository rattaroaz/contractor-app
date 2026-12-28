use std::path::{Path, PathBuf};

use ca_storage_core::StorageError;
use rusqlite::Connection;
use sha2::{Digest, Sha256};

use crate::{
    MIGRATION_0001, MIGRATION_0002, MIGRATION_0003, MIGRATION_0004, MIGRATION_0005, MIGRATION_0006, MIGRATION_0007,
    MIGRATION_0008, MIGRATION_0009, MIGRATION_0010, MIGRATION_0011, MIGRATION_0012, MIGRATION_0013, MIGRATION_0014,
    MIGRATION_0015, MIGRATION_0016, MIGRATION_0017, MIGRATION_0018, MIGRATION_0019, MIGRATION_0020, MIGRATION_0021,
    MIGRATION_0022, MIGRATION_0023, MIGRATION_0024, MIGRATION_0025, MIGRATION_0026, MIGRATION_0027, MIGRATION_0028,
    MIGRATION_0029, MIGRATION_0030, MIGRATION_0031,
};

/// One forward-only migration.
#[derive(Clone, Debug)]
pub struct Migration {
    /// Numeric version.
    pub version: i64,
    /// File name.
    pub name: &'static str,
    /// SQL body.
    pub sql: &'static str,
}

/// Built-in migrations.
pub fn migration_files() -> Vec<Migration> {
    vec![
        Migration {
            version: 1,
            name: "0001_foundation.sql",
            sql: MIGRATION_0001,
        },
        Migration {
            version: 2,
            name: "0002_agent_foundation.sql",
            sql: MIGRATION_0002,
        },
        Migration {
            version: 3,
            name: "0003_settings_and_backups.sql",
            sql: MIGRATION_0003,
        },
        Migration {
            version: 4,
            name: "0004_crm.sql",
            sql: MIGRATION_0004,
        },
        Migration {
            version: 5,
            name: "0005_jobs.sql",
            sql: MIGRATION_0005,
        },
        Migration {
            version: 6,
            name: "0006_search_fts.sql",
            sql: MIGRATION_0006,
        },
        Migration {
            version: 7,
            name: "0007_catalog_pricebooks.sql",
            sql: MIGRATION_0007,
        },
        Migration {
            version: 8,
            name: "0008_estimates.sql",
            sql: MIGRATION_0008,
        },
        Migration {
            version: 9,
            name: "0009_takeoff.sql",
            sql: MIGRATION_0009,
        },
        Migration {
            version: 10,
            name: "0010_documents.sql",
            sql: MIGRATION_0010,
        },
        Migration {
            version: 11,
            name: "0011_proposals_contracts.sql",
            sql: MIGRATION_0011,
        },
        Migration {
            version: 12,
            name: "0012_signatures.sql",
            sql: MIGRATION_0012,
        },
        Migration {
            version: 13,
            name: "0013_execution.sql",
            sql: MIGRATION_0013,
        },
        Migration {
            version: 14,
            name: "0014_change_orders.sql",
            sql: MIGRATION_0014,
        },
        Migration {
            version: 15,
            name: "0015_scheduling.sql",
            sql: MIGRATION_0015,
        },
        Migration {
            version: 16,
            name: "0016_subcontractors.sql",
            sql: MIGRATION_0016,
        },
        Migration {
            version: 17,
            name: "0017_doc_markup.sql",
            sql: MIGRATION_0017,
        },
        Migration {
            version: 18,
            name: "0018_time_equipment.sql",
            sql: MIGRATION_0018,
        },
        Migration {
            version: 19,
            name: "0019_purchasing.sql",
            sql: MIGRATION_0019,
        },
        Migration {
            version: 20,
            name: "0020_job_costing.sql",
            sql: MIGRATION_0020,
        },
        Migration {
            version: 21,
            name: "0021_billing.sql",
            sql: MIGRATION_0021,
        },
        Migration {
            version: 22,
            name: "0022_custom_metadata.sql",
            sql: MIGRATION_0022,
        },
        Migration {
            version: 23,
            name: "0023_workflows_automations.sql",
            sql: MIGRATION_0023,
        },
        Migration {
            version: 24,
            name: "0024_views_layouts.sql",
            sql: MIGRATION_0024,
        },
        Migration {
            version: 25,
            name: "0025_plugins_webhooks.sql",
            sql: MIGRATION_0025,
        },
        Migration {
            version: 26,
            name: "0026_trade_packs.sql",
            sql: MIGRATION_0026,
        },
        Migration {
            version: 27,
            name: "0027_auth_rbac.sql",
            sql: MIGRATION_0027,
        },
        Migration {
            version: 28,
            name: "0028_sync.sql",
            sql: MIGRATION_0028,
        },
        Migration {
            version: 29,
            name: "0029_integrations.sql",
            sql: MIGRATION_0029,
        },
        Migration {
            version: 30,
            name: "0030_portals_comms.sql",
            sql: MIGRATION_0030,
        },
        Migration {
            version: 31,
            name: "0031_maintenance.sql",
            sql: MIGRATION_0031,
        },
    ]
}

/// Highest applied schema version, or 0.
pub fn schema_version(conn: &Connection) -> Result<i64, StorageError> {
    conn.query_row("SELECT coalesce(max(version), 0) FROM schema_migrations", [], |r| {
        r.get(0)
    })
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Highest schema this binary can open.
pub fn max_supported_schema() -> i64 {
    migration_files().last().map(|m| m.version).unwrap_or(0)
}

/// Refuse a database written by a newer app.
pub fn refuse_newer_schema(conn: &Connection) -> Result<(), StorageError> {
    let current = schema_version(conn).unwrap_or(0);
    let supported = max_supported_schema();
    if current > supported {
        return Err(StorageError::Engine(format!(
            "This database uses schema {current}, but this app only supports schema {supported}. Upgrade Contractor App to open it. The database was not changed."
        )));
    }
    Ok(())
}

fn checksum(sql: &str) -> String {
    hex::encode(Sha256::digest(sql.as_bytes()))
}

/// Apply pending migrations. Copies the DB file to `<path>.pre-migrate.bak` first when the file exists.
pub fn migrate(conn: &mut Connection, db_path: &Path) -> Result<Option<PathBuf>, StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            checksum TEXT NOT NULL,
            applied_at TEXT NOT NULL
        );",
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    refuse_newer_schema(conn)?;

    let pending = migration_files().iter().any(|migration| {
        conn.query_row(
            "SELECT 1 FROM schema_migrations WHERE version = ?1",
            [migration.version],
            |_| Ok(()),
        )
        .optional_row()
        .ok()
        .flatten()
        .is_none()
    });
    let backup = if pending {
        backup_before_migrate(conn, db_path)?
    } else {
        None
    };

    for migration in migration_files() {
        let sum = checksum(migration.sql);
        let existing: Option<String> = conn
            .query_row(
                "SELECT checksum FROM schema_migrations WHERE version = ?1",
                [migration.version],
                |r| r.get(0),
            )
            .optional_row()?;
        if let Some(applied) = existing {
            if applied != sum {
                return Err(StorageError::Engine(format!(
                    "checksum mismatch for applied migration {}",
                    migration.name
                )));
            }
            continue;
        }
        let tx = conn.transaction().map_err(|e| StorageError::Engine(e.to_string()))?;
        tx.execute_batch(migration.sql)
            .map_err(|e| StorageError::Engine(format!("{}: {e}", migration.name)))?;
        let applied_at = chrono_now();
        tx.execute(
            "INSERT INTO schema_migrations (version, name, checksum, applied_at) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![migration.version, migration.name, sum, applied_at],
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
        tx.commit().map_err(|e| StorageError::Engine(e.to_string()))?;
    }
    Ok(backup)
}

fn backup_before_migrate(conn: &Connection, db_path: &Path) -> Result<Option<PathBuf>, StorageError> {
    if !db_path.exists() {
        return Ok(None);
    }
    let meta = std::fs::metadata(db_path).map_err(|e| StorageError::Engine(e.to_string()))?;
    if meta.len() == 0 {
        return Ok(None);
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let backup = PathBuf::from(format!("{}.pre-migrate.{stamp}.bak", db_path.display()));
    conn.backup(rusqlite::MAIN_DB, &backup, None::<fn(rusqlite::backup::Progress)>)
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(Some(backup))
}

fn chrono_now() -> String {
    // Migration bookkeeping timestamp; not used for HLC.
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{ms}")
}

trait OptionalRow<T> {
    fn optional_row(self) -> Result<Option<T>, StorageError>;
}

impl<T> OptionalRow<T> for Result<T, rusqlite::Error> {
    fn optional_row(self) -> Result<Option<T>, StorageError> {
        match self {
            Ok(v) => Ok(Some(v)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(StorageError::Engine(e.to_string())),
        }
    }
}
