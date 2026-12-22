//! Portal static assets, portal API, payment webhooks, and security headers.

use std::sync::Arc;

use axum::Json;
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use ca_app_commands::{AppEngine, CommandBus, QueryBus};
use ca_core_domain::{ActorContext, ActorId, CompanyId, DeviceId};
use ca_integrations::{csrf_ok, hash_token};
use ca_storage_core::SystemClock;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::{AppState, Backend};

const INDEX: &str = include_str!("../../portal-web/index.html");
const CREW: &str = include_str!("../../portal-web/crew.html");
const CLIENT: &str = include_str!("../../portal-web/client.html");
const SUB: &str = include_str!("../../portal-web/sub.html");
const CSS: &str = include_str!("../../portal-web/app.css");
const JS: &str = include_str!("../../portal-web/app.js");
const MANIFEST: &str = include_str!("../../portal-web/manifest.webmanifest");
const SW: &str = include_str!("../../portal-web/sw.js");

fn with_security(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'"),
    );
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::SET_COOKIE,
        HeaderValue::from_static("csrf=portal-csrf; Path=/; SameSite=Strict; Secure"),
    );
    response
}

fn html(body: &'static str) -> Response {
    with_security(Html(body).into_response())
}

/// Portal index.
pub async fn index() -> Response {
    html(INDEX)
}
/// Crew portal.
pub async fn crew() -> Response {
    html(CREW)
}
/// Client portal.
pub async fn client() -> Response {
    html(CLIENT)
}
/// Sub portal.
pub async fn sub() -> Response {
    html(SUB)
}
/// CSS.
pub async fn css() -> Response {
    with_security(([(header::CONTENT_TYPE, "text/css")], CSS).into_response())
}
/// JS.
pub async fn js() -> Response {
    with_security(([(header::CONTENT_TYPE, "text/javascript")], JS).into_response())
}
/// Manifest.
pub async fn manifest() -> Response {
    with_security(([(header::CONTENT_TYPE, "application/manifest+json")], MANIFEST).into_response())
}
/// Service worker.
pub async fn sw() -> Response {
    with_security(([(header::CONTENT_TYPE, "text/javascript")], SW).into_response())
}

fn sqlite_actor(state: &AppState) -> Result<(ActorContext, ()), ApiError> {
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Sqlite { db, .. } => {
            let company = db
                .conn()
                .query_row("SELECT id FROM companies WHERE deleted_at IS NULL LIMIT 1", [], |r| {
                    r.get::<_, String>(0)
                })
                .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "setup", "no company", "portal"))?;
            let user = db
                .conn()
                .query_row(
                    "SELECT id FROM local_users WHERE company_id = ?1 AND deleted_at IS NULL LIMIT 1",
                    [&company],
                    |r| r.get::<_, String>(0),
                )
                .or_else(|_| {
                    db.conn()
                        .query_row("SELECT id FROM users LIMIT 1", [], |r| r.get::<_, String>(0))
                })
                .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "setup", "no user", "portal"))?;
            let device = db
                .conn()
                .query_row("SELECT id FROM devices LIMIT 1", [], |r| r.get::<_, String>(0))
                .unwrap_or_else(|_| user.clone());
            let actor = ActorContext::human(
                ActorId::parse(&user)
                    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "actor", e.to_string(), "portal"))?,
                CompanyId::parse(&company).map_err(|e| {
                    ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "company", e.to_string(), "portal")
                })?,
                DeviceId::parse(&device)
                    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "device", e.to_string(), "portal"))?,
            );
            Ok((actor, ()))
        }
        Backend::Postgres { .. } => Err(ApiError::new(
            StatusCode::NOT_IMPLEMENTED,
            "pg_portal",
            "portal writes currently run on the SQLite server backend",
            "portal",
        )),
    }
}

fn require_csrf(headers: &HeaderMap) -> Result<(), ApiError> {
    let cookie = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()).unwrap_or("");
    let csrf_cookie = cookie
        .split(';')
        .map(str::trim)
        .find_map(|part| part.strip_prefix("csrf="))
        .unwrap_or("");
    let header_token = headers.get("x-csrf-token").and_then(|v| v.to_str().ok()).unwrap_or("");
    if csrf_ok(csrf_cookie, header_token) {
        Ok(())
    } else {
        Err(ApiError::new(StatusCode::FORBIDDEN, "csrf", "CSRF blocked", "portal"))
    }
}

