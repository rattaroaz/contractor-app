//! Contractor App central server.

mod auth;
mod config;
mod error;
mod http;
mod mcp;
mod migrate;
mod pg_auth;
mod portal;
mod state;
mod sync;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use ca_storage_core::Store;
use ca_storage_pg::PgStore;
use ca_storage_sqlite::{Db, ServerLock, SqliteStore, migrate as sqlite_migrate, refuse_network_path_with_mock};
use tokio::sync::broadcast;

pub use config::{Cli, Command, Config};
pub use migrate::migrate_sqlite_to_pg;
pub use state::{AppState, Backend};

/// OpenAPI document.
pub fn openapi_doc() -> serde_json::Value {
    serde_json::json!({
        "openapi": "3.0.3",
        "info": {"title": "Contractor App Server", "version": env!("CARGO_PKG_VERSION")},
        "paths": {
            "/healthz": {"get": {"summary": "Process alive"}},
            "/readyz": {"get": {"summary": "Database reachable"}},
            "/version": {"get": {"summary": "Server, protocol, and schema versions"}},
            "/api/v1/auth/login": {"post": {"summary": "Login"}},
            "/api/v1/{entity}": {"get": {"summary": "List entities"}, "post": {"summary": "Create entity"}},
            "/mcp": {"post": {"summary": "MCP Streamable HTTP"}}
        }
    })
}

/// Start from CLI.
pub async fn run(cli: Cli) -> Result<(), String> {
    let config = Config::load(&cli)?;
    init_tracing(&config.log_level);
    match cli.command.clone().unwrap_or(Command::Serve) {
        Command::Serve => serve(config).await,
        Command::Bootstrap { email, password, name } => {
            let db = open_sqlite(&config)?;
            let id = auth::bootstrap_admin(&db, &email, &password, &name)?;
            seed_company_for_admin(&db, &id)?;
            println!("bootstrapped admin {id}");
            Ok(())
        }
        Command::VerifyAudit => {
            let db = open_sqlite(&config)?;
            let entries = auth::audit_chain(&db);
            if ca_security::verify_chain(&entries) {
                println!("audit hash chain ok ({} entries)", entries.len());
                Ok(())
            } else {
                Err("audit hash chain verification failed".into())
            }
        }
        Command::Backup => {
            let db = open_sqlite(&config)?;
            let dest = config
                .data_dir
                .join("backups")
                .join(format!("server-{}.sqlite", chrono::Utc::now().format("%Y%m%dT%H%M%SZ")));
            ca_storage_sqlite::online_backup(
                db.conn(),
                &dest,
                env!("CARGO_PKG_VERSION"),
                ca_storage_sqlite::schema_version(db.conn()).unwrap_or(0),
                ca_storage_sqlite::BackupKind::Scheduled,
                &chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            )
            .map_err(|e| e.to_string())?;
            apply_backup_retention(&config)?;
            println!("backup {}", dest.display());
            Ok(())
        }
        Command::MigrateToPg { postgres_url } => {
            let report = migrate_sqlite_to_pg(&config.database, &postgres_url)?;
            println!("{report}");
            Ok(())
        }
        Command::ImportBackup { backup } => {
            let db = open_sqlite(&config)?;
            let source = ca_storage_sqlite::Db::open(&backup).map_err(|e| e.to_string())?;
            let company: String = source
                .conn()
                .query_row("SELECT id FROM companies LIMIT 1", [], |r| r.get(0))
                .map_err(|e| e.to_string())?;
            let rows = ca_sync_client::export_company_rows(source.conn(), &company)?;
            let imported = ca_sync_client::import_rows(db.conn(), &rows)?;
            println!("imported {imported} rows from {backup}");
            Ok(())
        }
    }
}

