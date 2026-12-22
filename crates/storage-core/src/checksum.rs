//! Canonical checksum serialization for cross-backend verification (P8-09, P8-23).

use serde_json::Value;
use sha2::{Digest, Sha256};

/// Encode one field using the canonical checksum rules.
pub fn canonical_field(value: &Value) -> String {
    match value {
        Value::Null => "null:".into(),
        Value::Bool(flag) => format!("bool:{}", if *flag { "true" } else { "false" }),
        Value::Number(number) => {
            if let Some(int) = number.as_i64() {
                format!("int:{int}")
            } else if let Some(uint) = number.as_u64() {
                format!("int:{uint}")
            } else {
                format!("dec:{}", canonical_decimal(&number.to_string()))
            }
        }
        Value::String(text) => {
            if looks_like_uuid(text) {
                format!("uuid:{}", text.to_ascii_lowercase())
            } else if looks_like_timestamp(text) {
                format!("ts:{}", canonical_timestamp(text))
            } else {
                format!("str:{text}")
            }
        }
        Value::Array(_) | Value::Object(_) => format!("json:{}", canonical_json(value)),
    }
}

/// Canonical JSON: sorted keys, no insignificant whitespace.
pub fn canonical_json(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<_> = map.keys().cloned().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .into_iter()
                .map(|key| {
                    format!(
                        "{}:{}",
                        serde_json::to_string(&key).unwrap_or_default(),
                        canonical_json(&map[&key])
                    )
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(canonical_json).collect();
            format!("[{}]", parts.join(","))
        }
        other => serde_json::to_string(other).unwrap_or_else(|_| "null".into()),
    }
}

/// SHA-256 hex of canonical row encodings joined by newlines, rows ordered by canonical id.
pub fn table_checksum(rows: &[Value]) -> String {
    let mut encoded: Vec<String> = rows.iter().map(canonical_row).collect();
    encoded.sort();
    let mut hasher = Sha256::new();
    for row in encoded {
        hasher.update(row.as_bytes());
        hasher.update(b"\n");
    }
    hex_encode(&hasher.finalize())
}

/// Canonical encoding of one object row.
pub fn canonical_row(value: &Value) -> String {
    let Some(map) = value.as_object() else {
        return canonical_field(value);
    };
    let mut keys: Vec<_> = map.keys().cloned().collect();
    keys.sort();
    keys.into_iter()
        .map(|key| format!("{key}={}", canonical_field(&map[&key])))
        .collect::<Vec<_>>()
        .join("|")
}

fn looks_like_uuid(text: &str) -> bool {
    text.len() == 36 && text.chars().filter(|c| *c == '-').count() == 4
}

fn looks_like_timestamp(text: &str) -> bool {
    text.len() >= 20 && text.contains('T') && (text.ends_with('Z') || text.contains('+'))
}

fn canonical_timestamp(text: &str) -> String {
    if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(text) {
        parsed
            .with_timezone(&chrono::Utc)
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    } else {
        text.to_string()
    }
}

fn canonical_decimal(text: &str) -> String {
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}
