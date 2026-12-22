//! Content-addressed blob store: `blobs/<sha256[0..2]>/<sha256>`.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::{AtomicFileWriter, CraftAtomicWriter, FileError};

/// Stored blob identity.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BlobRef {
    /// SHA-256 hex.
    pub sha256: String,
    /// Byte length.
    pub size: u64,
    /// MIME type.
    pub mime: String,
}

/// Blob store rooted at a data directory.
pub struct BlobStore {
    root: PathBuf,
    key: Option<[u8; 32]>,
}

impl BlobStore {
    /// Store under `<data_dir>/blobs`.
    pub fn new(data_dir: impl AsRef<Path>) -> Self {
        Self {
            root: data_dir.as_ref().join("blobs"),
            key: None,
        }
    }

    /// Store with optional AES-256-GCM encryption of blob files.
    pub fn with_key(data_dir: impl AsRef<Path>, key: Option<[u8; 32]>) -> Self {
        Self {
            root: data_dir.as_ref().join("blobs"),
            key,
        }
    }

    /// Root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Path for a hash.
    pub fn path_for(&self, sha256: &str) -> PathBuf {
        let prefix = sha256.get(0..2).unwrap_or("00");
        self.root.join(prefix).join(sha256)
    }

    /// Write bytes if the hash is new. Identical content is deduplicated.
    pub fn put(&self, bytes: &[u8], mime: &str) -> Result<BlobRef, FileError> {
        let sha256 = hex::encode(Sha256::digest(bytes));
        let path = self.path_for(&sha256);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| FileError::Io(e.to_string()))?;
        }
        if !path.exists() {
            let stored = if let Some(key) = self.key {
                crate::encrypt_bytes(&key, bytes)?
            } else {
                bytes.to_vec()
            };
            CraftAtomicWriter.write_atomic(&path, &stored)?;
        }
        Ok(BlobRef {
            sha256,
            size: bytes.len() as u64,
            mime: mime.into(),
        })
    }

    /// Read bytes. When `verify` is true, recompute SHA-256 and fail on mismatch.
    pub fn get(&self, sha256: &str, verify: bool) -> Result<Vec<u8>, FileError> {
        let path = self.path_for(sha256);
        let stored = std::fs::read(&path).map_err(|e| FileError::Io(e.to_string()))?;
        let bytes = if crate::is_encrypted(&stored) {
            let key = self
                .key
                .ok_or_else(|| FileError::Io("encrypted blob requires the local data key".into()))?;
            crate::decrypt_bytes(&key, &stored)?
        } else {
            stored
        };
        if verify {
            let actual = hex::encode(Sha256::digest(&bytes));
            if actual != sha256 {
                return Err(FileError::Corrupt(sha256.into()));
            }
        }
        Ok(bytes)
    }

    /// Encrypt every plaintext blob in place. Used when enabling local encryption.
    pub fn encrypt_existing(&self) -> Result<usize, FileError> {
        let Some(key) = self.key else {
            return Err(FileError::Io("encryption key is required".into()));
        };
        let mut count = 0;
        if !self.root.exists() {
            return Ok(0);
        }
        for prefix in std::fs::read_dir(&self.root).map_err(|e| FileError::Io(e.to_string()))? {
            let prefix = prefix.map_err(|e| FileError::Io(e.to_string()))?;
            if !prefix.path().is_dir() {
                continue;
            }
            for entry in std::fs::read_dir(prefix.path()).map_err(|e| FileError::Io(e.to_string()))? {
                let entry = entry.map_err(|e| FileError::Io(e.to_string()))?;
                let path = entry.path();
                let stored = std::fs::read(&path).map_err(|e| FileError::Io(e.to_string()))?;
                if crate::is_encrypted(&stored) {
                    continue;
                }
                let cipher = crate::encrypt_bytes(&key, &stored)?;
                CraftAtomicWriter.write_atomic(&path, &cipher)?;
                count += 1;
            }
        }
        Ok(count)
    }

    /// Copy missing blobs into `dest_store` (incremental backup).
    pub fn copy_missing_to(&self, dest: &BlobStore, hashes: &[String]) -> Result<usize, FileError> {
        let mut copied = 0;
        for hash in hashes {
            let dest_path = dest.path_for(hash);
            if dest_path.exists() {
                continue;
            }
            let bytes = self.get(hash, true)?;
            dest.put(&bytes, "application/octet-stream")?;
            copied += 1;
        }
        Ok(copied)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn put_dedup_and_detect_corruption() {
        let dir = tempfile::tempdir().unwrap();
        let store = BlobStore::new(dir.path());
        let a = store.put(b"same-bytes", "text/plain").unwrap();
        let b = store.put(b"same-bytes", "text/plain").unwrap();
        assert_eq!(a.sha256, b.sha256);
        assert_eq!(store.get(&a.sha256, true).unwrap(), b"same-bytes");
        std::fs::write(store.path_for(&a.sha256), b"tampered").unwrap();
        let err = store.get(&a.sha256, true).unwrap_err();
        assert!(matches!(err, FileError::Corrupt(_)));
    }
}
