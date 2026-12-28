//! Shared server state.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ca_storage_core::SystemClock;
use ca_storage_pg::PgStore;
use ca_storage_sqlite::{Db, Engine, ServerLock, SqliteStore};

use crate::config::Config;

/// Backend handle.
pub enum Backend {
    /// SQLite.
    Sqlite {
        /// Store.
        store: SqliteStore,
        /// Writer db for app-commands.
        db: Db,
        /// Read-only connection pool.
        readers: Box<Engine>,
        /// Process lock.
        _lock: ServerLock,
    },
    /// PostgreSQL.
    Postgres {
        /// Store.
        store: PgStore,
    },
}

/// Shared state.
pub struct AppState {
    /// Config.
    pub config: Config,
    /// Backend.
    pub backend: Mutex<Backend>,
    /// Clock.
    pub clock: SystemClock,
    /// Data dir.
    pub data_dir: PathBuf,
    /// Event broadcast for WebSocket clients.
    pub events: tokio::sync::broadcast::Sender<String>,
}

impl AppState {
    /// Wrap in Arc.
    pub fn shared(self) -> Arc<Self> {
        Arc::new(self)
    }
}
