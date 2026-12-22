//! Phase 11 desktop binary, MCP stdio, and upgrade-open tests.

use std::io::Write;
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_ca-desktop")
}

#[test]
fn p11_46_mcp_stdio_still_supported() {
    let dir = tempfile::tempdir().unwrap();
    let req = concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\",\"params\":{}}\n",
    );
    let mut child = Command::new(bin())
        .args(["--mcp-stdio", "--data-dir", dir.path().to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(req.as_bytes()).unwrap();
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("contractor-app"), "{stdout}");
    assert!(stdout.contains("1.1.0"), "{stdout}");
}

#[test]
fn p11_t9_desktop_mcp_rejects_invalid_utf8() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(bin())
        .args(["--mcp-stdio", "--data-dir", dir.path().to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(&[0xff, 0xfe, b'\n']).unwrap();
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success() || !out.stdout.is_empty() || out.status.code() == Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("parse error"), "{stdout}");
}

#[test]
fn p11_09_desktop_refuses_newer_schema() {
    if std::env::var_os("DISPLAY").is_none() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let status = Command::new(bin())
        .args([
            "--data-dir",
            dir.path().to_str().unwrap(),
            "--complete-wizard",
            "--screen",
            "dashboard",
            "--hold-ms",
            "300",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let db = dir.path().join("contractor.sqlite");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute(
        "INSERT INTO schema_migrations (version, name, checksum, applied_at) VALUES (99, 'future.sql', 'x', 't')",
        [],
    )
    .unwrap();
    drop(conn);
    let output = Command::new(bin())
        .args([
            "--data-dir",
            dir.path().to_str().unwrap(),
            "--automation",
            "--screen",
            "dashboard",
            "--hold-ms",
            "200",
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Upgrade Contractor App") || stderr.contains("schema 99"),
        "{stderr}"
    );
}