async fn serve(config: Config) -> Result<(), String> {
    std::fs::create_dir_all(&config.data_dir).map_err(|e| e.to_string())?;
    if config.tls_cert.is_none() && !config.is_loopback() && !config.allow_plain_http_lan {
        return Err("plain HTTP is refused for non-loopback binds unless --allow-plain-http-lan is set".into());
    }
    let backend = {
        let config = config.clone();
        tokio::task::spawn_blocking(move || open_backend(&config))
            .await
            .map_err(|e| e.to_string())??
    };
    if let Backend::Sqlite { db, .. } = &backend
        && let Some(token) = auth::ensure_setup_token(db)?
    {
        tracing::info!(setup_token = %token, "one-time setup token");
    }
    let (tx, _) = broadcast::channel(64);
    let state = AppState {
        data_dir: config.data_dir.clone(),
        config: config.clone(),
        backend: std::sync::Mutex::new(backend),
        clock: ca_storage_core::SystemClock,
        events: tx,
    }
    .shared();
    spawn_workers(state.clone());
    let app = http::router(state.clone());
    let addr = config.listen;
    tracing::info!(%addr, backend = %config.backend, "ca-server listening");
    if let (Some(cert), Some(key)) = (config.tls_cert.clone(), config.tls_key.clone()) {
        let tls = axum_server::tls_rustls::RustlsConfig::from_pem_file(cert, key)
            .await
            .map_err(|e| e.to_string())?;
        axum_server::bind_rustls(addr, tls)
            .serve(app.into_make_service())
            .await
            .map_err(|e| e.to_string())?;
    } else {
        let listener = tokio::net::TcpListener::bind(addr).await.map_err(|e| e.to_string())?;
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal(state))
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn open_backend(config: &Config) -> Result<Backend, String> {
    if config.backend == "postgres" {
        let mut store = PgStore::connect(&config.database).map_err(|e| e.to_string())?;
        store.migrate().map_err(|e| e.to_string())?;
        Ok(Backend::Postgres { store })
    } else {
        refuse_network_path_with_mock(
            Path::new(&config.database),
            std::env::var("CA_MOCK_FSTYPE").ok().as_deref(),
        )
        .map_err(|e| e.to_string())?;
        let lock = ServerLock::acquire(Path::new(&config.database)).map_err(|e| e.to_string())?;
        let mut store = SqliteStore::open(&config.database).map_err(|e| e.to_string())?;
        store.migrate().map_err(|e| e.to_string())?;
        let db = Db::open(&config.database).map_err(|e| e.to_string())?;
        let snap = db.pragmas().map_err(|e| e.to_string())?;
        if snap.synchronous != 2 || snap.foreign_keys != 1 {
            return Err("SQLite server connection is missing WAL durability pragmas".into());
        }
        let readers = Box::new(ca_storage_sqlite::Engine::open(&config.database, 2).map_err(|e| e.to_string())?);
        restrict_secret_file(Path::new(&config.database))?;
        Ok(Backend::Sqlite {
            store,
            db,
            readers,
            _lock: lock,
        })
    }
}

fn open_sqlite(config: &Config) -> Result<Db, String> {
    let mut db = Db::open(&config.database).map_err(|e| e.to_string())?;
    sqlite_migrate(db.conn_mut(), Path::new(&config.database)).map_err(|e| e.to_string())?;
    restrict_secret_file(Path::new(&config.database))?;
    Ok(db)
}

fn restrict_secret_file(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if path.exists() {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        }
    }
    let _ = path;
    Ok(())
}

fn seed_company_for_admin(db: &Db, user_id: &str) -> Result<(), String> {
    let company_id = uuid::Uuid::now_v7().to_string();
    let device_id = uuid::Uuid::now_v7().to_string();
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    db.conn()
        .execute(
            "INSERT INTO devices (id, label, platform, created_at, last_seen_at) VALUES (?1, 'server', 'server', ?2, ?2)",
            rusqlite::params![device_id, now],
        )
        .ok();
    db.conn()
        .execute(
            "INSERT INTO companies (id, company_id, name, default_currency, time_zone, device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status)
             VALUES (?1, ?1, 'Server Company', 'USD', 'America/Phoenix', ?2, '0', 1, ?3, ?3, 'human', ?4, 'approved')",
            rusqlite::params![company_id, device_id, now, user_id],
        )
        .map_err(|e| e.to_string())?;
    for role_name in ca_security::role_names() {
        let role_id = uuid::Uuid::now_v7().to_string();
        db.conn()
            .execute(
                "INSERT INTO roles (id, company_id, name, is_system, device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status)
                 VALUES (?1, ?2, ?3, 1, ?4, '0', 1, ?5, ?5, 'system', ?6, 'approved')",
                rusqlite::params![role_id, company_id, role_name, device_id, now, user_id],
            )
            .map_err(|e| e.to_string())?;
        for key in ca_security::permissions_for_role(role_name) {
            db.conn()
                .execute(
                    "INSERT INTO role_permissions (role_id, permission_key) VALUES (?1, ?2)",
                    rusqlite::params![role_id, key],
                )
                .ok();
        }
        if *role_name == "Owner/Admin" {
            db.conn()
                .execute(
                    "INSERT INTO user_company_memberships (user_id, company_id, role_id, branch_scope) VALUES (?1, ?2, ?3, '')",
                    rusqlite::params![user_id, company_id, role_id],
                )
                .map_err(|e| e.to_string())?;
        }
        if matches!(*role_name, "Field Lead" | "Crew") {
            db.conn()
                .execute(
                    "INSERT INTO field_permissions (role_id, entity_api_name, field_api_name, access) VALUES (?1, 'jobs', 'margin_pct', 'hidden')",
                    rusqlite::params![role_id],
                )
                .ok();
            db.conn()
                .execute(
                    "INSERT INTO record_scopes (role_id, entity_api_name, scope_kind) VALUES (?1, 'jobs', 'assigned_jobs')",
                    rusqlite::params![role_id],
                )
                .ok();
        }
    }
    Ok(())
}

fn spawn_workers(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
        loop {
            interval.tick().await;
            if let Ok(mut backend) = state.backend.lock()
                && let Backend::Sqlite { db, readers, .. } = &mut *backend
            {
                let _ = readers.with_reader(|conn| {
                    conn.query_row("SELECT 1", [], |r| r.get::<_, i64>(0))
                        .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
                });
                deliver_webhooks(db);
                tick_automations(db);
                let _ = state.events.send("{\"type\":\"tick\"}".into());
            }
        }
    });
}

