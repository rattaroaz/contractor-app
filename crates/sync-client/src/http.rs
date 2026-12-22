//! Minimal HTTP/1.1 client for loopback and LAN sync.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::Value;

/// HTTP helper used by the desktop client.
pub struct HttpClient {
    /// Base URL such as `http://127.0.0.1:8742`.
    pub base: String,
    /// Bearer token.
    pub token: Option<String>,
}

/// Sync HTTP operations.
pub trait SyncHttp {
    /// GET JSON.
    fn get_json(&self, path: &str) -> Result<Value, String>;
    /// POST JSON.
    fn post_json(&self, path: &str, body: &Value) -> Result<Value, String>;
}

impl HttpClient {
    /// Create a client.
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            base: base.into(),
            token: None,
        }
    }
}

impl SyncHttp for HttpClient {
    fn get_json(&self, path: &str) -> Result<Value, String> {
        request("GET", &self.base, path, self.token.as_deref(), None)
    }

    fn post_json(&self, path: &str, body: &Value) -> Result<Value, String> {
        request("POST", &self.base, path, self.token.as_deref(), Some(body))
    }
}

/// Perform a JSON request. Only `http://` URLs are supported in this client.
pub fn request(
    method: &str,
    base: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&Value>,
) -> Result<Value, String> {
    let url = format!("{}{}", base.trim_end_matches('/'), path);
    let without = url
        .strip_prefix("http://")
        .ok_or_else(|| "only http URLs are supported".to_string())?;
    let (hostport, _) = without.split_once('/').unwrap_or((without, ""));
    let (host, port) = hostport.split_once(':').unwrap_or((hostport, "80"));
    let port: u16 = port.parse().map_err(|_| "bad port".to_string())?;
    let mut stream = TcpStream::connect((host, port)).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(Duration::from_secs(15))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(15))).ok();
    let payload = body.map(|v| v.to_string()).unwrap_or_default();
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\n");
    if let Some(token) = token {
        req.push_str(&format!("Authorization: Bearer {token}\r\n"));
    }
    if body.is_some() {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", payload.len()));
    }
    req.push_str("\r\n");
    req.push_str(&payload);
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&buf);
    let (_, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| "bad HTTP response".to_string())?;
    if text.starts_with("HTTP/1.1 4") || text.starts_with("HTTP/1.1 5") {
        return Err(body.to_string());
    }
    if body.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(body).or_else(|_| Ok(Value::String(body.to_string())))
}

/// Upload a blob and verify the hash on the server.
pub fn put_blob(base: &str, token: &str, sha256: &str, bytes: &[u8]) -> Result<(), String> {
    let url_path = format!("/blobs/{sha256}");
    let without = base
        .trim_end_matches('/')
        .strip_prefix("http://")
        .ok_or_else(|| "only http URLs are supported".to_string())?;
    let (hostport, _) = without.split_once('/').unwrap_or((without, ""));
    let (host, port) = hostport.split_once(':').unwrap_or((hostport, "80"));
    let port: u16 = port.parse().map_err(|_| "bad port".to_string())?;
    let mut stream = TcpStream::connect((host, port)).map_err(|e| e.to_string())?;
    let mut req = format!(
        "POST {url_path} HTTP/1.1\r\nHost: {hostport}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    )
    .into_bytes();
    req.extend_from_slice(bytes);
    stream.write_all(&req).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&buf);
    if text.starts_with("HTTP/1.1 2") {
        Ok(())
    } else {
        Err(text.into_owned())
    }
}
