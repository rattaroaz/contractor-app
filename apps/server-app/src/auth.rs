//! Login, tokens, lockout, MFA, and bootstrap.

use ca_security::{PasswordPolicy, hash_password, hash_secret, new_token, totp_at, verify_password, verify_totp};
use ca_storage_sqlite::Db;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::error::ApiError;
use axum::http::StatusCode;

const ACCESS_TTL_SECS: i64 = 900;
const REFRESH_TTL_SECS: i64 = 60 * 60 * 24 * 14;
const LOCKOUT_AFTER: i64 = 5;

/// Bootstrap the first admin. Fails if any user exists.
pub fn bootstrap_admin(db: &Db, email: &str, password: &str, name: &str) -> Result<String, String> {
    let count: i64 = db
        .conn()
        .query_row("SELECT count(*) FROM users", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if count > 0 {
        return Err("users already exist; bootstrap is first-start only".into());
    }
    let hash = hash_password(password, &PasswordPolicy::default()).map_err(|e| e.to_string())?;
    let id = Uuid::now_v7().to_string();
    let now = now();
    db.conn()
        .execute(
            "INSERT INTO users (id, email_normalized, display_name, password_hash, is_active, mfa_enabled, created_at, password_changed_at)
             VALUES (?1, ?2, ?3, ?4, 1, 0, ?5, ?5)",
            params![id, email.trim().to_ascii_lowercase(), name, hash, now],
        )
        .map_err(|e| e.to_string())?;
    db.conn()
        .execute(
            "INSERT OR REPLACE INTO server_setup (key, value) VALUES ('bootstrapped', '1')",
            [],
        )
        .map_err(|e| e.to_string())?;
    Ok(id)
}

/// Print a one-time setup token when no users exist.
pub fn ensure_setup_token(db: &Db) -> Result<Option<String>, String> {
    let count: i64 = db
        .conn()
        .query_row("SELECT count(*) FROM users", [], |r| r.get(0))
        .unwrap_or(0);
    if count > 0 {
        return Ok(None);
    }
    let token = new_token();
    db.conn()
        .execute(
            "INSERT OR REPLACE INTO server_setup (key, value) VALUES ('setup_token_hash', ?1)",
            [hash_secret(&token)],
        )
        .map_err(|e| e.to_string())?;
    Ok(Some(token))
}

/// Login and issue tokens.
pub fn login(
    db: &Db,
    email: &str,
    password: &str,
    totp: Option<&str>,
    source_ip: &str,
    request_id: &str,
) -> Result<Value, ApiError> {
    let email = email.trim().to_ascii_lowercase();
    let row = db
        .conn()
        .query_row(
            "SELECT id, password_hash, is_active, mfa_enabled, failed_login_count, locked_until FROM users WHERE email_normalized = ?1",
            [&email],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, Option<String>>(5)?,
                ))
            },
        )
        .optional()
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e.to_string(), request_id))?;
    let Some((user_id, stored, active, mfa, failed, locked_until)) = row else {
        record_attempt(db, &email, source_ip, false, request_id);
        audit(db, None, "failed_login", request_id, source_ip, json!({"email": email}));
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "invalid credentials",
            request_id,
        ));
    };
    if let Some(until) = locked_until
        && until > now()
    {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "locked",
            "account locked",
            request_id,
        ));
    }
    if active != 1 || !verify_password(password, &stored) {
        let next = failed + 1;
        let locked = if next >= LOCKOUT_AFTER {
            Some(chrono::Utc::now() + chrono::Duration::minutes(15))
        } else {
            None
        };
        let _ = db.conn().execute(
            "UPDATE users SET failed_login_count = ?1, locked_until = ?2 WHERE id = ?3",
            params![
                next,
                locked.map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)),
                user_id
            ],
        );
        record_attempt(db, &email, source_ip, false, request_id);
        audit(
            db,
            None,
            "failed_login",
            request_id,
            source_ip,
            json!({"user_id": user_id}),
        );
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "invalid credentials",
            request_id,
        ));
    }
    if mfa == 1 {
        let secret: String = db
            .conn()
            .query_row(
                "SELECT totp_secret FROM mfa_secrets WHERE user_id = ?1",
                [&user_id],
                |r| r.get(0),
            )
            .unwrap_or_default();
        let code = totp.unwrap_or("");
        if !verify_totp(secret.as_bytes(), code, chrono::Utc::now().timestamp() as u64) {
            audit(db, None, "failed_login", request_id, source_ip, json!({"mfa": true}));
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "mfa_required",
                "MFA code required",
                request_id,
            ));
        }
    }
    let _ = db.conn().execute(
        "UPDATE users SET failed_login_count = 0, locked_until = NULL, last_login_at = ?1 WHERE id = ?2",
        params![now(), user_id],
    );
    record_attempt(db, &email, source_ip, true, request_id);
    let device_id = Uuid::now_v7().to_string();
    let company_id: String = db
        .conn()
        .query_row(
            "SELECT company_id FROM user_company_memberships WHERE user_id = ?1 ORDER BY company_id LIMIT 1",
            [&user_id],
            |r| r.get(0),
        )
        .unwrap_or_default();
    let access = new_token();
    let refresh = new_token();
    let access_exp = expiry(ACCESS_TTL_SECS);
    let refresh_exp = expiry(REFRESH_TTL_SECS);
    let _ = db.conn().execute(
        "INSERT INTO access_tokens (id, user_id, company_id, token_hash, device_id, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            Uuid::now_v7().to_string(),
            user_id,
            if company_id.is_empty() {
                user_id.clone()
            } else {
                company_id.clone()
            },
            hash_secret(&access),
            device_id,
            access_exp,
            now()
        ],
    );
    let _ = db.conn().execute(
        "INSERT INTO refresh_tokens (id, user_id, token_hash, device_id, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::now_v7().to_string(),
            user_id,
            hash_secret(&refresh),
            device_id,
            refresh_exp,
            now()
        ],
    );
    audit(
        db,
        Some(&company_id),
        "login",
        request_id,
        source_ip,
        json!({"user_id": user_id}),
    );
    Ok(json!({
        "access_token": access,
        "refresh_token": refresh,
        "token_type": "Bearer",
        "expires_in": ACCESS_TTL_SECS,
        "device_id": device_id,
        "company_id": company_id,
        "user_id": user_id
    }))
}

