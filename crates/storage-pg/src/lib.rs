//! PostgreSQL backend: sqlx pool, migrations, RLS session wrapper, and Store.

use ca_storage_core::{BackendHealth, BackendKind, EntityRow, StorageError, Store, TenantSession, table_checksum};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::pool::PoolConnection;
use sqlx::postgres::{PgPoolOptions, PgRow};
use sqlx::{PgPool, Postgres, Row};
use std::time::Duration;

/// PostgreSQL store.
pub struct PgStore {
    held: Option<PoolConnection<Postgres>>,
    pool: PgPool,
    session: TenantSession,
    runtime: tokio::runtime::Runtime,
}

impl Drop for PgStore {
    fn drop(&mut self) {
        if let Some(conn) = self.held.take() {
            self.block_on(async move {
                drop(conn);
            });
        }
        let pool = self.pool.clone();
        self.block_on(async move {
            pool.close().await;
        });
    }
}

impl PgStore {
    /// Connect with pooling, statement timeout, and optional TLS.
    pub fn connect(url: &str) -> Result<Self, StorageError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        let pool = runtime
            .block_on(async {
                PgPoolOptions::new()
                    .max_connections(8)
                    .acquire_timeout(Duration::from_secs(10))
                    .after_connect(|conn, _| {
                        Box::pin(async move {
                            sqlx::query("SET statement_timeout = '15s'").execute(&mut *conn).await?;
                            Ok(())
                        })
                    })
                    .connect(url)
                    .await
            })
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        Ok(Self {
            runtime,
            pool,
            session: TenantSession::default(),
            held: None,
        })
    }

    /// Shared pool.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    fn block_on<F: std::future::Future>(&self, fut: F) -> F::Output {
        match tokio::runtime::Handle::try_current() {
            Ok(handle) => tokio::task::block_in_place(|| handle.block_on(fut)),
            Err(_) => self.runtime.block_on(fut),
        }
    }

    fn take_conn(&mut self) -> Result<PoolConnection<Postgres>, StorageError> {
        self.held
            .take()
            .ok_or_else(|| StorageError::Invalid("tenant transaction required".into()))
    }
}

impl Store for PgStore {
    fn kind(&self) -> BackendKind {
        BackendKind::Postgres
    }

    fn migrate(&mut self) -> Result<i64, StorageError> {
        let pool = self.pool.clone();
        self.block_on(migrate_pool(&pool))
    }

    fn health(&mut self) -> Result<BackendHealth, StorageError> {
        let pool = self.pool.clone();
        self.block_on(async move {
            sqlx::query("SELECT 1")
                .execute(&pool)
                .await
                .map_err(|e| StorageError::Engine(e.to_string()))?;
            let version: i64 = sqlx::query_scalar("SELECT coalesce(max(version), 0) FROM schema_migrations")
                .fetch_one(&pool)
                .await
                .unwrap_or(0);
            Ok(BackendHealth {
                reachable: true,
                schema_version: version,
                backend: BackendKind::Postgres,
            })
        })
    }

    fn begin_tenant(&mut self, session: &TenantSession) -> Result<(), StorageError> {
        if self.held.is_some() {
            self.rollback()?;
        }
        self.session = session.clone();
        let pool = self.pool.clone();
        let session = session.clone();
        let mut conn = self
            .runtime
            .block_on(pool.acquire())
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        self.block_on(async {
            sqlx::query("BEGIN")
                .execute(&mut *conn)
                .await
                .map_err(|e| StorageError::Engine(e.to_string()))?;
            for (key, value) in [
                ("app.company_id", session.company_id.as_str()),
                ("app.user_id", session.user_id.as_str()),
                ("app.role", session.role.as_str()),
                ("app.branch_scope", session.branch_scope.as_str()),
            ] {
                sqlx::query("SELECT set_config($1, $2, true)")
                    .bind(key)
                    .bind(value)
                    .execute(&mut *conn)
                    .await
                    .map_err(|e| StorageError::Engine(e.to_string()))?;
            }
            Ok::<(), StorageError>(())
        })?;
        self.held = Some(conn);
        Ok(())
    }

