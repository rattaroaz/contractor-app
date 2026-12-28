//! Startup, database, backups, and MCP host. UI modules call into this layer.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use ca_app_commands::{AppEngine, CommandBus, QueryBus, approve_proposal, reject_proposal};
use ca_core_domain::{ActorContext, ActorId, CompanyId, DeviceId, IdGen, SystemIdGen, UserId};
use ca_files::BlobStore;
use ca_storage_core::{Clock, Hlc, SystemClock};
use ca_storage_sqlite::{
    BackupKind, Db, RetentionPolicy, apply_retention, checkpoint_passive, checkpoint_truncate, company_count,
    export_csv_tables, export_json, export_sql_dump, integrity_check, migrate, online_backup, persist_install_meta,
    quick_check, schema_version,
};
use serde_json::{Value, json};

use crate::logging;
use crate::paths::AppPaths;
use crate::settings::Settings;

/// Opened runtime.
pub struct Runtime {
    /// Paths.
    pub paths: AppPaths,
    /// Database.
    pub db: Db,
    /// Clock.
    pub clock: SystemClock,
    /// Human actor after first-run.
    pub actor: Option<ActorContext>,
    /// Settings.
    pub settings: Settings,
    /// Unclean shutdown detected.
    pub unclean: bool,
    /// Last integrity message.
    pub health: String,
    /// Last backup time.
    pub last_backup: Option<String>,
    /// MCP listener thread running.
    pub mcp_running: bool,
    /// Connected agent count (best effort).
    pub mcp_clients: u32,
    /// Read-only pool used for UI reads.
    pub engine: Option<std::sync::Arc<ca_storage_sqlite::Engine>>,
    /// Serialized writer task.
    writer: Option<std::sync::Arc<ca_storage_sqlite::WriteQueue>>,
    /// Background job results for the UI.
    pub jobs: Receiver<JobResult>,
    job_tx: Sender<JobResult>,
    /// When the current background job started.
    pub job_started: Option<Instant>,
    /// Last passive checkpoint.
    pub last_checkpoint: Instant,
    /// Pending MCP requests from the IPC host.
    pub mcp_rx: Option<Receiver<McpJob>>,
    /// Stop flag for the IPC host.
    pub mcp_stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

/// One IPC request waiting for the single writer.
pub struct McpJob {
    /// JSON-RPC line.
    pub line: String,
    /// Reply channel.
    pub reply: Sender<String>,
}

/// Background job result.
#[allow(dead_code)]
pub enum JobResult {
    /// Backup finished.
    Backup(Result<String, String>),
    /// Restore finished.
    Restore(Result<String, String>),
    /// Health check.
    Health(String),
    /// Query result.
    Query(Result<Value, String>),
}

impl Runtime {
    /// Open or create the local database.
    pub fn open(paths: AppPaths, settings: Settings) -> Result<Self, String> {
        paths.ensure().map_err(|e| e.to_string())?;
        logging::init(&paths.logs, &settings.log_level).map_err(|e| e.to_string())?;
        let lock_path = paths.data.join("running.lock");
        let unclean = lock_path.exists();
        std::fs::write(&lock_path, std::process::id().to_string()).map_err(|e| e.to_string())?;
        let db_path = paths.db_path();
        crate::phase11::prepare_database(&paths, &settings)?;
        let mut db = Db::open(&db_path).map_err(|e| e.to_string())?;
        let current_schema = ca_storage_sqlite::schema_version(db.conn()).unwrap_or(0);
        if current_schema > ca_storage_sqlite::max_supported_schema() {
            return Err(format!(
                "This database uses schema {current_schema}, but this app only supports schema {}. Upgrade Contractor App to open it. The database was not changed.",
                ca_storage_sqlite::max_supported_schema()
            ));
        }
        let pending = current_schema > 0 && current_schema < ca_storage_sqlite::max_supported_schema();
        if pending {
            let _ = online_backup(
                db.conn(),
                &paths.backups.join("pre-migrate.sqlite"),
                env!("CARGO_PKG_VERSION"),
                current_schema,
                BackupKind::PreMigrate,
                &chrono::Utc::now().to_rfc3339(),
            );
        }
        migrate(db.conn_mut(), &db_path).map_err(|e| e.to_string())?;
        ensure_install_meta(&db)?;
        let mut health = "ok".to_string();
        if unclean {
            health = quick_check(db.conn()).map_err(|e| e.to_string())?;
            logging::log(&format!("unclean shutdown; quick_check={health}"));
        }
        let actor = load_actor(&db)?;
        let last_backup = latest_backup_label(&paths.backups);
        let readers = std::sync::Arc::new(ca_storage_sqlite::Engine::open(&db_path, 2).map_err(|e| e.to_string())?);
        let writer = std::sync::Arc::new(ca_storage_sqlite::WriteQueue::spawn(db));
        if let Some(actor) = actor.clone() {
            let _ = writer.call(move |db| ca_storage_sqlite::seed_missing_defaults(db.conn_mut(), actor, &SystemClock));
        }
        let read_db = Db::open_read_only(&db_path).map_err(|e| e.to_string())?;
        let (job_tx, jobs) = mpsc::channel();
        Ok(Self {
            paths,
            db: read_db,
            clock: SystemClock,
            actor,
            settings,
            unclean,
            health,
            last_backup,
            mcp_running: false,
            mcp_clients: 0,
            engine: Some(readers),
            writer: Some(writer),
            jobs,
            job_tx,
            job_started: None,
            last_checkpoint: Instant::now(),
            mcp_rx: None,
            mcp_stop: None,
        })
    }

