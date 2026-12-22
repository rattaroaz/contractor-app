//! Envelope encryption for TIN and other secrets stored in SQLite.

use sha2::{Digest, Sha256};

use crate::FileError;

fn kek(secret: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"contractor-app-tin-kek-v1");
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

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Result<Vec<u8>, FileError> {
    if !text.len().is_multiple_of(2) {
        return Err(FileError::Io("invalid envelope hex".into()));
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).map_err(|e| FileError::Io(e.to_string())))
        .collect()
}

/// Last four digits of a TIN, or empty.
pub fn last4(tin: &str) -> String {
    let digits: String = tin.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 4 {
        digits[digits.len() - 4..].to_string()
    } else {
        digits
    }
}

/// Encrypt `plain` with a data key wrapped by `secret`. Stored as hex.
pub fn encrypt_envelope(secret: &str, plain: &str) -> Result<String, FileError> {
    let kek = kek(secret);
    let nonce_src = Sha256::digest(format!("{secret}:{plain}:{}", hex(&kek)).as_bytes());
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
        hex(&nonce),
        hex(&wrapped),
        hex(&cipher),
        hex(&tag)
    ))
}

/// Decrypt an envelope produced by [`encrypt_envelope`].
pub fn decrypt_envelope(secret: &str, envelope: &str) -> Result<String, FileError> {
    let parts: Vec<&str> = envelope.split(':').collect();
    if parts.len() != 5 || parts[0] != "v1" {
        return Err(FileError::Io("invalid envelope".into()));
    }
    let nonce = unhex(parts[1])?;
    let wrapped = unhex(parts[2])?;
    let cipher = unhex(parts[3])?;
    let tag = unhex(parts[4])?;
    let kek = kek(secret);
    let expect = mac(&kek, &nonce, &cipher);
    if tag != expect {
        return Err(FileError::Io("envelope authentication failed".into()));
    }
    let dek_bytes = xor(&wrapped, &stream(&kek, &nonce, 32));
    let mut dek = [0u8; 32];
    dek.copy_from_slice(&dek_bytes);
    let plain = xor(&cipher, &stream(&dek, &nonce, cipher.len()));
    String::from_utf8(plain).map_err(|e| FileError::Io(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_round_trip_hides_tin() {
        let env = encrypt_envelope("install-secret", "12-3456789").unwrap();
        assert!(!env.contains("3456789"));
        assert_eq!(decrypt_envelope("install-secret", &env).unwrap(), "12-3456789");
        assert_eq!(last4("12-3456789"), "6789");
    }
}
