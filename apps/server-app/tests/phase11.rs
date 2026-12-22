//! Phase 11 server hardening and release-artifact smoke tests.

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

fn http(port: u16, req: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    stream.write_all(req.as_bytes()).unwrap();
    let mut buf = String::new();
    let _ = stream.read_to_string(&mut buf);
    buf
}

#[test]
fn p11_17_security_headers_and_version() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("server.sqlite");
    let data = dir.path().join("data");
    let boot = Command::new(bin())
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
    assert!(boot.success());
    let port = 18751;
    let mut child = Command::new(bin())
        .args([
            "--backend",
            "sqlite",
            "--database",
            db.to_str().unwrap(),
            "--data-dir",
            data.to_str().unwrap(),
            "--listen",
            &format!("127.0.0.1:{port}"),
            "serve",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut body = String::new();
    for _ in 0..40 {
        thread::sleep(Duration::from_millis(100));
        body = http(
            port,
            "GET /healthz HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
        );
        if body.contains("ok") {
            break;
        }
    }
    let version = http(
        port,
        "GET /version HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    );
    let _ = child.kill();
    let _ = child.wait();
    assert!(
        body.to_ascii_lowercase().contains("x-content-type-options: nosniff"),
        "{body}"
    );
    assert!(body.to_ascii_lowercase().contains("x-frame-options: deny"), "{body}");
    assert!(version.contains("1.1.0"), "{version}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&db).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "database file mode {mode:o}");
    }
}

#[test]
fn p11_g3_verify_audit_command() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("server.sqlite");
    let data = dir.path().join("data");
    let boot = Command::new(bin())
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
    assert!(boot.success());
    let out = Command::new(bin())
        .args([
            "--backend",
            "sqlite",
            "--database",
            db.to_str().unwrap(),
            "--data-dir",
            data.to_str().unwrap(),
            "verify-audit",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}