    fn writer(&self) -> Result<&ca_storage_sqlite::WriteQueue, String> {
        self.writer.as_deref().ok_or_else(|| "writer is closed".into())
    }

    /// Run MCP stdio against the serialized writer.
    pub fn serve_stdio(&mut self) -> Result<(), String> {
        let writer = self.writer.clone().ok_or("writer is closed")?;
        // The stdio loop needs a mutable engine. Run it on the writer thread and block this process.
        writer
            .call(|db| {
                let clock = SystemClock;
                let mut engine = AppEngine { db, clock: &clock };
                ca_agent_mcp::serve_stdio(&mut engine, None)
                    .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
            })
            .map_err(|e| e.to_string())
    }

    /// True when the first-run wizard still needs to run.
    pub fn needs_wizard(&self) -> bool {
        self.engine
            .as_ref()
            .and_then(|pool| pool.with_reader(company_count).ok())
            .unwrap_or(0)
            == 0
    }

    /// Complete first-run in one command transaction.
    pub fn complete_first_run(
        &mut self,
        company_name: &str,
        currency: &str,
        time_zone: &str,
        admin: &str,
    ) -> Result<(), String> {
        let mut ids = SystemIdGen;
        let now = self.clock.now_ms();
        let company = CompanyId::from_uuid(ids.next_v7(now).as_uuid());
        let user = UserId::from_uuid(ids.next_v7(now).as_uuid());
        let device = current_device(&self.db)?;
        let actor = ActorContext::human(
            ActorId::from_entity(ca_core_domain::EntityId::from_uuid(user.as_uuid())),
            company,
            device,
        );
        let company_name = company_name.to_string();
        let currency = currency.to_string();
        let time_zone = time_zone.to_string();
        let admin = admin.to_string();
        let actor_for_write = actor.clone();
        let device_id = actor.device_id.to_canonical();
        self.writer()?
            .call(move |db| {
                ca_storage_sqlite::ensure_device(db.conn(), &device_id, std::env::consts::OS, &rfc3339(now))
                    .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))?;
                let clock = SystemClock;
                let mut engine = AppEngine { db, clock: &clock };
                CommandBus::new()
                    .execute(
                        &mut engine,
                        &actor_for_write,
                        "install.first_run",
                        &json!({
                            "company_id": company.to_canonical(),
                            "user_id": user.to_canonical(),
                            "company_name": company_name,
                            "currency": currency,
                            "time_zone": time_zone,
                            "admin_display_name": admin
                        }),
                    )
                    .map(|_| ())
                    .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
            })
            .map_err(|e| e.to_string())?;
        self.actor = Some(actor);
        Ok(())
    }

    /// Run a named query as the local human.
    pub fn query(&mut self, name: &str, input: &Value) -> Result<Value, String> {
        let actor = self.actor.clone().ok_or("not signed in")?;
        let _timer = ca_storage_sqlite::QueryTimer::start(name);
        let pool = self.engine.as_ref().ok_or("read pool is closed")?;
        let clock = SystemClock;
        pool.with_reader_db(|db| {
            let engine = AppEngine { db, clock: &clock };
            QueryBus::execute(&engine, &actor, name, input)
                .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
        })
        .map_err(|e| e.to_string())
    }

    /// Run a named command as the local human.
    pub fn command(&mut self, name: &str, input: &Value) -> Result<ca_app_commands::CommandOutcome, String> {
        let actor = self.actor.clone().ok_or("not signed in")?;
        let name = name.to_string();
        let input = input.clone();
        self.writer()?
            .call(move |db| {
                let clock = SystemClock;
                let mut engine = AppEngine { db, clock: &clock };
                CommandBus::new()
                    .execute(&mut engine, &actor, &name, &input)
                    .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
            })
            .map_err(|e| e.to_string())
    }

    /// Approve a proposal.
    pub fn approve(&mut self, id: &str) -> Result<Value, String> {
        let actor = self.actor.clone().ok_or("not signed in")?;
        let id = id.to_string();
        self.writer()?
            .call(move |db| {
                let clock = SystemClock;
                let mut engine = AppEngine { db, clock: &clock };
                approve_proposal(&mut engine, &actor, &id)
                    .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
            })
            .map_err(|e| e.to_string())
    }

    /// Reject a proposal.
    pub fn reject(&mut self, id: &str, note: &str) -> Result<Value, String> {
        let actor = self.actor.clone().ok_or("not signed in")?;
        let id = id.to_string();
        let note = note.to_string();
        self.writer()?
            .call(move |db| {
                let clock = SystemClock;
                let mut engine = AppEngine { db, clock: &clock };
                reject_proposal(&mut engine, &actor, &id, &note)
                    .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
            })
            .map_err(|e| e.to_string())
    }

    /// Manual backup of DB + blobs.
    pub fn backup_now(&mut self) -> Result<String, String> {
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
        let dest = self.paths.backups.join(format!("backup-{stamp}.sqlite"));
        let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let dest_for_write = dest.clone();
        let created_for_write = created.clone();
        let manifest = self
            .writer()?
            .call(move |db| {
                let schema = schema_version(db.conn()).unwrap_or(0);
                online_backup(
                    db.conn(),
                    &dest_for_write,
                    env!("CARGO_PKG_VERSION"),
                    schema,
                    BackupKind::Manual,
                    &created_for_write,
                )
            })
            .map_err(|e| e.to_string())?;
        let store = BlobStore::new(&self.paths.data);
        let backup_blobs = BlobStore::new(self.paths.backups.join("blobs-store"));
        store
            .copy_missing_to(&backup_blobs, &manifest.blob_sha256)
            .map_err(|e| e.to_string())?;
        apply_retention(
            &self.paths.backups,
            &RetentionPolicy {
                daily: self.settings.retain_daily as usize,
                weekly: self.settings.retain_weekly as usize,
                monthly: self.settings.retain_monthly as usize,
            },
        )
        .map_err(|e| e.to_string())?;
        self.last_backup = Some(created);
        Ok(dest.display().to_string())
    }

    /// Restore from a backup sqlite path.
    pub fn restore_from(&mut self, backup_db: &Path) -> Result<String, String> {
        self.backup_kind(BackupKind::PreRestore)?;
        self.backup_kind(BackupKind::Safety)?;
        self.close_live_database()?;
        let live = self.paths.db_path();
        let restore_result = ca_storage_sqlite::restore_backup(
            &live,
            backup_db,
            &self.paths.data.join("blobs"),
            &self.paths.backups.join("blobs-store").join("blobs"),
            &self.paths.backups.join("safety-restore"),
        )
        .map_err(|e| e.to_string());
        let reopen_result = self.reopen_live_database();
        let report = match (restore_result, reopen_result) {
            (Ok(report), Ok(())) => report,
            (Err(restore_err), Ok(())) => return Err(restore_err),
            (Ok(_), Err(reopen_err)) => return Err(reopen_err),
            (Err(restore_err), Err(reopen_err)) => {
                return Err(format!("{restore_err}; reopen failed: {reopen_err}"));
            }
        };
        if report.missing.is_empty() && report.corrupt.is_empty() {
            Ok("Backup restored successfully".into())
        } else {
            Ok(format!(
                "Backup restored successfully. Some files were missing ({}) or damaged ({}).",
                report.missing.join(","),
                report.corrupt.join(",")
            ))
        }
    }

    /// Drop every live SQLite handle so the database file can be replaced.
    pub fn close_live_database(&mut self) -> Result<(), String> {
        if let Some(writer) = self.writer.clone() {
            let _ = writer.call(|db| checkpoint_truncate(db.conn()));
        }
        self.writer.take();
        self.engine.take();
        let placeholder = Db::open_memory().map_err(|e| e.to_string())?;
        let previous = std::mem::replace(&mut self.db, placeholder);
        drop(previous);
        let live = self.paths.db_path();
        for suffix in ["-wal", "-shm"] {
            let extra = PathBuf::from(format!("{}{suffix}", live.display()));
            let _ = std::fs::remove_file(extra);
        }
        Ok(())
    }

    fn reopen_live_database(&mut self) -> Result<(), String> {
        let live = self.paths.db_path();
        let writer_db = Db::open(&live).map_err(|e| e.to_string())?;
        self.writer = Some(std::sync::Arc::new(ca_storage_sqlite::WriteQueue::spawn(writer_db)));
        self.engine = Some(std::sync::Arc::new(
            ca_storage_sqlite::Engine::open(&live, 2).map_err(|e| e.to_string())?,
        ));
        self.db = Db::open_read_only(&live).map_err(|e| e.to_string())?;
        self.actor = load_actor(&self.db)?;
        Ok(())
    }

    /// Backup with an explicit kind.
    pub fn backup_kind(&mut self, kind: BackupKind) -> Result<String, String> {
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
        let dest = self
            .paths
            .backups
            .join(format!("backup-{stamp}-{}.sqlite", kind.as_str()));
        let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let dest_for_write = dest.clone();
        let created_for_write = created.clone();
        let manifest = self
            .writer()?
            .call(move |db| {
                let schema = schema_version(db.conn()).unwrap_or(0);
                online_backup(
                    db.conn(),
                    &dest_for_write,
                    env!("CARGO_PKG_VERSION"),
                    schema,
                    kind,
                    &created_for_write,
                )
            })
            .map_err(|e| e.to_string())?;
        let store = BlobStore::new(&self.paths.data);
        let backup_blobs = BlobStore::new(self.paths.backups.join("blobs-store"));
        store
            .copy_missing_to(&backup_blobs, &manifest.blob_sha256)
            .map_err(|e| e.to_string())?;
        apply_retention(
            &self.paths.backups,
            &RetentionPolicy {
                daily: self.settings.retain_daily as usize,
                weekly: self.settings.retain_weekly as usize,
                monthly: self.settings.retain_monthly as usize,
            },
        )
        .map_err(|e| e.to_string())?;
        self.last_backup = Some(created);
        Ok(dest.display().to_string())
    }

    /// Daily scheduled backup when the newest backup is older than a day, or missing.
    pub fn maybe_scheduled_backup(&mut self) -> Result<(), String> {
        if self.settings.backup_schedule != "daily" {
            return Ok(());
        }
        let newest = latest_scheduled_time(&self.paths.backups);
        let due = newest
            .map(|t| t.elapsed().map(|d| d.as_secs() > 86_400).unwrap_or(true))
            .unwrap_or(true);
        if due {
            self.backup_kind(BackupKind::Scheduled)?;
        }
        Ok(())
    }

    /// Periodic passive checkpoint.
    pub fn maybe_checkpoint(&mut self) {
        if self.last_checkpoint.elapsed() > Duration::from_secs(30) {
            let _ = self.writer().and_then(|writer| {
                writer
                    .call(|db| checkpoint_passive(db.conn()))
                    .map_err(|e| e.to_string())
            });
            let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            let _ = self.writer().and_then(|writer| {
                writer
                    .call(move |db| ca_storage_sqlite::expire_due_proposals(db.conn(), &now).map(|_| ()))
                    .map_err(|e| e.to_string())
            });
            self.last_checkpoint = Instant::now();
        }
    }

    /// Truncate WAL after a large import/export.
    #[allow(dead_code)]
    pub fn checkpoint_after_import(&mut self) {
        let _ = ca_storage_sqlite::checkpoint_truncate(self.db.conn());
    }

    /// Integrity check.
    pub fn check_health(&mut self) -> String {
        let result = self
            .engine
            .as_ref()
            .ok_or_else(|| "read pool is closed".to_string())
            .and_then(|pool| pool.with_reader(integrity_check).map_err(|e| e.to_string()));
        match result {
            Ok(text) => {
                self.health = text.clone();
                text
            }
            Err(err) => err.to_string(),
        }
    }

    /// Export JSON, CSV, and SQL dump.
    pub fn export_all(&self, dest: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
        export_json(self.db.conn(), &dest.join("export.json")).map_err(|e| e.to_string())?;
        export_csv_tables(self.db.conn(), &dest.join("csv")).map_err(|e| e.to_string())?;
        export_sql_dump(self.db.conn(), &dest.join("dump.sql")).map_err(|e| e.to_string())?;
        let _ = ca_storage_sqlite::checkpoint_truncate(self.db.conn());
        Ok(())
    }

    /// Clean shutdown.
    pub fn shutdown(&mut self) {
        let _ = self.writer().and_then(|writer| {
            writer
                .call(|db| checkpoint_passive(db.conn()))
                .map_err(|e| e.to_string())
        });
        self.stop_mcp();
        let _ = std::fs::remove_file(self.paths.data.join("running.lock"));
        let _ = std::fs::remove_file(self.paths.data.join("instance.lock"));
        let _ = crate::settings::save(&self.paths.config, &self.settings);
        let _ = crate::phase11::seal_database(&self.paths, &self.settings);
    }

    /// Start the GUI IPC host when local MCP is enabled.
    pub fn start_mcp_if_enabled(&mut self) {
        if !self.settings.mcp_enabled || self.mcp_running {
            return;
        }
        #[cfg(unix)]
        {
            let sock = ca_agent_mcp::endpoint_path(&self.paths.data);
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let (tx, rx) = mpsc::channel::<McpJob>();
            let stop_thread = stop.clone();
            std::thread::spawn(move || {
                let Ok(listener) = ca_agent_mcp::bind_unix(&sock) else {
                    return;
                };
                while !stop_thread.load(std::sync::atomic::Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                            let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                            let mut writer = stream;
                            let mut line = String::new();
                            while std::io::BufRead::read_line(&mut reader, &mut line).unwrap_or(0) > 0 {
                                let (reply_tx, reply_rx) = mpsc::channel();
                                if tx
                                    .send(McpJob {
                                        line: line.trim_end().to_string(),
                                        reply: reply_tx,
                                    })
                                    .is_err()
                                {
                                    return;
                                }
                                if let Ok(response) = reply_rx.recv_timeout(Duration::from_secs(5)) {
                                    let _ = std::io::Write::write_all(&mut writer, response.as_bytes());
                                    let _ = std::io::Write::write_all(&mut writer, b"\n");
                                }
                                line.clear();
                            }
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(50));
                        }
                        Err(_) => break,
                    }
                }
                let _ = std::fs::remove_file(sock);
            });
            self.mcp_rx = Some(rx);
            self.mcp_stop = Some(stop);
            self.mcp_running = true;
        }
        #[cfg(windows)]
        {
            let endpoint = ca_agent_mcp::endpoint_path(&self.paths.data);
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let (tx, rx) = mpsc::channel::<McpJob>();
            let stop_thread = stop.clone();
            std::thread::spawn(move || {
                let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else {
                    return;
                };
                let _ = listener.set_nonblocking(true);
                if let Ok(addr) = listener.local_addr() {
                    let _ = std::fs::write(&endpoint, addr.to_string());
                }
                while !stop_thread.load(std::sync::atomic::Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                            let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                            let mut writer = stream;
                            let mut line = String::new();
                            while std::io::BufRead::read_line(&mut reader, &mut line).unwrap_or(0) > 0 {
                                let (reply_tx, reply_rx) = mpsc::channel();
                                if tx
                                    .send(McpJob {
                                        line: line.trim_end().to_string(),
                                        reply: reply_tx,
                                    })
                                    .is_err()
                                {
                                    return;
                                }
                                if let Ok(response) = reply_rx.recv_timeout(Duration::from_secs(5)) {
                                    let _ = std::io::Write::write_all(&mut writer, response.as_bytes());
                                    let _ = std::io::Write::write_all(&mut writer, b"\n");
                                }
                                line.clear();
                            }
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(50));
                        }
                        Err(_) => break,
                    }
                }
                let _ = std::fs::remove_file(endpoint);
            });
            self.mcp_rx = Some(rx);
            self.mcp_stop = Some(stop);
            self.mcp_running = true;
        }
        #[cfg(not(any(unix, windows)))]
        {
            self.mcp_running = false;
        }
    }

    /// Stop the IPC host and remove the socket.
    pub fn stop_mcp(&mut self) {
        if let Some(stop) = &self.mcp_stop {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let _ = std::fs::remove_file(ca_agent_mcp::endpoint_path(&self.paths.data));
        self.mcp_running = false;
        self.mcp_rx = None;
    }

    /// Handle queued MCP jobs on the single writer.
    pub fn poll_mcp(&mut self) {
        let jobs: Vec<McpJob> = self
            .mcp_rx
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for job in jobs {
            self.mcp_clients = self.mcp_clients.saturating_add(1);
            let line = job.line.clone();
            let response = self
                .writer()
                .and_then(|writer| {
                    writer
                        .call(move |db| {
                            let clock = SystemClock;
                            let mut engine = AppEngine { db, clock: &clock };
                            Ok(ca_agent_mcp::handle_ipc_line(&mut engine, "", &line)
                                .unwrap_or_else(|| "{\"jsonrpc\":\"2.0\",\"id\":null,\"result\":{}}".into()))
                        })
                        .map_err(|e| e.to_string())
                })
                .unwrap_or_else(|_| "{\"jsonrpc\":\"2.0\",\"id\":null,\"result\":{}}".into());
            let _ = job.reply.send(response);
        }
    }

    /// Approve or edit-approve.
    pub fn edit_approve(&mut self, id: &str, input: &Value) -> Result<Value, String> {
        let actor = self.actor.clone().ok_or("not signed in")?;
        let id = id.to_string();
        let input = input.clone();
        self.writer()?
            .call(move |db| {
                let clock = SystemClock;
                let mut engine = AppEngine { db, clock: &clock };
                ca_app_commands::edit_and_approve(&mut engine, &actor, &id, &input)
                    .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
            })
            .map_err(|e| e.to_string())
    }

    /// Start backup off the UI thread. The UI polls [`Self::jobs`].
    pub fn spawn_backup(&mut self) {
        self.job_started = Some(Instant::now());
        let tx = self.job_tx.clone();
        let paths = self.paths.clone();
        let settings = self.settings.clone();
        let writer = self.writer.clone();
        std::thread::spawn(move || {
            let result = backup_on_writer(writer.as_ref(), &paths, &settings, BackupKind::Manual);
            let _ = tx.send(JobResult::Backup(result));
        });
    }

    /// Run a named query on the read pool from a background thread.
    pub fn spawn_query(&mut self, name: &str, input: Value) {
        let Some(actor) = self.actor.clone() else {
            return;
        };
        let Some(pool) = self.engine.clone() else {
            return;
        };
        self.job_started = Some(Instant::now());
        let tx = self.job_tx.clone();
        let name = name.to_string();
        std::thread::spawn(move || {
            let clock = SystemClock;
            let result = pool.with_reader_db(|db| {
                let engine = AppEngine { db, clock: &clock };
                QueryBus::execute(&engine, &actor, &name, &input)
                    .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
            });
            let _ = tx.send(JobResult::Query(result.map_err(|e| e.to_string())));
        });
    }

    /// Drain finished background jobs.
    pub fn poll_jobs(&mut self) -> Vec<JobResult> {
        let jobs: Vec<_> = self.jobs.try_iter().collect();
        if !jobs.is_empty() {
            self.job_started = None;
        }
        jobs
    }

    /// True when a background job has run longer than 300 ms.
    pub fn show_progress(&self) -> bool {
        self.job_started
            .is_some_and(|started| started.elapsed() > Duration::from_millis(300))
    }

    /// Database size in bytes.
    pub fn db_size(&self) -> u64 {
        std::fs::metadata(self.paths.db_path()).map(|m| m.len()).unwrap_or(0)
    }

    /// Schema version.
    pub fn schema(&self) -> i64 {
        schema_version(self.db.conn()).unwrap_or(0)
    }
}