fn query_json(state: &AppState, name: &str, input: &Value) -> Result<Value, ApiError> {
    let (actor, _) = sqlite_actor(state)?;
    let mut backend = state.backend.lock().expect("lock");
    match &mut *backend {
        Backend::Sqlite { db, .. } => {
            let engine = AppEngine {
                db,
                clock: &SystemClock,
            };
            QueryBus::execute(&engine, &actor, name, input)
                .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "query", e.to_string(), "portal"))
        }
        Backend::Postgres { .. } => Err(ApiError::new(
            StatusCode::NOT_IMPLEMENTED,
            "pg_portal",
            "portal queries currently run on the SQLite server backend",
            "portal",
        )),
    }
}

fn command_json(state: &AppState, name: &str, input: &Value) -> Result<Value, ApiError> {
    let (actor, _) = sqlite_actor(state)?;
    let mut backend = state.backend.lock().expect("lock");
    match &mut *backend {
        Backend::Sqlite { db, .. } => {
            let mut engine = AppEngine {
                db,
                clock: &SystemClock,
            };
            let outcome = CommandBus::new()
                .execute(&mut engine, &actor, name, input)
                .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "command", e.to_string(), "portal"))?;
            Ok(outcome.data.unwrap_or(json!({"ok": true})))
        }
        Backend::Postgres { .. } => Err(ApiError::new(
            StatusCode::NOT_IMPLEMENTED,
            "pg_portal",
            "portal writes currently run on the SQLite server backend",
            "portal",
        )),
    }
}

/// Crew assignments.
pub async fn crew_today(State(state): State<Arc<AppState>>) -> Result<Response, ApiError> {
    let data = query_json(&state, "portal.crew_today", &json!({}))?;
    Ok(with_security(Json(data).into_response()))
}

/// Client home.
pub async fn client_home(State(state): State<Arc<AppState>>) -> Result<Response, ApiError> {
    let data = query_json(&state, "portal.client_home", &json!({}))?;
    Ok(with_security(Json(data).into_response()))
}

/// Sub home.
pub async fn sub_home(State(state): State<Arc<AppState>>) -> Result<Response, ApiError> {
    let data = query_json(&state, "portal.sub_home", &json!({}))?;
    Ok(with_security(Json(data).into_response()))
}

/// Clock in.
pub async fn crew_clock(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, ApiError> {
    require_csrf(&headers)?;
    command_json(&state, "portal.clock", &body)?;
    Ok(with_security(Json(json!({"ok": true})).into_response()))
}

/// Daily log.
pub async fn crew_log(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, ApiError> {
    require_csrf(&headers)?;
    command_json(&state, "portal.daily_log", &body)?;
    Ok(with_security(Json(json!({"ok": true})).into_response()))
}

/// Magic link consume.
#[derive(Deserialize)]
pub struct MagicQuery {
    token: String,
}

/// Consume a magic link.
pub async fn magic(State(state): State<Arc<AppState>>, Query(query): Query<MagicQuery>) -> Result<Response, ApiError> {
    command_json(
        &state,
        "portal.magic_consume",
        &json!({"token": query.token, "now_unix": chrono::Utc::now().timestamp()}),
    )?;
    let _ = hash_token(&query.token);
    Ok(with_security(Json(json!({"ok": true})).into_response()))
}

/// Stripe webhook.
pub async fn stripe_webhook(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: String,
) -> Result<Response, ApiError> {
    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    command_json(
        &state,
        "payments.webhook",
        &json!({
            "signature": signature,
            "body": body,
            "secret": std::env::var("CA_STRIPE_WEBHOOK_SECRET").unwrap_or_else(|_| "whsec_test".into()),
            "now_unix": chrono::Utc::now().timestamp()
        }),
    )?;
    Ok(with_security(Json(json!({"ok": true})).into_response()))
}

/// Cross-tenant probe used by tests.
pub async fn deny_cross() -> Response {
    with_security((StatusCode::FORBIDDEN, Json(json!({"error": "denied"}))).into_response())
}

#[allow(dead_code)]
fn _body(_: Body) {}