async fn shutdown_signal(state: Arc<AppState>) {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down");
    if let Ok(mut backend) = state.backend.lock()
        && let Backend::Sqlite { store, .. } = &mut *backend
    {
        let _ = store.checkpoint();
    }
}

fn apply_backup_retention(config: &Config) -> Result<(), String> {
    let dir = config.data_dir.join("backups");
    if !dir.exists() {
        return Ok(());
    }
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("sqlite"))
        .collect();
    files.sort();
    let keep = config.backup_retain_daily as usize;
    if files.len() > keep {
        for path in files.iter().take(files.len() - keep) {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}

fn init_tracing(level: &str) {
    let filter =
        tracing_subscriber::EnvFilter::try_new(level).unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}

/// Bind address helper for tests.
pub fn default_listen() -> SocketAddr {
    "127.0.0.1:8742".parse().unwrap()
}

fn deliver_webhooks(db: &Db) {
    let queued: Vec<(String, String, String, String, i64)> = db
        .conn()
        .prepare(
            "SELECT d.id, s.url, d.payload_json, ifnull(s.secret_ref, ''), d.attempts
             FROM webhook_deliveries d
             JOIN webhook_subscriptions s ON s.id = d.subscription_id
             WHERE d.status IN ('queued', 'retry') AND s.is_active = 1 LIMIT 20",
        )
        .ok()
        .and_then(|mut stmt| {
            stmt.query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
            })
            .ok()
            .map(|rows| rows.filter_map(Result::ok).collect())
        })
        .unwrap_or_default();
    for (id, url, payload, secret, attempts) in queued {
        if !hook_url_allowed(&url) {
            let _ = db.conn().execute(
                "UPDATE webhook_deliveries SET status = 'failed', last_error = 'ssrf blocked', attempts = attempts + 1 WHERE id = ?1",
                [&id],
            );
            continue;
        }
        let signature = ca_plugin_host::hmac_sha256_hex(secret.as_bytes(), payload.as_bytes());
        let delivered = ureq_post_signed(&url, &payload, &signature);
        let status = if delivered {
            "delivered"
        } else if attempts + 1 >= 8 {
            "failed"
        } else {
            "retry"
        };
        let _ = db.conn().execute(
            "UPDATE webhook_deliveries SET status = ?1, attempts = attempts + 1, signature = ?2 WHERE id = ?3",
            rusqlite::params![status, signature, id],
        );
        if status == "failed" {
            let _ = db.conn().execute(
                "UPDATE webhook_subscriptions SET is_active = 0 WHERE id = (SELECT subscription_id FROM webhook_deliveries WHERE id = ?1)",
                [&id],
            );
        }
    }
}

fn tick_automations(db: &mut Db) {
    let Ok(Some((company, user))) = ca_storage_sqlite::first_company_and_user(db.conn()) else {
        return;
    };
    let Ok(device) = ca_storage_sqlite::install_device_id(db.conn()) else {
        return;
    };
    let Ok(company_id) = ca_core_domain::CompanyId::parse(&company) else {
        return;
    };
    let Ok(actor_id) = ca_core_domain::ActorId::parse(&user) else {
        return;
    };
    let Ok(device_id) = ca_core_domain::DeviceId::parse(&device) else {
        return;
    };
    let actor = ca_core_domain::ActorContext {
        actor_type: ca_core_domain::ActorType::System,
        actor_id,
        company_id,
        device_id,
        scopes: ca_core_domain::ScopeSet {
            allow: vec!["*".into()],
            deny: Vec::new(),
        },
        limits: ca_core_domain::ActorLimits::default(),
        dry_run: false,
        idempotency_key: None,
        request_id: "server-scheduler".into(),
    };
    let clock = ca_storage_core::SystemClock;
    let mut engine = ca_app_commands::AppEngine { db, clock: &clock };
    let as_of = chrono::Utc::now().date_naive().to_string();
    let _ = ca_app_commands::CommandBus::new().execute(
        &mut engine,
        &actor,
        "automation.tick",
        &serde_json::json!({"as_of": as_of}),
    );
}

fn hook_url_allowed(url: &str) -> bool {
    if url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost") || url.starts_with("https://") {
        let lowered = url.to_ascii_lowercase();
        if lowered.contains("://10.")
            || lowered.contains("://192.168.")
            || lowered.contains("://169.254.")
            || lowered.contains("://172.16.")
        {
            return url.starts_with("https://");
        }
        return true;
    }
    false
}

fn ureq_post_signed(url: &str, payload: &str, signature: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let Ok(mut stream) = std::net::TcpStream::connect(host) else {
        return false;
    };
    let request = format!(
        "POST /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nX-CA-Signature: {signature}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    if std::io::Write::write_all(&mut stream, request.as_bytes()).is_err() {
        return false;
    }
    let mut buf = String::new();
    std::io::Read::read_to_string(&mut stream, &mut buf).is_ok() && (buf.contains("200") || buf.contains("204"))
}