/// Rotate a refresh token.
pub fn refresh(db: &Db, refresh_token: &str, request_id: &str) -> Result<Value, ApiError> {
    let hash = hash_secret(refresh_token);
    let row = db
        .conn()
        .query_row(
            "SELECT id, user_id, device_id, expires_at, revoked_at FROM refresh_tokens WHERE token_hash = ?1",
            [&hash],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            },
        )
        .optional()
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e.to_string(), request_id))?;
    let Some((id, user_id, device_id, expires, revoked)) = row else {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_token",
            "invalid refresh token",
            request_id,
        ));
    };
    if revoked.is_some() || expires < now() {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_token",
            "refresh token expired or revoked",
            request_id,
        ));
    }
    let new_refresh = new_token();
    let new_id = Uuid::now_v7().to_string();
    let _ = db.conn().execute(
        "UPDATE refresh_tokens SET revoked_at = ?1, replaced_by = ?2 WHERE id = ?3",
        params![now(), new_id, id],
    );
    let _ = db.conn().execute(
        "INSERT INTO refresh_tokens (id, user_id, token_hash, device_id, expires_at, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![new_id, user_id, hash_secret(&new_refresh), device_id, expiry(REFRESH_TTL_SECS), now()],
    );
    let access = new_token();
    let company_id: String = db
        .conn()
        .query_row(
            "SELECT company_id FROM user_company_memberships WHERE user_id = ?1 ORDER BY company_id LIMIT 1",
            [&user_id],
            |r| r.get(0),
        )
        .unwrap_or_else(|_| user_id.clone());
    let _ = db.conn().execute(
        "INSERT INTO access_tokens (id, user_id, company_id, token_hash, device_id, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            Uuid::now_v7().to_string(),
            user_id,
            company_id,
            hash_secret(&access),
            device_id,
            expiry(ACCESS_TTL_SECS),
            now()
        ],
    );
    Ok(json!({
        "access_token": access,
        "refresh_token": new_refresh,
        "token_type": "Bearer",
        "expires_in": ACCESS_TTL_SECS,
        "device_id": device_id
    }))
}