fn ensure_install_meta(db: &Db) -> Result<(), String> {
    if ca_storage_sqlite::install_device_id(db.conn()).is_ok() {
        return Ok(());
    }
    let mut ids = SystemIdGen;
    let device = DeviceId::from_uuid(ids.next_v7(SystemClock.now_ms()).as_uuid());
    let hlc = Hlc::new(SystemClock.now_ms(), 0, device).map_err(|e| e.to_string())?;
    persist_install_meta(db.conn(), &device.to_canonical(), &hlc).map_err(|e| e.to_string())?;
    ca_storage_sqlite::ensure_device(
        db.conn(),
        &device.to_canonical(),
        std::env::consts::OS,
        &rfc3339(SystemClock.now_ms()),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn current_device(db: &Db) -> Result<DeviceId, String> {
    let text = ca_storage_sqlite::install_device_id(db.conn()).map_err(|e| e.to_string())?;
    DeviceId::parse(&text).map_err(|e| e.to_string())
}

fn load_actor(db: &Db) -> Result<Option<ActorContext>, String> {
    let Some((company, user)) = ca_storage_sqlite::first_company_and_user(db.conn()).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let device = current_device(db)?;
    Ok(Some(ActorContext::human(
        ActorId::parse(&user).map_err(|e| e.to_string())?,
        CompanyId::parse(&company).map_err(|e| e.to_string())?,
        device,
    )))
}

fn rfc3339(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .unwrap_or_else(chrono::Utc::now)
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// Spawn a background job and report if it exceeds 300 ms.
#[allow(dead_code)]
pub fn spawn_job<F>(work: F) -> (Receiver<JobResult>, Instant)
where
    F: FnOnce() -> JobResult + Send + 'static,
{
    let (tx, rx): (Sender<JobResult>, Receiver<JobResult>) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    (rx, Instant::now())
}

/// True when a progress indicator should show.
#[allow(dead_code)]
pub fn show_progress(started: Instant) -> bool {
    started.elapsed() > Duration::from_millis(300)
}

fn backup_on_writer(
    writer: Option<&std::sync::Arc<ca_storage_sqlite::WriteQueue>>,
    paths: &AppPaths,
    settings: &Settings,
    kind: BackupKind,
) -> Result<String, String> {
    let writer = writer.ok_or("writer is closed")?;
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let dest = paths.backups.join(format!("backup-{stamp}-{}.sqlite", kind.as_str()));
    let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let dest_for_write = dest.clone();
    let created_for_write = created.clone();
    let manifest = writer
        .call(move |db| {
            let schema = schema_version(db.conn()).unwrap_or(0);
            online_backup(
                db.conn(),
                &dest_for_write,
                env!("CARGO_PKG_VERSION"),
                schema,
                kind,
                &created_for_write,
            )
        })
        .map_err(|e| e.to_string())?;
    let store = BlobStore::new(&paths.data);
    let backup_blobs = BlobStore::new(paths.backups.join("blobs-store"));
    store
        .copy_missing_to(&backup_blobs, &manifest.blob_sha256)
        .map_err(|e| e.to_string())?;
    apply_retention(
        &paths.backups,
        &RetentionPolicy {
            daily: settings.retain_daily as usize,
            weekly: settings.retain_weekly as usize,
            monthly: settings.retain_monthly as usize,
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(dest.display().to_string())
}

fn latest_backup_label(dir: &Path) -> Option<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".sqlite") && n.starts_with("backup-"))
        .collect();
    names.sort();
    names.pop()
}

fn latest_scheduled_time(dir: &Path) -> Option<std::time::SystemTime> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.contains("-scheduled.sqlite"))
        })
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .max()
}

