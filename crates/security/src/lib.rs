//! Password hashing, tokens, TOTP, RBAC defaults, SSRF checks, and audit hash chains.

mod password;
mod rbac;
mod ssrf;
mod token;
mod totp;

pub use password::{PasswordPolicy, hash_password, verify_password};
pub use rbac::{SYSTEM_ROLES, field_access_for_role, permissions_for_role, role_names};
pub use ssrf::{HookTarget, classify_hook_url};
pub use token::{hash_secret, new_token, tokens_equal};
pub use totp::{totp_at, verify_totp};

/// Append `entry` to a hash chain. `prev` is the previous entry hash or empty.
pub fn chain_hash(prev: &str, entry: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(prev.as_bytes());
    hasher.update(b"|");
    hasher.update(entry.as_bytes());
    hex::encode(hasher.finalize())
}

/// Verify a sequence of `(prev_hash, entry_hash, payload)` tuples.
pub fn verify_chain(entries: &[(String, String, String)]) -> bool {
    let mut prev = String::new();
    for (stored_prev, stored_hash, payload) in entries {
        if stored_prev != &prev {
            return false;
        }
        let expected = chain_hash(&prev, payload);
        if stored_hash != &expected {
            return false;
        }
        prev = stored_hash.clone();
    }
    true
}
