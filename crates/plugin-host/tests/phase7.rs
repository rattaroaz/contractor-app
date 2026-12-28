//! Plugin sandbox and webhook signature tests.

use ca_plugin_host::{HostApi, Limits, Manifest, hmac_sha256_hex, run_script};
use serde_json::{Value, json};

struct Host;

impl HostApi for Host {
    fn read_record(&self, entity: &str, id: &str) -> Result<Value, String> {
        Ok(json!({"entity": entity, "id": id}))
    }
    fn stage_write(&mut self, command: &str, input: Value) -> Result<Value, String> {
        Ok(json!({"command": command, "input": input}))
    }
    fn log(&mut self, _message: &str) {}
}

fn manifest(caps: &[&str]) -> Manifest {
    Manifest {
        name: "test".into(),
        version: "1.0.0".into(),
        capabilities: caps.iter().map(|c| (*c).to_string()).collect(),
        network_hosts: vec!["127.0.0.1".into()],
        entry_points: vec!["run".into()],
    }
}

#[test]
fn p7_t10_plugin_sandbox_fuel_memory_and_capabilities() {
    let mut host = Host;
    let denied = run_script("fs_read /etc/passwd", &manifest(&[]), &mut host, &Limits::default());
    assert!(denied.unwrap_err().to_string().contains("filesystem"));
    let net = run_script(
        "http_get http://example.com",
        &manifest(&[]),
        &mut host,
        &Limits::default(),
    );
    assert!(net.unwrap_err().to_string().contains("network"));
    let looped = run_script(
        "loop forever",
        &manifest(&[]),
        &mut host,
        &Limits {
            fuel: 50,
            memory_cap: 1024,
            timeout_ms: 50,
        },
    );
    let looped_err = looped.unwrap_err().to_string();
    assert!(looped_err.contains("fuel") || looped_err.contains("timed"));
    let memory = run_script(
        "alloc 2048",
        &manifest(&[]),
        &mut host,
        &Limits {
            fuel: 100,
            memory_cap: 64,
            timeout_ms: 250,
        },
    );
    assert!(memory.unwrap_err().to_string().contains("memory"));
    let crash = run_script("crash", &manifest(&[]), &mut host, &Limits::default());
    assert!(crash.is_err());
}

#[test]
fn p7_46_rhai_scripts_are_sandboxed() {
    let mut host = Host;
    let ok = run_script(
        "let x = 2 + 3; log(\"sum\"); x",
        &manifest(&[]),
        &mut host,
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(ok.value, json!(5));
    assert_eq!(ok.logs, vec!["sum".to_string()]);
    let denied = run_script("fs_read(\"/tmp/x\")", &manifest(&[]), &mut host, &Limits::default());
    assert!(denied.unwrap_err().to_string().contains("filesystem"));
    let looped = run_script(
        "let i = 0; loop { i += 1; }",
        &manifest(&[]),
        &mut host,
        &Limits {
            fuel: 80,
            memory_cap: 1024,
            timeout_ms: 50,
        },
    );
    let err = looped.unwrap_err().to_string();
    assert!(err.contains("fuel") || err.contains("timed") || err.contains("operations"));
}

#[test]
fn webhook_hmac_is_stable() {
    let sig = hmac_sha256_hex(b"secret", b"{\"ok\":true}");
    assert_eq!(sig.len(), 64);
    assert_eq!(sig, hmac_sha256_hex(b"secret", b"{\"ok\":true}"));
}
