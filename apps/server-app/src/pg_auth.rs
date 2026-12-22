//! PostgreSQL login against the migrated auth tables.

use axum::Json;
use axum::http::StatusCode;
use ca_security::{hash_secret, new_token, verify_password};
use serde_json::{Value, json};

use crate::error::ApiError;

/// Login on the PostgreSQL backend.
pub async fn login_pool(
    pool: &sqlx::PgPool,
    email: &str,
    password: &str,
    request_id: &str,
) -> Result<Json<Value>, ApiError> {
    let email = email.trim().to_ascii_lowercase();
    let pool = pool.clone();
    let row: Option<(String, String, bool)> =
        sqlx::query_as("SELECT id::text, password_hash, is_active FROM users WHERE email_normalized = $1")
            .bind(&email)
            .fetch_optional(&pool)
            .await
            .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e.to_string(), request_id))?;
    let Some((user_id, stored, active)) = row else {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "invalid credentials",
            request_id,
        ));
    };
    if !active || !verify_password(password, &stored) {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "invalid credentials",
            request_id,
        ));
    }
    let access = new_token();
    let refresh = new_token();
    let device_id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO access_tokens (id, user_id, company_id, token_hash, device_id, expires_at, created_at)
         SELECT $1, $2, m.company_id, $3, $4, now() + interval '15 minutes', now()
         FROM user_company_memberships m WHERE m.user_id = $2 ORDER BY m.company_id LIMIT 1",
    )
    .bind(uuid::Uuid::now_v7().to_string())
    .bind(&user_id)
    .bind(hash_secret(&access))
    .bind(device_id.to_string())
    .execute(&pool)
    .await
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e.to_string(), request_id))?;
    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, token_hash, device_id, expires_at, created_at)
         VALUES ($1, $2, $3, $4, now() + interval '14 days', now())",
    )
    .bind(uuid::Uuid::now_v7().to_string())
    .bind(&user_id)
    .bind(hash_secret(&refresh))
    .bind(device_id.to_string())
    .execute(&pool)
    .await
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e.to_string(), request_id))?;
    Ok(Json(json!({
        "access_token": access,
        "refresh_token": refresh,
        "token_type": "Bearer",
        "expires_in": 900,
        "device_id": device_id.to_string(),
        "user_id": user_id
    })))
}
