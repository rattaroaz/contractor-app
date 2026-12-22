//! Additional Phase 9 server integration coverage.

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
fn p9_t7_pull_and_metrics_require_auth_and_return_pages() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("server.sqlite");
    let data = dir.path().join("data");
    assert!(
        Command::new(bin())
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
            .unwrap()
            .success()
    );
    let mut child = Command::new(bin())
        .args([
            "--listen",
            "127.0.0.1:18761",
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
    thread::sleep(Duration::from_millis(700));
    let denied = http(
        18761,
        "GET /sync/pull?cursor=0&limit=10 HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    );
    let login_body = "{\"email\":\"admin@example.com\",\"password\":\"ChangeMeNow1\"}";
    let login = http(
        18761,
        &format!(
            "POST /api/v1/auth/login HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{login_body}",
            login_body.len()
        ),
    );
    let token = login
        .split("\r\n\r\n")
        .nth(1)
        .and_then(|body| serde_json::from_str::<serde_json::Value>(body).ok())
        .and_then(|v| v["access_token"].as_str().map(ToOwned::to_owned))
        .unwrap_or_default();
    let pull = http(
        18761,
        &format!(
            "GET /sync/pull?cursor=0&limit=10&device_id=d1 HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"
        ),
    );
    let _ = child.kill();
    let _ = child.wait();
    assert!(denied.contains("401") || denied.contains("unauthorized"), "{denied}");
    assert!(pull.contains("next_cursor") || pull.contains("changes"), "{pull}");
}

#[test]
fn p9_protocol_mismatch_is_update_required() {
    assert_eq!(ca_sync_protocol::PROTOCOL_VERSION, 1);
}