    fn commit(&mut self) -> Result<(), StorageError> {
        if let Some(mut conn) = self.held.take() {
            self.block_on(async {
                sqlx::query("COMMIT")
                    .execute(&mut *conn)
                    .await
                    .map_err(|e| StorageError::Engine(e.to_string()))?;
                drop(conn);
                Ok(())
            })?;
        }
        Ok(())
    }

    fn rollback(&mut self) -> Result<(), StorageError> {
        if let Some(mut conn) = self.held.take() {
            self.block_on(async {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                drop(conn);
            });
        }
        Ok(())
    }

    fn list_table(&mut self, table: &str, limit: i64, offset: i64) -> Result<Vec<EntityRow>, StorageError> {
        let table = sanitize_table(table)?.to_string();
        let sql = if table_has_deleted_at(&table) {
            format!("SELECT to_jsonb(t)::text FROM {table} t WHERE deleted_at IS NULL ORDER BY id LIMIT $1 OFFSET $2")
        } else {
            format!("SELECT to_jsonb(t)::text FROM {table} t ORDER BY 1 LIMIT $1 OFFSET $2")
        };
        let mut conn = self.take_conn()?;
        let result = self.block_on(async {
            let rows = sqlx::query(&sql)
                .bind(limit)
                .bind(offset)
                .fetch_all(&mut *conn)
                .await
                .map_err(|e| StorageError::Engine(e.to_string()))?;
            Ok(rows.iter().map(json_from_row).collect())
        });
        self.held = Some(conn);
        result
    }

    fn get_row(&mut self, table: &str, id: &str) -> Result<Option<EntityRow>, StorageError> {
        let table = sanitize_table(table)?.to_string();
        let id = id.to_string();
        let mut conn = self.take_conn()?;
        let result = self.block_on(async {
            let row = sqlx::query(&format!("SELECT to_jsonb(t)::text FROM {table} t WHERE id = $1::uuid"))
                .bind(&id)
                .fetch_optional(&mut *conn)
                .await
                .map_err(|e| StorageError::Engine(e.to_string()))?;
            Ok(row.map(|r| json_from_row(&r)))
        });
        self.held = Some(conn);
        result
    }

    fn insert_row(&mut self, table: &str, row: &EntityRow) -> Result<(), StorageError> {
        let table = sanitize_table(table)?.to_string();
        let payload = row.clone();
        let mut conn = self.take_conn()?;
        let result = self.block_on(async {
            sqlx::query(&format!(
                "INSERT INTO {table} SELECT * FROM jsonb_populate_record(NULL::{table}, $1::jsonb)"
            ))
            .bind(payload.to_string())
            .execute(&mut *conn)
            .await
            .map_err(|e| StorageError::Engine(e.to_string()))?;
            Ok(())
        });
        self.held = Some(conn);
        result
    }

