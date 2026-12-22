//! RFC 6238 TOTP (HMAC-SHA1, 30 second step, 6 digits).

use hmac::{Hmac, Mac};
use sha1::Sha1;

type HmacSha1 = Hmac<Sha1>;

/// Compute a TOTP code for `unix_seconds`.
pub fn totp_at(secret: &[u8], unix_seconds: u64) -> String {
    let counter = unix_seconds / 30;
    let mut mac = HmacSha1::new_from_slice(secret).expect("hmac key");
    mac.update(&counter.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = (hash[19] & 0x0f) as usize;
    let bin = ((u32::from(hash[offset]) & 0x7f) << 24)
        | (u32::from(hash[offset + 1]) << 16)
        | (u32::from(hash[offset + 2]) << 8)
        | u32::from(hash[offset + 3]);
    format!("{:06}", bin % 1_000_000)
}

/// Verify a TOTP code with ±1 step skew.
pub fn verify_totp(secret: &[u8], code: &str, unix_seconds: u64) -> bool {
    let trimmed = code.trim();
    for skew in [0i64, -1, 1] {
        let at = unix_seconds as i64 + skew * 30;
        if at < 0 {
            continue;
        }
        if totp_at(secret, at as u64) == trimmed {
            return true;
        }
    }
    false
}
