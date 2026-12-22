//! Webhook signature verification.

use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

/// HMAC-SHA256 hex digest.
pub fn hmac_sha256_hex(secret: &[u8], payload: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC key");
    mac.update(payload);
    hex::encode(mac.finalize().into_bytes())
}

/// Constant-time compare of a hex HMAC.
pub fn verify_hmac_sha256(secret: &[u8], payload: &[u8], presented_hex: &str) -> bool {
    let expected = hmac_sha256_hex(secret, payload);
    expected.as_bytes().ct_eq(presented_hex.as_bytes()).unwrap_u8() == 1
}

/// Verify a Stripe `Stripe-Signature` header (`t=...,v1=...`) against the raw body.
/// Signed payload is `timestamp.raw_body` per https://docs.stripe.com/webhooks.
pub fn verify_stripe_signature(secret: &str, header: &str, raw_body: &str, now_unix: i64, tolerance_secs: i64) -> bool {
    let mut timestamp = None;
    let mut signatures = Vec::new();
    for part in header.split(',') {
        let mut kv = part.splitn(2, '=');
        match (kv.next(), kv.next()) {
            (Some("t"), Some(value)) => timestamp = value.parse::<i64>().ok(),
            (Some("v1"), Some(value)) => signatures.push(value.to_string()),
            _ => {}
        }
    }
    let Some(ts) = timestamp else {
        return false;
    };
    if (now_unix - ts).abs() > tolerance_secs {
        return false;
    }
    let signed = format!("{ts}.{raw_body}");
    signatures
        .iter()
        .any(|sig| verify_hmac_sha256(secret.as_bytes(), signed.as_bytes(), sig))
}

/// Build a Stripe-style signature header for tests.
pub fn sign_stripe(secret: &str, raw_body: &str, timestamp: i64) -> String {
    let signed = format!("{timestamp}.{raw_body}");
    let v1 = hmac_sha256_hex(secret.as_bytes(), signed.as_bytes());
    format!("t={timestamp},v1={v1}")
}
