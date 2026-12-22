//! Phase 8 auth, TOTP, SSRF, and hash-chain tests.

use ca_security::{
    HookTarget, PasswordPolicy, chain_hash, classify_hook_url, hash_password, totp_at, verify_chain, verify_password,
    verify_totp,
};

#[test]
fn p8_t4_password_hash_and_verify() {
    let hash = hash_password("correct horse battery", &PasswordPolicy::default()).unwrap();
    assert!(verify_password("correct horse battery", &hash));
    assert!(!verify_password("wrong password!!", &hash));
    assert!(hash_password("short", &PasswordPolicy::default()).is_err());
}

#[test]
fn p8_t4_totp_round_trip() {
    let secret = b"12345678901234567890";
    let code = totp_at(secret, 1_798_000_000);
    assert!(verify_totp(secret, &code, 1_798_000_000));
    assert!(!verify_totp(secret, "000000", 1_798_000_000));
}

#[test]
fn p8_t6_hash_chain_detects_tampering() {
    let h1 = chain_hash("", "login|r1|{}");
    let h2 = chain_hash(&h1, "export|r2|{}");
    let ok = vec![
        ("".into(), h1.clone(), "login|r1|{}".into()),
        (h1.clone(), h2.clone(), "export|r2|{}".into()),
    ];
    assert!(verify_chain(&ok));
    let bad = vec![
        ("".into(), h1, "login|r1|{}".into()),
        ("nope".into(), h2, "export|r2|{}".into()),
    ];
    assert!(!verify_chain(&bad));
}

#[test]
fn p8_t16_ssrf_blocks_private_and_requires_https() {
    assert_eq!(
        classify_hook_url("http://127.0.0.1:9/hook", false),
        HookTarget::Localhost
    );
    assert!(matches!(
        classify_hook_url("http://example.com/hook", false),
        HookTarget::Rejected(_)
    ));
    assert!(matches!(
        classify_hook_url("https://10.0.0.8/hook", false),
        HookTarget::Rejected(_)
    ));
    assert_eq!(
        classify_hook_url("https://example.com/hook", false),
        HookTarget::Allowed
    );
}