    fn update_row(
        &mut self,
        table: &str,
        id: &str,
        expected_version: i64,
        patch: &EntityRow,
    ) -> Result<bool, StorageError> {
        let table = sanitize_table(table)?.to_string();
        let id = id.to_string();
        let patch = patch.clone();
        let mut conn = self.take_conn()?;
        let result = self.block_on(async {
            let current: Option<i64> =
                sqlx::query_scalar(&format!("SELECT row_version FROM {table} WHERE id = $1::uuid"))
                    .bind(&id)
                    .fetch_optional(&mut *conn)
                    .await
                    .map_err(|e| StorageError::Engine(e.to_string()))?;
            if current != Some(expected_version) {
                return Ok(false);
            }
            if let Some(map) = patch.as_object() {
                for (key, value) in map {
                    if matches!(key.as_str(), "id" | "company_id" | "row_version") {
                        continue;
                    }
                    if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                        continue;
                    }
                    sqlx::query(&format!("UPDATE {table} SET {key} = $1 WHERE id = $2::uuid"))
                        .bind(value_to_text(value))
                        .bind(&id)
                        .execute(&mut *conn)
                        .await
                        .map_err(|e| StorageError::Engine(e.to_string()))?;
                }
            }
            sqlx::query(&format!(
                "UPDATE {table} SET row_version = row_version + 1 WHERE id = $1::uuid"
            ))
            .bind(&id)
            .execute(&mut *conn)
            .await
            .map_err(|e| StorageError::Engine(e.to_string()))?;
            Ok(true)
        });
        self.held = Some(conn);
        result
    }

    fn soft_delete(&mut self, table: &str, id: &str) -> Result<bool, StorageError> {
        self.flag_deleted(table, id, true)
    }

    fn restore(&mut self, table: &str, id: &str) -> Result<bool, StorageError> {
        self.flag_deleted(table, id, false)
    }

    fn search(&mut self, query: &str, limit: i64) -> Result<Vec<EntityRow>, StorageError> {
        let query = query.to_string();
        let mut conn = self.take_conn()?;
        let result = self.block_on(async {
            let rows = sqlx::query(
                "SELECT to_jsonb(t)::text FROM search_documents t
                 WHERE tsv @@ plainto_tsquery('english', $1) OR title % $1
                 ORDER BY entity_table, entity_id LIMIT $2",
            )
            .bind(&query)
            .bind(limit)
            .fetch_all(&mut *conn)
            .await
            .map_err(|e| StorageError::Engine(e.to_string()))?;
            Ok(rows.iter().map(json_from_row).collect())
        });
        self.held = Some(conn);
        result
    }

    fn count_table(&mut self, table: &str) -> Result<i64, StorageError> {
        let table = sanitize_table(table)?.to_string();
        let pool = self.pool.clone();
        self.block_on(async move {
            sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
                .fetch_one(&pool)
                .await
                .map_err(|e| StorageError::Engine(e.to_string()))
        })
    }

    fn checksum_table(&mut self, table: &str) -> Result<String, StorageError> {
        let table = sanitize_table(table)?.to_string();
        let pool = self.pool.clone();
        self.block_on(async move {
            let rows = sqlx::query(&format!("SELECT to_jsonb(t)::text FROM {table} t"))
                .fetch_all(&pool)
                .await
                .map_err(|e| StorageError::Engine(e.to_string()))?;
            let values: Vec<Value> = rows.iter().map(json_from_row).collect();
            Ok(table_checksum(&values))
        })
    }

    fn checkpoint(&mut self) -> Result<(), StorageError> {
        Ok(())
    }
}

impl PgStore {
    fn flag_deleted(&mut self, table: &str, id: &str, delete: bool) -> Result<bool, StorageError> {
        let table = sanitize_table(table)?.to_string();
        let id = id.to_string();
        let mut conn = self.take_conn()?;
        let sql = if delete {
            format!(
                "UPDATE {table} SET deleted_at = now(), row_version = row_version + 1 WHERE id = $1::uuid AND deleted_at IS NULL"
            )
        } else {
            format!(
                "UPDATE {table} SET deleted_at = NULL, row_version = row_version + 1 WHERE id = $1::uuid AND deleted_at IS NOT NULL"
            )
        };
        let result = self.block_on(async {
            let result = sqlx::query(&sql)
                .bind(&id)
                .execute(&mut *conn)
                .await
                .map_err(|e| StorageError::Engine(e.to_string()))?;
            Ok(result.rows_affected() == 1)
        });
        self.held = Some(conn);
        result
    }
}