/// Data dir helper.
#[allow(dead_code)]
pub fn db_file(paths: &AppPaths) -> PathBuf {
    paths.db_path()
}

#[cfg(test)]
mod restore_tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn live_restore_closes_handles_replaces_db_and_reopens() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::resolve(Some(dir.path().to_path_buf()));
        paths.ensure().unwrap();
        let mut runtime = Runtime::open(paths, Settings::default()).unwrap();
        runtime
            .complete_first_run("Sample Contracting", "USD", "America/Phoenix", "Admin")
            .unwrap();
        runtime
            .command(
                "crm.propose_account",
                &json!({"name": "Before Restore", "account_type": "homeowner"}),
            )
            .unwrap();
        let backup = runtime.backup_now().unwrap();
        runtime
            .command(
                "crm.propose_account",
                &json!({"name": "After Backup", "account_type": "homeowner"}),
            )
            .unwrap();
        let before = runtime.query("crm.list_accounts", &json!({})).unwrap();
        assert_eq!(before.as_array().map(Vec::len), Some(2));

        runtime.close_live_database().unwrap();
        let closed = runtime.query("crm.list_accounts", &json!({}));
        assert!(closed.is_err(), "queries must fail while handles are closed");
        runtime.reopen_live_database().unwrap();

        let message = runtime.restore_from(Path::new(&backup)).unwrap();
        assert!(message.contains("Backup restored successfully"), "{message}");
        let after = runtime.query("crm.list_accounts", &json!({})).unwrap();
        let names: Vec<_> = after
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|row| {
                row["name"]
                    .as_str()
                    .or_else(|| row["name"]["text"].as_str())
                    .map(str::to_string)
            })
            .collect();
        assert_eq!(names, vec!["Before Restore".to_string()]);
        runtime
            .command(
                "crm.propose_account",
                &json!({"name": "After Reopen", "account_type": "homeowner"}),
            )
            .unwrap();
        let final_rows = runtime.query("crm.list_accounts", &json!({})).unwrap();
        assert_eq!(final_rows.as_array().map(Vec::len), Some(2));
        std::mem::forget(dir);
    }
}
