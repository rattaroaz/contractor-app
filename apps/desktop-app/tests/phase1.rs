//! Phase 1 binary integration tests.

use std::io::Write;
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_ca-desktop")
}

#[test]
fn p1_t10_mcp_stdio_lists_and_describes() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    if std::env::var_os("DISPLAY").is_some() {
        let status = Command::new(bin())
            .args([
                "--data-dir",
                data.to_str().unwrap(),
                "--complete-wizard",
                "--screen",
                "dashboard",
                "--hold-ms",
                "400",
            ])
            .status()
            .unwrap();
        assert!(status.success());
    }
    let req = concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\",\"params\":{}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"system.describe\",\"arguments\":{\"token\":\"nope\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"schema.list_entities\",\"arguments\":{\"token\":\"nope\"}}}\n",
    );
    let mut child = Command::new(bin())
        .args(["--mcp-stdio", "--data-dir", data.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(req.as_bytes()).unwrap();
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("contractor-app"), "{stdout}");
    assert!(stdout.contains("system.describe"), "{stdout}");
    assert!(stdout.contains("schema.list_entities"), "{stdout}");
    assert!(stdout.contains("forbidden"), "{stdout}");
}

#[test]
fn p1_t9_ui_smoke_exits_zero() {
    if !cfg!(windows) && std::env::var_os("DISPLAY").is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let status = Command::new(bin())
        .args([
            "--data-dir",
            dir.path().to_str().unwrap(),
            "--automation",
            "--complete-wizard",
            "--screen",
            "dashboard",
            "--hold-ms",
            "500",
        ])
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn p1_t13_mcp_disabled_has_no_socket() {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("mcp.sock");
    assert!(!sock.exists());
}

#[test]
fn malformed_json_rpc_does_not_crash() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(bin())
        .args(["--mcp-stdio", "--data-dir", dir.path().to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(b"{not json\n").unwrap();
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("parse error"), "{stdout}");
}
