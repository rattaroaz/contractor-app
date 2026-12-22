//! Atomic file writes and the content-addressed blob store.

mod blob;
mod encrypt;
mod envelope;

use std::path::Path;

use thiserror::Error;

pub use blob::{BlobRef, BlobStore};
pub use encrypt::{
    AesGcmEncryptor, BackupEncryptor, DeferredBackupEncryptor, decrypt_bytes, encrypt_bytes, generate_key,
    is_encrypted, key_from_passphrase,
};
pub use envelope::{decrypt_envelope, encrypt_envelope, last4};

/// Atomic write failures.
#[derive(Debug, Error)]
pub enum FileError {
    /// I/O failure.
    #[error("{0}")]
    Io(String),
    /// Hash mismatch on read.
    #[error("blob hash mismatch for {0}")]
    Corrupt(String),
}

/// Write bytes to a temp file in the same directory, fsync, rename, and fsync the directory where supported.
pub trait AtomicFileWriter {
    /// Replace `path` with `bytes`.
    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> Result<(), FileError>;
}

/// craft-atomic implementation.
#[derive(Debug, Default)]
pub struct CraftAtomicWriter;

impl AtomicFileWriter for CraftAtomicWriter {
    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> Result<(), FileError> {
        craft_atomic::atomic_write(path, bytes).map_err(|e| FileError::Io(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_replace_leaves_no_partial_destination() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.txt");
        std::fs::write(&path, b"old").unwrap();
        CraftAtomicWriter.write_atomic(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name() != "doc.txt")
            .collect();
        assert!(leftovers.is_empty(), "staging files remained: {leftovers:?}");
    }
}
