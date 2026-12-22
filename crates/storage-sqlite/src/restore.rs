//! Restore a backup database and its content-addressed blobs.

use std::path::{Path, PathBuf};

use ca_storage_core::StorageError;
use sha2::{Digest, Sha256};

use crate::{BackupManifest, attachment_hashes};

/// Result of a restore verification.
#[derive(Clone, Debug, Default)]
pub struct RestoreReport {
    /// Blob hashes listed in the manifest or attachments but absent.
    pub missing: Vec<String>,
    /// Blob files whose bytes do not match their SHA-256 name.
    pub corrupt: Vec<String>,
    /// Safety copy of the pre-restore database.
    pub safety_db: PathBuf,
    /// Safety copy of the pre-restore blob directory.
    pub safety_blobs: PathBuf,
}

/// Replace the live database and blobs from a backup.
///
/// A safety copy of the current database and blob directory is written first.
/// The live files are swapped only after the backup database hash matches the manifest.
pub fn restore_backup(
    live_db: &Path,
    backup_db: &Path,
    live_blobs: &Path,
    backup_blobs: &Path,
    safety_dir: &Path,
) -> Result<RestoreReport, StorageError> {
    let manifest_path = backup_db.with_extension("manifest.json");
    let manifest: BackupManifest =
        serde_json::from_slice(&std::fs::read(&manifest_path).map_err(|e| StorageError::Engine(e.to_string()))?)
            .map_err(|e| StorageError::Engine(e.to_string()))?;
    let bytes = std::fs::read(backup_db).map_err(|e| StorageError::Engine(e.to_string()))?;
    let hash = hex::encode(Sha256::digest(&bytes));
    if hash != manifest.db_sha256 {
        return Err(StorageError::Engine(
            "manifest hash does not match backup database".into(),
        ));
    }

    std::fs::create_dir_all(safety_dir).map_err(|e| StorageError::Engine(e.to_string()))?;
    let safety_db = safety_dir.join("safety.sqlite");
    if live_db.exists() {
        std::fs::copy(live_db, &safety_db).map_err(|e| StorageError::Engine(e.to_string()))?;
    }
    let safety_blobs = safety_dir.join("blobs");
    if safety_blobs.exists() {
        std::fs::remove_dir_all(&safety_blobs).map_err(|e| StorageError::Engine(e.to_string()))?;
    }
    if live_blobs.exists() {
        copy_dir(live_blobs, &safety_blobs)?;
    }

    let staged_db = live_db.with_extension("sqlite.restore");
    std::fs::copy(backup_db, &staged_db).map_err(|e| StorageError::Engine(e.to_string()))?;
    let staged_blobs = live_blobs.with_extension("restore");
    if staged_blobs.exists() {
        std::fs::remove_dir_all(&staged_blobs).map_err(|e| StorageError::Engine(e.to_string()))?;
    }
    std::fs::create_dir_all(&staged_blobs).map_err(|e| StorageError::Engine(e.to_string()))?;

    let mut report = RestoreReport {
        safety_db,
        safety_blobs,
        ..RestoreReport::default()
    };
    for blob in &manifest.blob_sha256 {
        let src = blob_path(backup_blobs, blob);
        match std::fs::read(&src) {
            Ok(data) => {
                let actual = hex::encode(Sha256::digest(&data));
                if actual != *blob {
                    report.corrupt.push(blob.clone());
                    continue;
                }
                let dest = blob_path(&staged_blobs, blob);
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| StorageError::Engine(e.to_string()))?;
                }
                std::fs::write(&dest, data).map_err(|e| StorageError::Engine(e.to_string()))?;
            }
            Err(_) => report.missing.push(blob.clone()),
        }
    }

    for suffix in ["-wal", "-shm"] {
        let extra = live_db.with_file_name(format!(
            "{}{suffix}",
            live_db
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("contractor.sqlite")
        ));
        let _ = std::fs::remove_file(extra);
    }
    std::fs::rename(&staged_db, live_db).map_err(|e| StorageError::Engine(e.to_string()))?;
    if live_blobs.exists() {
        std::fs::remove_dir_all(live_blobs).map_err(|e| StorageError::Engine(e.to_string()))?;
    }
    std::fs::rename(&staged_blobs, live_blobs).map_err(|e| StorageError::Engine(e.to_string()))?;

    let restored = crate::Db::open(live_db)?;
    for hash in attachment_hashes(restored.conn()).unwrap_or_default() {
        let path = blob_path(live_blobs, &hash);
        match std::fs::read(&path) {
            Ok(data) => {
                let actual = hex::encode(Sha256::digest(&data));
                if actual != hash && !report.corrupt.contains(&hash) {
                    report.corrupt.push(hash);
                }
            }
            Err(_) => {
                if !report.missing.contains(&hash) {
                    report.missing.push(hash);
                }
            }
        }
    }
    drop(restored);
    Ok(report)
}

fn blob_path(root: &Path, sha256: &str) -> PathBuf {
    let prefix = sha256.get(0..2).unwrap_or("00");
    root.join(prefix).join(sha256)
}

fn copy_dir(src: &Path, dest: &Path) -> Result<(), StorageError> {
    std::fs::create_dir_all(dest).map_err(|e| StorageError::Engine(e.to_string()))?;
    for entry in std::fs::read_dir(src).map_err(|e| StorageError::Engine(e.to_string()))? {
        let entry = entry.map_err(|e| StorageError::Engine(e.to_string()))?;
        let target = dest.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target).map_err(|e| StorageError::Engine(e.to_string()))?;
        }
    }
    Ok(())
}
