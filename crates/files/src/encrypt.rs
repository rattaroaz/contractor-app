//! AES-256-GCM encryption for local databases, blobs, and backups.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use rand::RngCore;

use crate::FileError;

/// Magic prefix for encrypted payloads.
pub const MAGIC: &[u8] = b"CAENC1";

/// Passphrase-derived or raw-key encryption.
pub trait BackupEncryptor {
    /// Encrypt `plain` with a key derived from `passphrase`.
    fn encrypt(&self, passphrase: &str, plain: &[u8]) -> Result<Vec<u8>, FileError>;
    /// Decrypt `cipher` with a key derived from `passphrase`.
    fn decrypt(&self, passphrase: &str, cipher: &[u8]) -> Result<Vec<u8>, FileError>;
}

/// AES-256-GCM encryptor. The passphrase is hashed to a 32-byte key.
#[derive(Debug, Default)]
pub struct AesGcmEncryptor;

impl BackupEncryptor for AesGcmEncryptor {
    fn encrypt(&self, passphrase: &str, plain: &[u8]) -> Result<Vec<u8>, FileError> {
        encrypt_bytes(&key_from_passphrase(passphrase), plain)
    }

    fn decrypt(&self, passphrase: &str, cipher: &[u8]) -> Result<Vec<u8>, FileError> {
        decrypt_bytes(&key_from_passphrase(passphrase), cipher)
    }
}

/// Deferred encryptor kept for tests that assert the old error path is gone.
#[derive(Debug, Default)]
pub struct DeferredBackupEncryptor;

impl BackupEncryptor for DeferredBackupEncryptor {
    fn encrypt(&self, passphrase: &str, plain: &[u8]) -> Result<Vec<u8>, FileError> {
        AesGcmEncryptor.encrypt(passphrase, plain)
    }

    fn decrypt(&self, passphrase: &str, cipher: &[u8]) -> Result<Vec<u8>, FileError> {
        AesGcmEncryptor.decrypt(passphrase, cipher)
    }
}

/// Derive a 32-byte key from a passphrase.
pub fn key_from_passphrase(passphrase: &str) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(b"contractor-app-local-kek-v1");
    hasher.update(passphrase.as_bytes());
    hasher.finalize().into()
}

/// Encrypt bytes with AES-256-GCM. Output is `CAENC1 || nonce(12) || ciphertext`.
pub fn encrypt_bytes(key: &[u8; 32], plain: &[u8]) -> Result<Vec<u8>, FileError> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|e| FileError::Io(e.to_string()))?;
    let mut nonce_bytes = [0u8; 12];
    rand::rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let sealed = cipher
        .encrypt(nonce, plain)
        .map_err(|_| FileError::Io("encryption failed".into()))?;
    let mut out = Vec::with_capacity(MAGIC.len() + 12 + sealed.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Decrypt bytes produced by [`encrypt_bytes`]. Plain SQLite files pass through.
pub fn decrypt_bytes(key: &[u8; 32], cipher: &[u8]) -> Result<Vec<u8>, FileError> {
    if !is_encrypted(cipher) {
        return Ok(cipher.to_vec());
    }
    if cipher.len() < MAGIC.len() + 12 + 16 {
        return Err(FileError::Io("truncated encrypted payload".into()));
    }
    let nonce = Nonce::from_slice(&cipher[MAGIC.len()..MAGIC.len() + 12]);
    let body = &cipher[MAGIC.len() + 12..];
    let aes = Aes256Gcm::new_from_slice(key).map_err(|e| FileError::Io(e.to_string()))?;
    aes.decrypt(nonce, body)
        .map_err(|_| FileError::Io("decryption failed".into()))
}

/// True when `bytes` start with the encrypted-file magic.
pub fn is_encrypted(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// Generate a random 32-byte data key.
pub fn generate_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    rand::rng().fill_bytes(&mut key);
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes_gcm_round_trip_hides_plaintext() {
        let key = generate_key();
        let cipher = encrypt_bytes(&key, b"sqlite-bytes-and-tin").unwrap();
        assert!(is_encrypted(&cipher));
        assert!(!cipher.windows(6).any(|w| w == b"sqlite"));
        assert_eq!(decrypt_bytes(&key, &cipher).unwrap(), b"sqlite-bytes-and-tin");
        let other = generate_key();
        assert!(decrypt_bytes(&other, &cipher).is_err());
    }

    #[test]
    fn passphrase_encryptor_round_trip() {
        let enc = AesGcmEncryptor;
        let cipher = enc.encrypt("correct horse", b"backup").unwrap();
        assert_eq!(enc.decrypt("correct horse", &cipher).unwrap(), b"backup");
        assert!(enc.decrypt("wrong", &cipher).is_err());
    }
}
