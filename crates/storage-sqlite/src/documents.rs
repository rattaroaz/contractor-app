//! Document payload bytes and install identity for Phase 4.

use ca_storage_core::StorageError;
use rusqlite::{Connection, OptionalExtension, params};

/// Store content-addressed document bytes and a blobs catalog row.
pub fn put_document_payload(
    conn: &Connection,
    sha256: &str,
    mime: &str,
    bytes: &[u8],
    created_at: &str,
) -> Result<(), StorageError> {
    conn.execute(
        "INSERT OR IGNORE INTO document_payloads (sha256, mime, size, bytes, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![sha256, mime, bytes.len() as i64, bytes, created_at],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    conn.execute(
        "INSERT OR IGNORE INTO blobs (sha256, size, mime, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![sha256, bytes.len() as i64, mime, created_at],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(())
}

/// Load document bytes by hash.
pub fn get_document_payload(conn: &Connection, sha256: &str) -> Result<Vec<u8>, StorageError> {
    conn.query_row(
        "SELECT bytes FROM document_payloads WHERE sha256 = ?1",
        [sha256],
        |row| row.get(0),
    )
    .map_err(|e| StorageError::Engine(e.to_string()))
}

/// Stable install id used for the signature device hash.
pub fn ensure_install_id(conn: &Connection, fallback: &str) -> Result<String, StorageError> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT value FROM install_identity WHERE key = 'install_id'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| StorageError::Engine(e.to_string()))?;
    if let Some(value) = existing {
        return Ok(value);
    }
    conn.execute(
        "INSERT OR IGNORE INTO install_identity (key, value) VALUES ('install_id', ?1)",
        [fallback],
    )
    .map_err(|e| StorageError::Engine(e.to_string()))?;
    Ok(fallback.to_string())
}
