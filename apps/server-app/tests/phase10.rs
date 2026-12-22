//! Phase 10 server portal and webhook smoke tests.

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
fn p10_server_serves_portals_and_blocks_csrf() {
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
    let port = 18742;
    let mut child = Command::new(bin())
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
    thread::sleep(Duration::from_millis(800));
    let crew = http(
        port,
        "GET /portal/crew HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    );
    let client = http(
        port,
        "GET /portal/client HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    );
    let sub = http(
        port,
        "GET /portal/sub HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    );
    let csrf = http(
        port,
        "POST /portal/api/crew/clock HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
    );
    let _ = child.kill();
    let _ = child.wait();
    assert!(crew.contains("Today's assignments"), "{crew}");
    assert!(client.contains("Your project"), "{client}");
    assert!(sub.contains("Work orders"), "{sub}");
    assert!(
        csrf.contains("403") || csrf.contains("CSRF") || csrf.contains("csrf"),
        "{csrf}"
    );
}
