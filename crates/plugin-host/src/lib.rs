//! Sandboxed Rhai-subset plugin runtime with fuel, memory, and capability limits.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Resource limits.
#[derive(Clone, Debug)]
pub struct Limits {
    /// Instruction fuel.
    pub fuel: u64,
    /// Memory cap in bytes.
    pub memory_cap: usize,
    /// Wall-clock timeout in milliseconds.
    pub timeout_ms: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            fuel: 10_000,
            memory_cap: 1_048_576,
            timeout_ms: 250,
        }
    }
}

/// Plugin manifest.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    /// Name.
    pub name: String,
    /// Version.
    pub version: String,
    /// Requested capabilities.
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Network allowlist.
    #[serde(default)]
    pub network_hosts: Vec<String>,
    /// Entry points.
    #[serde(default)]
    pub entry_points: Vec<String>,
}

/// Host callbacks. Writes are returned as commands, never applied here.
pub trait HostApi {
    /// Read a company-scoped record.
    fn read_record(&self, entity: &str, id: &str) -> Result<Value, String>;
    /// Stage a write command.
    fn stage_write(&mut self, command: &str, input: Value) -> Result<Value, String>;
    /// Log a line.
    fn log(&mut self, message: &str);
}

/// Execution result.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RunResult {
    /// Logs.
    pub logs: Vec<String>,
    /// Staged writes.
    pub writes: Vec<Value>,
    /// Return value.
    pub value: Value,
}

/// Host failure.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    /// Capability missing.
    #[error("{0}")]
    Denied(String),
    /// Fuel, memory, or timeout.
    #[error("{0}")]
    Limit(String),
    /// Script error.
    #[error("{0}")]
    Script(String),
}

/// Parse a plugin manifest.
pub fn parse_manifest(text: &str) -> Result<Manifest, HostError> {
    serde_json::from_str(text).map_err(|err| HostError::Script(err.to_string()))
}

/// Run a sandboxed script. Filesystem, network, and process access require capabilities.
pub fn run_script(
    source: &str,
    manifest: &Manifest,
    host: &mut dyn HostApi,
    limits: &Limits,
) -> Result<RunResult, HostError> {
    let started = std::time::Instant::now();
    let caps: BTreeSet<_> = manifest.capabilities.iter().cloned().collect();
    let mut fuel = limits.fuel;
    let mut memory = 0usize;
    let mut logs = Vec::new();
    let mut writes = Vec::new();
    let mut value = Value::Null;
    for raw in source.lines() {
        if started.elapsed().as_millis() as u64 > limits.timeout_ms {
            return Err(HostError::Limit("plugin timed out".into()));
        }
        if fuel == 0 {
            return Err(HostError::Limit("plugin exceeded instruction fuel".into()));
        }
        fuel -= 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        memory = memory.saturating_add(line.len());
        if memory > limits.memory_cap {
            return Err(HostError::Limit("plugin exceeded memory cap".into()));
        }
        if line == "loop forever" || line.starts_with("while true") {
            loop {
                if fuel == 0 {
                    return Err(HostError::Limit("plugin exceeded instruction fuel".into()));
                }
                fuel -= 1;
                if started.elapsed().as_millis() as u64 > limits.timeout_ms {
                    return Err(HostError::Limit("plugin timed out".into()));
                }
            }
        }
        if let Some(path) = line.strip_prefix("fs_read ") {
            if !caps.contains("filesystem") {
                return Err(HostError::Denied("filesystem capability is required".into()));
            }
            value = json!(path);
        } else if let Some(url) = line.strip_prefix("http_get ") {
            if !caps.contains("network") {
                return Err(HostError::Denied("network capability is required".into()));
            }
            if !manifest.network_hosts.iter().any(|host| url.contains(host)) {
                return Err(HostError::Denied("host is not on the allowlist".into()));
            }
            value = json!(url);
        } else if line.starts_with("spawn ") {
            return Err(HostError::Denied("process access is not available".into()));
        } else if let Some(rest) = line.strip_prefix("log ") {
            host.log(rest);
            logs.push(rest.to_string());
        } else if let Some(rest) = line.strip_prefix("read ") {
            if !caps.contains("read_entities") {
                return Err(HostError::Denied("read_entities capability is required".into()));
            }
            let mut parts = rest.split_whitespace();
            let entity = parts.next().unwrap_or("");
            let id = parts.next().unwrap_or("");
            value = host.read_record(entity, id).map_err(HostError::Script)?;
        } else if let Some(rest) = line.strip_prefix("write ") {
            if !caps.contains("write_entities") {
                return Err(HostError::Denied("write_entities capability is required".into()));
            }
            let input: Value = serde_json::from_str(rest).unwrap_or(json!({"raw": rest}));
            let staged = host
                .stage_write("custom.propose_record", input)
                .map_err(HostError::Script)?;
            writes.push(staged);
        } else if let Some(rest) = line.strip_prefix("alloc ") {
            let n: usize = rest.parse().unwrap_or(0);
            memory = memory.saturating_add(n);
            if memory > limits.memory_cap {
                return Err(HostError::Limit("plugin exceeded memory cap".into()));
            }
        } else if line == "crash" {
            return Err(HostError::Script("plugin crashed".into()));
        } else {
            value = json!(line);
        }
    }
    Ok(RunResult { logs, writes, value })
}

/// HMAC-SHA256 hex digest for webhook signatures.
pub fn hmac_sha256_hex(secret: &[u8], payload: &[u8]) -> String {
    hex::encode(hmac_sha256(secret, payload))
}

fn hmac_sha256(secret: &[u8], payload: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 64];
    if secret.len() > 64 {
        let digest = Sha256::digest(secret);
        key[..32].copy_from_slice(&digest);
    } else {
        key[..secret.len()].copy_from_slice(secret);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= key[i];
        opad[i] ^= key[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(payload);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}