/// Apply numbered PostgreSQL migrations.
pub async fn migrate_pool(pool: &PgPool) -> Result<i64, StorageError> {
    sqlx::query("SELECT pg_advisory_lock(872341)")
        .execute(pool)
        .await
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version BIGINT PRIMARY KEY,
            name TEXT NOT NULL,
            checksum TEXT NOT NULL,
            applied_at TIMESTAMPTZ NOT NULL
        )",
    )
    .execute(pool)
    .await
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    for (version, name, sql) in migration_files() {
        let exists: Option<i64> = sqlx::query_scalar("SELECT version FROM schema_migrations WHERE version = $1")
            .bind(version)
            .fetch_optional(pool)
            .await
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        if exists.is_some() {
            continue;
        }
        sqlx::raw_sql(sql)
            .execute(pool)
            .await
            .map_err(|e| StorageError::Engine(format!("{name}: {e}")))?;
        let checksum = hex::encode(Sha256::digest(sql.as_bytes()));
        sqlx::query("INSERT INTO schema_migrations (version, name, checksum, applied_at) VALUES ($1, $2, $3, now())")
            .bind(version)
            .bind(name)
            .bind(checksum)
            .execute(pool)
            .await
            .map_err(|e| StorageError::Engine(e.to_string()))?;
    }
    let version = sqlx::query_scalar("SELECT coalesce(max(version), 0) FROM schema_migrations")
        .fetch_one(pool)
        .await
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    sqlx::query("SELECT pg_advisory_unlock(872341)")
        .execute(pool)
        .await
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(version)
}

fn migration_files() -> Vec<(i64, &'static str, &'static str)> {
    vec![
        (
            1,
            "0001_foundation.sql",
            include_str!("../../../migrations/pg/0001_foundation.sql"),
        ),
        (
            2,
            "0002_agent_foundation.sql",
            include_str!("../../../migrations/pg/0002_agent_foundation.sql"),
        ),
        (
            3,
            "0003_settings_and_backups.sql",
            include_str!("../../../migrations/pg/0003_settings_and_backups.sql"),
        ),
        (4, "0004_crm.sql", include_str!("../../../migrations/pg/0004_crm.sql")),
        (5, "0005_jobs.sql", include_str!("../../../migrations/pg/0005_jobs.sql")),
        (
            6,
            "0006_search_fts.sql",
            include_str!("../../../migrations/pg/0006_search_fts.sql"),
        ),
        (
            7,
            "0007_catalog_pricebooks.sql",
            include_str!("../../../migrations/pg/0007_catalog_pricebooks.sql"),
        ),
        (
            8,
            "0008_estimates.sql",
            include_str!("../../../migrations/pg/0008_estimates.sql"),
        ),
        (
            9,
            "0009_takeoff.sql",
            include_str!("../../../migrations/pg/0009_takeoff.sql"),
        ),
        (
            10,
            "0010_documents.sql",
            include_str!("../../../migrations/pg/0010_documents.sql"),
        ),
        (
            11,
            "0011_proposals_contracts.sql",
            include_str!("../../../migrations/pg/0011_proposals_contracts.sql"),
        ),
        (
            12,
            "0012_signatures.sql",
            include_str!("../../../migrations/pg/0012_signatures.sql"),
        ),
        (
            13,
            "0013_execution.sql",
            include_str!("../../../migrations/pg/0013_execution.sql"),
        ),
        (
            14,
            "0014_change_orders.sql",
            include_str!("../../../migrations/pg/0014_change_orders.sql"),
        ),
        (
            15,
            "0015_scheduling.sql",
            include_str!("../../../migrations/pg/0015_scheduling.sql"),
        ),
        (
            16,
            "0016_subcontractors.sql",
            include_str!("../../../migrations/pg/0016_subcontractors.sql"),
        ),
        (
            17,
            "0017_doc_markup.sql",
            include_str!("../../../migrations/pg/0017_doc_markup.sql"),
        ),
        (
            18,
            "0018_time_equipment.sql",
            include_str!("../../../migrations/pg/0018_time_equipment.sql"),
        ),
        (
            19,
            "0019_purchasing.sql",
            include_str!("../../../migrations/pg/0019_purchasing.sql"),
        ),
        (
            20,
            "0020_job_costing.sql",
            include_str!("../../../migrations/pg/0020_job_costing.sql"),
        ),
        (
            21,
            "0021_billing.sql",
            include_str!("../../../migrations/pg/0021_billing.sql"),
        ),
        (
            22,
            "0022_custom_metadata.sql",
            include_str!("../../../migrations/pg/0022_custom_metadata.sql"),
        ),
        (
            23,
            "0023_workflows_automations.sql",
            include_str!("../../../migrations/pg/0023_workflows_automations.sql"),
        ),
        (
            24,
            "0024_views_layouts.sql",
            include_str!("../../../migrations/pg/0024_views_layouts.sql"),
        ),
        (
            25,
            "0025_plugins_webhooks.sql",
            include_str!("../../../migrations/pg/0025_plugins_webhooks.sql"),
        ),
        (
            26,
            "0026_trade_packs.sql",
            include_str!("../../../migrations/pg/0026_trade_packs.sql"),
        ),
        (
            27,
            "0027_auth_rbac.sql",
            include_str!("../../../migrations/pg/0027_auth_rbac.sql"),
        ),
        (
            28,
            "0028_rls_fts.sql",
            include_str!("../../../migrations/pg/0028_rls_fts.sql"),
        ),
        (
            29,
            "0029_sync.sql",
            include_str!("../../../migrations/pg/0029_sync.sql"),
        ),
        (
            30,
            "0030_integrations.sql",
            include_str!("../../../migrations/pg/0030_integrations.sql"),
        ),
        (
            31,
            "0031_portals_comms.sql",
            include_str!("../../../migrations/pg/0031_portals_comms.sql"),
        ),
        (
            32,
            "0032_maintenance.sql",
            include_str!("../../../migrations/pg/0032_maintenance.sql"),
        ),
    ]
}

