use std::path::{Path, PathBuf};

use ca_storage_core::StorageError;
use rusqlite::Connection;

use crate::refuse_network_path;

/// Options for opening a database.
#[derive(Clone, Debug)]
pub struct OpenOptions {
    /// Busy timeout in milliseconds.
    pub busy_timeout_ms: u32,
}

impl Default for OpenOptions {
    fn default() -> Self {
        Self { busy_timeout_ms: 5000 }
    }
}

/// Pragmas read back from a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PragmaSnapshot {
    /// journal_mode
    pub journal_mode: String,
    /// foreign_keys (1 = on)
    pub foreign_keys: i64,
    /// busy_timeout
    pub busy_timeout: i64,
    /// synchronous (2 = FULL)
    pub synchronous: i64,
    /// temp_store (2 = MEMORY)
    pub temp_store: i64,
}

/// Open database handle.
pub struct Db {
    conn: Connection,
    path: PathBuf,
}

impl Db {
    /// Open or create a SQLite database and apply required pragmas.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        Self::open_with(path, OpenOptions::default())
    }

    /// Open an in-memory database used only to release a live file handle.
    pub fn open_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory().map_err(|e| StorageError::Engine(e.to_string()))?;
        apply_connection_pragmas(&conn, OpenOptions::default().busy_timeout_ms)?;
        Ok(Self {
            conn,
            path: PathBuf::from(":memory:"),
        })
    }

    /// Open a read-only connection with `PRAGMA query_only = ON`.
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path = path.as_ref();
        refuse_network_path(path)?;
        let conn = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|e| StorageError::Engine(e.to_string()))?;
        conn.busy_timeout(std::time::Duration::from_millis(5000))
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        conn.pragma_update(None, "query_only", "ON")
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        let query_only: i64 = conn
            .pragma_query_value(None, "query_only", |r| r.get(0))
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        if query_only != 1 {
            return Err(StorageError::Engine("query_only is not ON".into()));
        }
        Ok(Self {
            conn,
            path: path.to_path_buf(),
        })
    }

    /// Open with explicit options.
    pub fn open_with(path: impl AsRef<Path>, options: OpenOptions) -> Result<Self, StorageError> {
        let path = path.as_ref();
        refuse_network_path(path)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| StorageError::Engine(e.to_string()))?;
        }
        let conn = Connection::open(path).map_err(|e| StorageError::Engine(e.to_string()))?;
        apply_connection_pragmas(&conn, options.busy_timeout_ms)?;
        let snap = read_pragmas(&conn)?;
        if !snap.journal_mode.eq_ignore_ascii_case("wal") {
            return Err(StorageError::Engine(format!(
                "journal_mode is {}, expected wal",
                snap.journal_mode
            )));
        }
        if snap.foreign_keys != 1 {
            return Err(StorageError::Engine("foreign_keys is not ON".into()));
        }
        if snap.synchronous != 2 {
            return Err(StorageError::Engine(format!(
                "synchronous is {}, expected FULL (2)",
                snap.synchronous
            )));
        }
        Ok(Self {
            conn,
            path: path.to_path_buf(),
        })
    }

    /// Borrow the connection.
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Mutable connection.
    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Database path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Read pragmas back.
    pub fn pragmas(&self) -> Result<PragmaSnapshot, StorageError> {
        read_pragmas(&self.conn)
    }
}

/// Apply WAL, FULL durability, foreign keys, busy timeout, and memory temp store.
pub fn apply_connection_pragmas(conn: &Connection, busy_timeout_ms: u32) -> Result<(), StorageError> {
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    conn.pragma_update(None, "busy_timeout", busy_timeout_ms)
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    conn.pragma_update(None, "synchronous", "FULL")
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    conn.pragma_update(None, "temp_store", "MEMORY")
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    // Read back every pragma on this connection.
    let snap = read_pragmas(conn)?;
    if snap.foreign_keys != 1 || snap.synchronous != 2 || snap.temp_store != 2 {
        return Err(StorageError::Engine(format!("pragma read-back failed: {snap:?}")));
    }
    Ok(())
}

fn read_pragmas(conn: &Connection) -> Result<PragmaSnapshot, StorageError> {
    let journal_mode: String = conn
        .pragma_query_value(None, "journal_mode", |r| r.get(0))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let foreign_keys: i64 = conn
        .pragma_query_value(None, "foreign_keys", |r| r.get(0))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let busy_timeout: i64 = conn
        .pragma_query_value(None, "busy_timeout", |r| r.get(0))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let synchronous: i64 = conn
        .pragma_query_value(None, "synchronous", |r| r.get(0))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    let temp_store: i64 = conn
        .pragma_query_value(None, "temp_store", |r| r.get(0))
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(PragmaSnapshot {
        journal_mode,
        foreign_keys,
        busy_timeout,
        synchronous,
        temp_store,
    })
}
