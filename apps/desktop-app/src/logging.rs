//! Rolling file + stderr logging. Secrets are never written.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static LOG: Mutex<Option<File>> = Mutex::new(None);

/// Open the rolling log file.
pub fn init(logs_dir: &Path, level: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(logs_dir)?;
    let path = logs_dir.join("contractor-app.log");
    rotate_if_needed(&path)?;
    let file = OpenOptions::new().create(true).append(true).open(&path)?;
    *LOG.lock().expect("log") = Some(file);
    log(&format!("logging started level={level}"));
    Ok(path)
}

fn rotate_if_needed(path: &Path) -> std::io::Result<()> {
    if let Ok(meta) = std::fs::metadata(path)
        && meta.len() > 1_000_000
    {
        let rotated = path.with_extension("log.1");
        let _ = std::fs::rename(path, rotated);
    }
    Ok(())
}

/// Write one log line to the file and stderr. Callers must not pass secrets.
pub fn log(message: &str) {
    let redacted = redact(message);
    eprintln!("{redacted}");
    if let Ok(mut guard) = LOG.lock()
        && let Some(file) = guard.as_mut()
    {
        let _ = writeln!(file, "{redacted}");
    }
}

fn redact(message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("token") || lower.contains("password") || lower.contains("secret") {
        "[redacted log line]".into()
    } else {
        message.to_string()
    }
}
