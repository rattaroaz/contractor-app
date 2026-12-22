//! Token storage. Uses the OS keychain when `secret-tool` is available, otherwise a 0600 file.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Store a bearer token for a server URL.
pub fn store_token(data_dir: &Path, server: &str, token: &str) -> Result<(), String> {
    if store_secret_tool(server, token).is_ok() {
        return Ok(());
    }
    let path = token_path(data_dir, server);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&path, token).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    Ok(())
}

/// Load a bearer token for a server URL.
pub fn load_token(data_dir: &Path, server: &str) -> Result<Option<String>, String> {
    if let Ok(Some(token)) = load_secret_tool(server) {
        return Ok(Some(token));
    }
    let path = token_path(data_dir, server);
    if path.exists() {
        Ok(Some(fs::read_to_string(path).map_err(|e| e.to_string())?))
    } else {
        Ok(None)
    }
}

fn token_path(data_dir: &Path, server: &str) -> PathBuf {
    let name = ca_sync_protocol::content_hash(server.as_bytes());
    data_dir.join("keychain").join(name)
}

fn store_secret_tool(server: &str, token: &str) -> Result<(), String> {
    let mut child = Command::new("secret-tool")
        .args(["store", "--label", "contractor-app", "server", server])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(stdin) = child.stdin.as_mut() {
        use std::io::Write;
        stdin.write_all(token.as_bytes()).map_err(|e| e.to_string())?;
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("secret-tool store failed".into())
    }
}

fn load_secret_tool(server: &str) -> Result<Option<String>, String> {
    let output = Command::new("secret-tool")
        .args(["lookup", "server", server])
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(Some(String::from_utf8_lossy(&output.stdout).trim().to_string()))
    } else {
        Ok(None)
    }
}
