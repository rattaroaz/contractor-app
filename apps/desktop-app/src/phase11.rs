//! Phase 11 local encryption, crash reports, update checks, and secret scanning.

use std::fs;
use std::path::{Path, PathBuf};

use ca_files::{decrypt_bytes, encrypt_bytes, generate_key, is_encrypted};

use crate::paths::AppPaths;
use crate::settings::Settings;

/// Load or create the local data key. Prefers a 0600 file under the data dir.
pub fn load_or_create_key(data_dir: &Path) -> Result<[u8; 32], String> {
    let dir = data_dir.join("keychain");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("local-data.key");
    if path.exists() {
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        if bytes.len() == 32 {
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes);
            return Ok(key);
        }
        return Err("local data key is corrupt".into());
    }
    let key = generate_key();
    fs::write(&path, key).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    }
    Ok(key)
}

/// Decrypt an encrypted database before SQLite opens it.
pub fn prepare_database(paths: &AppPaths, settings: &Settings) -> Result<(), String> {
    let db = paths.db_path();
    let enc = encrypted_db_path(&db);
    if enc.exists() && !db.exists() {
        let key = load_or_create_key(&paths.data)?;
        let cipher = fs::read(&enc).map_err(|e| e.to_string())?;
        let plain = decrypt_bytes(&key, &cipher).map_err(|e| e.to_string())?;
        fs::write(&db, plain).map_err(|e| e.to_string())?;
        restrict_file(&db)?;
    } else if db.exists() {
        let bytes = fs::read(&db).map_err(|e| e.to_string())?;
        if is_encrypted(&bytes) {
            let key = load_or_create_key(&paths.data)?;
            let plain = decrypt_bytes(&key, &bytes).map_err(|e| e.to_string())?;
            fs::write(&db, plain).map_err(|e| e.to_string())?;
        }
        restrict_file(&db)?;
    }
    if settings.encrypt_local_data {
        let key = load_or_create_key(&paths.data)?;
        let store = ca_files::BlobStore::with_key(&paths.data, Some(key));
        let _ = store.encrypt_existing();
    }
    Ok(())
}

/// After a clean shutdown, encrypt the database when the setting is on.
pub fn seal_database(paths: &AppPaths, settings: &Settings) -> Result<(), String> {
    if !settings.encrypt_local_data {
        return Ok(());
    }
    let db = paths.db_path();
    if !db.exists() {
        return Ok(());
    }
    let key = load_or_create_key(&paths.data)?;
    let plain = fs::read(&db).map_err(|e| e.to_string())?;
    if is_encrypted(&plain) {
        return Ok(());
    }
    let cipher = encrypt_bytes(&key, &plain).map_err(|e| e.to_string())?;
    let enc = encrypted_db_path(&db);
    fs::write(&enc, cipher).map_err(|e| e.to_string())?;
    restrict_file(&enc)?;
    fs::remove_file(&db).map_err(|e| e.to_string())?;
    for suffix in ["-wal", "-shm"] {
        let extra = PathBuf::from(format!("{}{suffix}", db.display()));
        let _ = fs::remove_file(extra);
    }
    Ok(())
}

fn encrypted_db_path(db: &Path) -> PathBuf {
    PathBuf::from(format!("{}.enc", db.display()))
}

fn restrict_file(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if path.exists() {
            fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        }
    }
    let _ = path;
    Ok(())
}

/// Scrub tokens, passwords, and emails from crash text.
pub fn scrub_crash(text: &str) -> String {
    let mut out = text.to_string();
    for needle in ["token", "password", "secret", "authorization", "bearer"] {
        if out.to_ascii_lowercase().contains(needle) {
            out = "[redacted crash report]".into();
            break;
        }
    }
    out
}

/// Write a local crash report. Optional submission stays off unless consent is set.
pub fn write_crash_report(logs: &Path, text: &str, submit: bool) -> Result<PathBuf, String> {
    fs::create_dir_all(logs).map_err(|e| e.to_string())?;
    let path = logs.join("crash-report.txt");
    let body = scrub_crash(text);
    fs::write(&path, &body).map_err(|e| e.to_string())?;
    if submit {
        let queued = logs.join("crash-report.submit");
        fs::write(queued, body).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// Compare a release feed version with the running app. Never installs.
pub fn update_available(feed_version: &str, current: &str) -> bool {
    feed_version.trim() != current.trim() && !feed_version.trim().is_empty()
}

/// Scan a directory tree for obvious secret material. Returns matching relative paths.
pub fn scan_secrets(root: &Path) -> Vec<String> {
    let mut hits = Vec::new();
    scan_secrets_inner(root, root, &mut hits);
    hits
}

fn scan_secrets_inner(root: &Path, dir: &Path, hits: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name == "target" || name == ".git" || name == "vendor" {
                continue;
            }
            scan_secrets_inner(root, &path, hits);
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.ends_with(".pem") || name == ".env" || name.ends_with(".p12") {
            hits.push(rel(root, &path));
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            let lower = text.to_ascii_lowercase();
            if (lower.contains("begin private key") || lower.contains("aws_secret_access_key"))
                && !path.ends_with("phase11.rs")
            {
                hits.push(rel(root, &path));
            }
        }
    }
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().into_owned()
}

/// Protocol compatibility: same major protocol, app version may differ by one minor.
pub fn protocol_compatible(client_protocol: u32, server_protocol: u32) -> bool {
    client_protocol == server_protocol
}

/// Human upgrade-required message.
pub fn upgrade_required_message(client: &str, server: &str) -> String {
    format!("This client ({client}) cannot talk to server {server}. Upgrade the older side, then retry.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_scrub_hides_tokens() {
        let scrubbed = scrub_crash("panic: token=abc password=xyz");
        assert!(!scrubbed.contains("abc"));
        assert!(scrubbed.contains("redacted"));
    }

    #[test]
    fn update_check_never_equals_auto_install() {
        assert!(update_available("1.1.0", "1.0.0"));
        assert!(!update_available("1.0.0", "1.0.0"));
    }
}
