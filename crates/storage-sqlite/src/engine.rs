//! WAL checkpoints, integrity checks, read pool, and query timing.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Instant;

use ca_storage_core::StorageError;
use rusqlite::Connection;

use crate::Db;

/// Slow-query warning threshold in milliseconds.
pub const SLOW_QUERY_MS: u128 = 50;

/// Time a query and emit a debug timing line. Warns at [`SLOW_QUERY_MS`].
pub struct QueryTimer {
    started: Instant,
    label: String,
}

impl QueryTimer {
    /// Start timing `label`.
    pub fn start(label: impl Into<String>) -> Self {
        Self {
            started: Instant::now(),
            label: label.into(),
        }
    }
}

impl Drop for QueryTimer {
    fn drop(&mut self) {
        let ms = self.started.elapsed().as_millis();
        if ms >= SLOW_QUERY_MS {
            eprintln!("slow query {} took {ms} ms", self.label);
        }
    }
}

/// Passive WAL checkpoint.
pub fn checkpoint_passive(conn: &Connection) -> Result<(), StorageError> {
    conn.pragma_update(None, "wal_checkpoint", "PASSIVE")
        .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Truncate WAL checkpoint after large imports.
pub fn checkpoint_truncate(conn: &Connection) -> Result<(), StorageError> {
    conn.pragma_update(None, "wal_checkpoint", "TRUNCATE")
        .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Full integrity check.
pub fn integrity_check(conn: &Connection) -> Result<String, StorageError> {
    conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Quick check used after unclean shutdown.
pub fn quick_check(conn: &Connection) -> Result<String, StorageError> {
    conn.query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Pool of read-only connections. The writer lives on [`WriteQueue`].
pub struct Engine {
    readers: Vec<Mutex<Db>>,
    path: PathBuf,
}

impl Engine {
    /// Open `read_pool` read-only connections. Does not open a writer.
    pub fn open(path: impl AsRef<Path>, read_pool: usize) -> Result<Self, StorageError> {
        let path = path.as_ref().to_path_buf();
        let mut readers = Vec::new();
        for _ in 0..read_pool.max(1) {
            readers.push(Mutex::new(Db::open_read_only(&path)?));
        }
        Ok(Self { readers, path })
    }

    /// Database path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Run a read on a pooled read-only connection.
    pub fn with_reader<T>(&self, f: impl FnOnce(&Connection) -> Result<T, StorageError>) -> Result<T, StorageError> {
        self.with_reader_db(|db| f(db.conn()))
    }

    /// Run a read with a pooled read-only database handle.
    pub fn with_reader_db<T>(&self, f: impl FnOnce(&mut Db) -> Result<T, StorageError>) -> Result<T, StorageError> {
        let _timer = QueryTimer::start("read");
        for reader in &self.readers {
            if let Ok(mut guard) = reader.try_lock() {
                return f(&mut guard);
            }
        }
        let mut guard = self.readers[0].lock().expect("reader");
        f(&mut guard)
    }

    /// Attempt a write on a read-only pool connection. Used by tests.
    pub fn try_write_on_reader(&self) -> Result<(), StorageError> {
        self.with_reader(|conn| {
            conn.execute("CREATE TABLE IF NOT EXISTS pool_write_probe (id INTEGER)", [])
                .map(|_| ())
                .map_err(|e| StorageError::Engine(e.to_string()))
        })
    }
}

type WriteJob = Box<dyn FnOnce(&mut Db) + Send>;

/// Single serialized writer task. All writes go through this queue.
pub struct WriteQueue {
    tx: Option<Sender<WriteJob>>,
    thread: Option<JoinHandle<()>>,
}

impl WriteQueue {
    /// Move `db` onto the writer thread.
    pub fn spawn(mut db: Db) -> Self {
        let (tx, rx) = mpsc::channel::<WriteJob>();
        let thread = std::thread::spawn(move || {
            while let Ok(job) = rx.recv() {
                job(&mut db);
            }
        });
        Self {
            tx: Some(tx),
            thread: Some(thread),
        }
    }

    /// Run `work` on the writer thread and wait for the result.
    pub fn call<T, F>(&self, work: F) -> Result<T, StorageError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Db) -> Result<T, StorageError> + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        self.tx
            .as_ref()
            .ok_or_else(|| StorageError::Engine("writer is closed".into()))?
            .send(Box::new(move |db| {
                let _ = tx.send(work(db));
            }))
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        rx.recv().map_err(|e| StorageError::Engine(e.to_string()))?
    }

    /// Run `work` on the writer thread and deliver the result on a channel.
    pub fn submit<T, F>(&self, work: F) -> Result<Receiver<Result<T, StorageError>>, StorageError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Db) -> Result<T, StorageError> + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        self.tx
            .as_ref()
            .ok_or_else(|| StorageError::Engine("writer is closed".into()))?
            .send(Box::new(move |db| {
                let _ = tx.send(work(db));
            }))
            .map_err(|e| StorageError::Engine(e.to_string()))?;
        Ok(rx)
    }
}

impl Drop for WriteQueue {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