/// Grant the application role after migrations.
pub async fn grant_app_role(pool: &PgPool, app_role: &str) -> Result<(), StorageError> {
    let role = sanitize_table(app_role)?;
    let db: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(pool)
        .await
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let sql = format!(
        "GRANT CONNECT ON DATABASE {db} TO {role};
         GRANT USAGE ON SCHEMA public TO {role};
         GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO {role};
         GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO {role};
         REVOKE UPDATE, DELETE ON change_log FROM {role};
         REVOKE UPDATE, DELETE ON audit_events FROM {role};
         REVOKE UPDATE, DELETE ON agent_proposal_events FROM {role};
         REVOKE UPDATE, DELETE ON domain_events FROM {role};
         REVOKE UPDATE, DELETE ON agent_tool_calls FROM {role};
         REVOKE UPDATE, DELETE ON server_changes FROM {role};"
    );
    sqlx::raw_sql(&sql)
        .execute(pool)
        .await
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

fn json_from_row(row: &PgRow) -> Value {
    if let Ok(text) = row.try_get::<String, _>(0) {
        serde_json::from_str(&text).unwrap_or(Value::Null)
    } else if let Ok(text) = row.try_get::<serde_json::Value, _>(0) {
        text
    } else {
        Value::Null
    }
}

fn sanitize_table(table: &str) -> Result<&str, StorageError> {
    if !table.is_empty() && table.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Ok(table)
    } else {
        Err(StorageError::Invalid("invalid table".into()))
    }
}

fn table_has_deleted_at(table: &str) -> bool {
    !matches!(
        table,
        "app_meta"
            | "devices"
            | "schema_migrations"
            | "users"
            | "search_documents"
            | "role_permissions"
            | "field_permissions"
            | "record_scopes"
            | "user_company_memberships"
            | "login_attempts"
            | "refresh_tokens"
            | "access_tokens"
            | "mfa_secrets"
            | "mfa_recovery_codes"
            | "server_setup"
            | "audit_events"
            | "blobs"
            | "backup_catalog"
            | "catalog_shares"
            | "company_server_settings"
            | "agent_server_tokens"
            | "agent_hook_deliveries"
            | "oauth_resource_clients"
            | "local_login_settings"
            | "idempotency_keys"
            | "number_sequences"
            | "custom_field_index"
            | "meta_schema_state"
    )
}

fn value_to_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => flag.to_string(),
        other => other.to_string(),
    }
}
