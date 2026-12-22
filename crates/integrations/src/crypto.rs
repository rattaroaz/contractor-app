//! Server-managed credential encryption. Ciphertext never contains the secret.

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

fn kek(secret: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"contractor-app-integration-kek-v1");
    hasher.update(secret.as_bytes());
    hasher.finalize().into()
}

fn stream(key: &[u8; 32], nonce: &[u8], len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut counter = 0u64;
    while out.len() < len {
        let mut hasher = Sha256::new();
        hasher.update(key);
        hasher.update(nonce);
        hasher.update(counter.to_le_bytes());
        out.extend_from_slice(&hasher.finalize());
        counter += 1;
    }
    out.truncate(len);
    out
}

fn mac(key: &[u8; 32], nonce: &[u8], cipher: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"mac");
    hasher.update(key);
    hasher.update(nonce);
    hasher.update(cipher);
    hasher.finalize().into()
}

fn xor(data: &[u8], keystream: &[u8]) -> Vec<u8> {
    data.iter().zip(keystream.iter()).map(|(a, b)| a ^ b).collect()
}

fn to_hex(bytes: &[u8]) -> String {
    hex::encode(bytes)
}

fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    hex::decode(text).map_err(|e| e.to_string())
}

/// Encrypt `plain` with a server-managed key. Stored as hex envelope.
pub fn encrypt_secret(server_key: &str, plain: &str) -> Result<String, String> {
    let kek = kek(server_key);
    let nonce_src = Sha256::digest(format!("{server_key}:{plain}:{}", to_hex(&kek)).as_bytes());
    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&nonce_src[..16]);
    let dek_src = Sha256::digest([kek.as_slice(), nonce.as_slice(), plain.as_bytes()].concat());
    let mut dek = [0u8; 32];
    dek.copy_from_slice(&dek_src);
    let cipher = xor(plain.as_bytes(), &stream(&dek, &nonce, plain.len()));
    let wrapped = xor(&dek, &stream(&kek, &nonce, 32));
    let tag = mac(&kek, &nonce, &cipher);
    Ok(format!(
        "v1:{}:{}:{}:{}",
        to_hex(&nonce),
        to_hex(&wrapped),
        to_hex(&cipher),
        to_hex(&tag)
    ))
}

/// Decrypt an envelope produced by [`encrypt_secret`].
pub fn decrypt_secret(server_key: &str, envelope: &str) -> Result<String, String> {
    let parts: Vec<&str> = envelope.split(':').collect();
    if parts.len() != 5 || parts[0] != "v1" {
        return Err("invalid envelope".into());
    }
    let nonce = from_hex(parts[1])?;
    let wrapped = from_hex(parts[2])?;
    let cipher = from_hex(parts[3])?;
    let tag = from_hex(parts[4])?;
    let kek = kek(server_key);
    let expect = mac(&kek, &nonce, &cipher);
    if tag.ct_eq(&expect).unwrap_u8() != 1 {
        return Err("envelope authentication failed".into());
    }
    let dek_bytes = xor(&wrapped, &stream(&kek, &nonce, 32));
    let mut dek = [0u8; 32];
    dek.copy_from_slice(&dek_bytes);
    let plain = xor(&cipher, &stream(&dek, &nonce, cipher.len()));
    String::from_utf8(plain).map_err(|e| e.to_string())
}

/// SHA-256 fingerprint of a secret, safe to log.
pub fn secret_fingerprint(plain: &str) -> String {
    hex::encode(Sha256::digest(plain.as_bytes()))
}

/// Replace known secret values in `text`.
pub fn redact_secrets(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_string();
    for secret in secrets {
        if !secret.is_empty() {
            out = out.replace(secret, "[redacted]");
        }
    }
    out
}
