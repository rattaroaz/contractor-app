//! Local MCP IPC over a user-restricted Unix socket. craft-ipc speaks Craft Link, not MCP JSON-RPC,
//! so Phase 1 carries MCP messages on a local socket with a token file (P1-39 fallback).

#[cfg(unix)]
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use ca_app_commands::AppEngine;
use serde_json::Value;

use crate::ToolRegistry;
use crate::stdio::{MAX_MESSAGE_BYTES, handle_bytes};

/// Discovery file written next to the data dir.
pub fn endpoint_path(data_dir: &Path) -> PathBuf {
    data_dir.join("mcp.sock")
}

/// Token file readable only by the current user.
pub fn token_path(data_dir: &Path) -> PathBuf {
    data_dir.join("mcp.token")
}

/// Handle one IPC request line using token auth.
pub fn handle_ipc_line(engine: &mut AppEngine<'_>, token: &str, line: &str) -> Option<String> {
    if line.len() > MAX_MESSAGE_BYTES {
        return Some(
            serde_json::json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"message too large"}})
                .to_string(),
        );
    }
    let registry = ToolRegistry::foundation();
    handle_bytes(&registry, engine, Some(token), line.as_bytes())
}

/// Read a presented token from a JSON-RPC tools/call or a dedicated auth field.
#[allow(dead_code)]
pub fn presented_token(line: &str) -> Option<String> {
    let value: Value = serde_json::from_str(line).ok()?;
    value
        .pointer("/params/arguments/token")
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

#[cfg(unix)]
/// Bind a Unix socket with owner-only permissions.
pub fn bind_unix(path: &Path) -> std::io::Result<std::os::unix::net::UnixListener> {
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    let listener = std::os::unix::net::UnixListener::bind(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    listener.set_nonblocking(true)?;
    Ok(listener)
}

/// Serve one accepted Unix stream.
#[cfg(unix)]
pub fn serve_stream(
    engine: &mut AppEngine<'_>,
    token: &str,
    stream: std::os::unix::net::UnixStream,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        if let Some(response) = handle_ipc_line(engine, token, line.trim_end()) {
            writeln!(writer, "{response}")?;
            writer.flush()?;
        }
    }
    Ok(())
}
