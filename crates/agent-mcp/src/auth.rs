use rand::RngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Stored token hash. The raw token is never persisted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenHash(pub String);

/// Generate a high-entropy token (hex of 32 random bytes).
pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Hash a token for storage.
pub fn hash_token(token: &str) -> TokenHash {
    TokenHash(hex::encode(Sha256::digest(token.as_bytes())))
}

/// Constant-time compare of a presented token against a stored hash.
pub fn tokens_equal(presented: &str, stored: &TokenHash) -> bool {
    let hashed = hash_token(presented);
    hashed.0.as_bytes().ct_eq(stored.0.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_compare_accepts_only_the_original_token() {
        let token = generate_token();
        let stored = hash_token(&token);
        assert!(tokens_equal(&token, &stored));
        assert!(!tokens_equal("nope", &stored));
        assert_ne!(stored.0, token);
    }
}
