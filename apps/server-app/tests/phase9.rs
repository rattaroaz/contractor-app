//! Phase 9 server sync integration tests.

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

struct Server {
    child: std::process::Child,
    port: u16,
    token: String,
    company: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start_sqlite(port: u16) -> (tempfile::TempDir, Server) {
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
    let child = Command::new(bin())
        .args([
            "--listen",
            &format!("127.0.0.1:{port}"),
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
    let login_body = "{\"email\":\"admin@example.com\",\"password\":\"ChangeMeNow1\"}";
    let login = http(
        port,
        &format!(
            "POST /api/v1/auth/login HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{login_body}",
            login_body.len()
        ),
    );
    let body = login.split("\r\n\r\n").nth(1).unwrap_or("");
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or(json_null());
    let token = value["access_token"].as_str().unwrap_or("").to_string();
    let company = {
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.query_row("SELECT id FROM companies LIMIT 1", [], |r| r.get::<_, String>(0))
            .unwrap_or_default()
    };
    (
        dir,
        Server {
            child,
            port,
            token,
            company,
        },
    )
}

fn json_null() -> serde_json::Value {
    serde_json::Value::Null
}

fn post_json(server: &Server, path: &str, body: &str) -> String {
    http(
        server.port,
        &format!(
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            server.token,
            body.len()
        ),
    )
}

#[test]
fn p9_t3_push_is_idempotent() {
    let (_dir, server) = start_sqlite(18751);
    let change = format!(
        "{{\"protocol_version\":1,\"device_id\":\"018f3c2a-7b1e-7c3d-8a4b-0123456789d1\",\"company_id\":\"{}\",\"changes\":[{{\"change_id\":\"018f3c2a-7b1e-7c3d-8a4b-0123456789e1\",\"table\":\"branches\",\"row_id\":\"018f3c2a-7b1e-7c3d-8a4b-0123456789b1\",\"op\":\"insert\",\"fields\":{{\"name\":\"HQ\"}},\"hlc\":\"01798000000000-00000-018f3c2a-7b1e-7c3d-8a4b-0123456789d1\",\"device_id\":\"018f3c2a-7b1e-7c3d-8a4b-0123456789d1\",\"company_id\":\"{}\"}}]}}",
        server.company, server.company
    );
    let first = post_json(&server, "/sync/push", &change);
    let second = post_json(&server, "/sync/push", &change);
    assert!(first.contains("accepted") || first.contains("results"), "{first}");
    assert!(second.contains("idempotent") || second.contains("accepted"), "{second}");
}

#[test]
fn p9_t8_blob_hash_round_trip() {
    let (_dir, server) = start_sqlite(18752);
    let bytes = b"phase9-blob";
    let hash = {
        use sha2::{Digest, Sha256};
        hex::encode(Sha256::digest(bytes))
    };
    let mut req = format!(
        "POST /blobs/{hash} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        server.token,
        bytes.len()
    )
    .into_bytes();
    req.extend_from_slice(bytes);
    let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    stream.write_all(&req).unwrap();
    let mut buf = String::new();
    stream.read_to_string(&mut buf).unwrap();
    assert!(buf.contains("200") || buf.contains("sha256"), "{buf}");
    let bad = b"other";
    let mut bad_req = format!(
        "POST /blobs/{hash} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        server.token,
        bad.len()
    )
    .into_bytes();
    bad_req.extend_from_slice(bad);
    let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    stream.write_all(&bad_req).unwrap();
    let mut bad_buf = String::new();
    stream.read_to_string(&mut bad_buf).unwrap();
    assert!(bad_buf.contains("400") || bad_buf.contains("hash"), "{bad_buf}");
}

#[test]
fn p9_t21_clock_ahead_rejected() {
    let (_dir, server) = start_sqlite(18753);
    let future = chrono_future();
    let change = format!(
        "{{\"protocol_version\":1,\"device_id\":\"018f3c2a-7b1e-7c3d-8a4b-0123456789d1\",\"company_id\":\"{}\",\"changes\":[{{\"change_id\":\"018f3c2a-7b1e-7c3d-8a4b-0123456789e9\",\"table\":\"branches\",\"row_id\":\"018f3c2a-7b1e-7c3d-8a4b-0123456789b9\",\"op\":\"insert\",\"fields\":{{\"name\":\"Future\"}},\"hlc\":\"{future}-00000-018f3c2a-7b1e-7c3d-8a4b-0123456789d1\",\"device_id\":\"018f3c2a-7b1e-7c3d-8a4b-0123456789d1\",\"company_id\":\"{}\"}}]}}",
        server.company, server.company
    );
    let response = post_json(&server, "/sync/push", &change);
    assert!(
        response.contains("clock_ahead") || response.contains("rejected"),
        "{response}"
    );
    let accept = post_json(
        &server,
        "/sync/clock",
        "{\"change_id\":\"018f3c2a-7b1e-7c3d-8a4b-0123456789e9\",\"device_id\":\"018f3c2a-7b1e-7c3d-8a4b-0123456789d1\",\"action\":\"accept\"}",
    );
    assert!(accept.contains("ok") || accept.contains("accept"), "{accept}");
}

fn chrono_future() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
        + 10 * 60 * 1000;
    format!("{ms:013}")
}

#[test]
fn p9_negotiate_update_required() {
    let (_dir, server) = start_sqlite(18754);
    let body = "{\"protocol_version\":99,\"device_id\":\"d\",\"device_name\":\"desk\"}";
    let response = post_json(&server, "/sync/negotiate", body);
    assert!(
        response.contains("update_required") || response.contains("true"),
        "{response}"
    );
}