/// Resolve a bearer access token.
pub fn resolve_access(db: &Db, token: &str) -> Option<(String, String, String)> {
    let hash = hash_secret(token);
    db.conn()
        .query_row(
            "SELECT user_id, company_id, device_id FROM access_tokens WHERE token_hash = ?1 AND revoked_at IS NULL AND expires_at > ?2",
            params![hash, now()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .ok()
        .flatten()
}

/// Enable TOTP MFA and return recovery codes.
pub fn enable_mfa(db: &Db, user_id: &str) -> Result<Value, String> {
    let secret = new_token();
    db.conn()
        .execute(
            "INSERT OR REPLACE INTO mfa_secrets (user_id, totp_secret, created_at) VALUES (?1, ?2, ?3)",
            params![user_id, secret, now()],
        )
        .map_err(|e| e.to_string())?;
    db.conn()
        .execute("UPDATE users SET mfa_enabled = 1 WHERE id = ?1", [user_id])
        .map_err(|e| e.to_string())?;
    let mut codes = Vec::new();
    for _ in 0..8 {
        let code = new_token()[..10].to_string();
        db.conn()
            .execute(
                "INSERT INTO mfa_recovery_codes (id, user_id, code_hash) VALUES (?1, ?2, ?3)",
                params![Uuid::now_v7().to_string(), user_id, hash_secret(&code)],
            )
            .map_err(|e| e.to_string())?;
        codes.push(code);
    }
    let current = totp_at(secret.as_bytes(), chrono::Utc::now().timestamp() as u64);
    Ok(json!({"secret": secret, "recovery_codes": codes, "sample_code": current}))
}

/// Admin password reset.
pub fn admin_reset_password(db: &Db, user_id: &str, password: &str) -> Result<(), String> {
    let hash = hash_password(password, &PasswordPolicy::default()).map_err(|e| e.to_string())?;
    db.conn()
        .execute(
            "UPDATE users SET password_hash = ?1, password_changed_at = ?2, failed_login_count = 0, locked_until = NULL WHERE id = ?3",
            params![hash, now(), user_id],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn record_attempt(db: &Db, email: &str, ip: &str, ok: bool, request_id: &str) {
    let _ = db.conn().execute(
        "INSERT INTO login_attempts (id, email_normalized, source_ip, succeeded, attempted_at, request_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![Uuid::now_v7().to_string(), email, ip, if ok { 1 } else { 0 }, now(), request_id],
    );
}

/// Append an audit event with hash chain.
pub fn audit(db: &Db, company_id: Option<&str>, kind: &str, request_id: &str, source_ip: &str, detail: Value) {
    let prev: String = db
        .conn()
        .query_row(
            "SELECT entry_hash FROM audit_events ORDER BY seq DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()
        .unwrap_or_default();
    let payload = format!("{kind}|{request_id}|{detail}");
    let entry = ca_security::chain_hash(&prev, &payload);
    let _ = db.conn().execute(
        "INSERT INTO audit_events (company_id, event_kind, actor_type, source_ip, request_id, detail_json, prev_hash, entry_hash, created_at)
         VALUES (?1, ?2, 'human', ?3, ?4, ?5, ?6, ?7, ?8)",
        params![company_id, kind, source_ip, request_id, detail.to_string(), prev, entry, now()],
    );
}

/// Load hash chain entries.
pub fn audit_chain(db: &Db) -> Vec<(String, String, String)> {
    let mut stmt = db
        .conn()
        .prepare("SELECT coalesce(prev_hash, ''), entry_hash, event_kind || '|' || request_id || '|' || detail_json FROM audit_events ORDER BY seq")
        .expect("audit");
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect()
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn expiry(secs: i64) -> String {
    (chrono::Utc::now() + chrono::Duration::seconds(secs)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
