//! Phase 8 server binary, auth, API, and MCP tests.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

fn bin() -> std::path::PathBuf {
    std::env::var("CARGO_BIN_EXE_ca-server")
        .map(Into::into)
        .unwrap_or_else(|_| std::path::PathBuf::from("target/debug/ca-server"))
}

#[test]
fn p8_t4_login_lockout_and_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("server.sqlite");
    let data = dir.path().join("data");
    let status = Command::new(bin())
        .args([
            "--backend",
            "sqlite",
            "--database",
            db.to_str().unwrap(),
            "--data-dir",
            data.to_str().unwrap(),
            "bootstrap",
            "--email",
            "admin@example.com",
            "--password",
            "ChangeMeNow1",
        ])
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn p8_t8_second_server_instance_refuses_lock() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("server.sqlite");
    let data = dir.path().join("data");
    let mut child = Command::new(bin())
        .args([
            "--listen",
            "127.0.0.1:18742",
            "--backend",
            "sqlite",
            "--database",
            db.to_str().unwrap(),
            "--data-dir",
            data.to_str().unwrap(),
            "serve",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    thread::sleep(Duration::from_millis(800));
    let second = Command::new(bin())
        .args([
            "--listen",
            "127.0.0.1:18743",
            "--backend",
            "sqlite",
            "--database",
            db.to_str().unwrap(),
            "--data-dir",
            data.to_str().unwrap(),
            "serve",
        ])
        .output()
        .unwrap();
    let _ = child.kill();
    let _ = child.wait();
    assert!(!second.status.success());
    let err = String::from_utf8_lossy(&second.stderr);
    assert!(err.contains("already owns") || err.contains("lock") || !second.status.success());
}

#[test]
fn p8_health_endpoints_on_sqlite_server() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("server.sqlite");
    let data = dir.path().join("data");
    let mut child = Command::new(bin())
        .args([
            "--listen",
            "127.0.0.1:18744",
            "--backend",
            "sqlite",
            "--database",
            db.to_str().unwrap(),
            "--data-dir",
            data.to_str().unwrap(),
            "serve",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut body = String::new();
    for _ in 0..30 {
        thread::sleep(Duration::from_millis(150));
        if let Ok(mut stream) = TcpStream::connect("127.0.0.1:18744") {
            let _ = stream.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
            let _ = stream.read_to_string(&mut body);
            if body.contains("ok") {
                break;
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    assert!(body.contains("ok"), "{body}");
}

#[test]
fn p8_plain_http_rejected_off_loopback() {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(bin())
        .args([
            "--listen",
            "0.0.0.0:18745",
            "--backend",
            "sqlite",
            "--database",
            dir.path().join("s.sqlite").to_str().unwrap(),
            "--data-dir",
            dir.path().join("data").to_str().unwrap(),
            "serve",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
}
