//! HTTP routes: health, auth, REST, blobs, export, MCP, WebSocket.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use ca_storage_core::{Store, TenantSession};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::auth;
use crate::error::ApiError;
use crate::mcp;
use crate::state::{AppState, Backend};

/// Build the router.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/version", get(version))
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/refresh", post(refresh))
        .route("/api/v1/auth/mfa/enable", post(enable_mfa))
        .route("/api/v1/auth/password-reset", post(password_reset))
        .route("/api/v1/{entity}", get(list_entity).post(create_entity))
        .route(
            "/api/v1/{entity}/{id}",
            get(get_entity).patch(update_entity).delete(delete_entity),
        )
        .route("/api/v1/{entity}/{id}/restore", post(restore_entity))
        .route("/api/v1/blobs/{sha256}", get(get_blob).put(put_blob))
        .route("/blobs/{sha256}", get(get_blob).post(put_blob).head(head_blob))
        .route("/sync/negotiate", post(crate::sync::negotiate))
        .route("/sync/push", post(crate::sync::push))
        .route("/sync/pull", get(crate::sync::pull))
        .route("/sync/clock", post(crate::sync::clock_recover))
        .route("/sync/metrics", get(crate::sync::metrics))
        .route("/sync/migrate", post(crate::sync::migrate_upload))
        .route("/sync/verify", get(crate::sync::migrate_verify))
        .route("/api/v1/export/{format}", get(export_data))
        .route("/api/v1/audit", get(list_audit))
        .route("/api/v1/search", get(search))
        .route("/api/v1/proposals", get(list_proposals))
        .route("/api/v1/proposals/{id}/approve", post(approve_proposal))
        .route("/mcp", post(mcp_post).get(mcp_get))
        .route("/oauth/client-metadata", get(client_metadata))
        .route("/.well-known/oauth-protected-resource", get(protected_resource))
        .route("/.well-known/oauth-authorization-server", get(auth_server_meta))
        .route("/oauth/token", post(oauth_token))
        .route("/ws", get(ws_handler))
        .route("/openapi.json", get(openapi))
        .route("/portal", get(crate::portal::index))
        .route("/portal/", get(crate::portal::index))
        .route("/portal/crew", get(crate::portal::crew))
        .route("/portal/client", get(crate::portal::client))
        .route("/portal/sub", get(crate::portal::sub))
        .route("/portal/app.css", get(crate::portal::css))
        .route("/portal/app.js", get(crate::portal::js))
        .route("/portal/manifest.webmanifest", get(crate::portal::manifest))
        .route("/portal/sw.js", get(crate::portal::sw))
        .route("/portal/api/crew/today", get(crate::portal::crew_today))
        .route("/portal/api/client/home", get(crate::portal::client_home))
        .route("/portal/api/sub/home", get(crate::portal::sub_home))
        .route("/portal/api/crew/clock", post(crate::portal::crew_clock))
        .route("/portal/api/crew/log", post(crate::portal::crew_log))
        .route("/portal/magic", get(crate::portal::magic))
        .route("/portal/deny", get(crate::portal::deny_cross))
        .route("/webhooks/stripe", post(crate::portal::stripe_webhook))
        .layer(axum::extract::DefaultBodyLimit::max(1_048_576))
        .layer(middleware::from_fn(harden))
        .with_state(state)
}

async fn harden(request: axum::extract::Request, next: Next) -> Response {
    if !allow_request() {
        return (StatusCode::TOO_MANY_REQUESTS, "rate limit exceeded").into_response();
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'"),
    );
    response
}

fn allow_request() -> bool {
    static HITS: OnceLock<Mutex<HashMap<u8, (Instant, u32)>>> = OnceLock::new();
    let hits = HITS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = hits.lock().expect("rate");
    let now = Instant::now();
    let entry = map.entry(0).or_insert((now, 0));
    if now.duration_since(entry.0) > Duration::from_secs(60) {
        *entry = (now, 0);
    }
    entry.1 += 1;
    entry.1 <= 600
}

async fn healthz() -> impl IntoResponse {
    Json(json!({"status": "ok"}))
}

async fn readyz(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let mut backend = state.backend.lock().expect("lock");
    let health = match &mut *backend {
        Backend::Sqlite { store, readers, .. } => {
            let _ = readers.with_reader(|conn| {
                conn.query_row("SELECT 1", [], |r| r.get::<_, i64>(0))
                    .map_err(|e| ca_storage_core::StorageError::Engine(e.to_string()))
            });
            store.health()
        }
        Backend::Postgres { store } => store.health(),
    }
    .map_err(|e| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "not_ready", e.to_string(), "readyz"))?;
    Ok(Json(json!({
        "status": "ready",
        "schema_version": health.schema_version,
        "backend": health.backend.as_str()
    })))
}

async fn version(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let mut backend = state.backend.lock().expect("lock");
    let health = match &mut *backend {
        Backend::Sqlite { store, .. } => store.health(),
        Backend::Postgres { store } => store.health(),
    }
    .map_err(|e| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "not_ready", e.to_string(), "version"))?;
    Ok(Json(json!({
        "server_version": env!("CARGO_PKG_VERSION"),
        "protocol_version": "1",
        "schema_version": health.schema_version,
        "backend": health.backend.as_str(),
        "compatibility": "Clients must speak protocol 1. A mismatch returns update_required."
    })))
}

#[derive(Deserialize)]
struct LoginBody {
    email: String,
    password: String,
    totp: Option<String>,
}

async fn login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<LoginBody>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let ip = "127.0.0.1";
    let sqlite = {
        let backend = state.backend.lock().expect("lock");
        match &*backend {
            Backend::Sqlite { db, .. } => {
                let value = auth::login(db, &body.email, &body.password, body.totp.as_deref(), ip, &request_id)?;
                return Ok(Json(value));
            }
            Backend::Postgres { store } => store.pool().clone(),
        }
    };
    crate::pg_auth::login_pool(&sqlite, &body.email, &body.password, &request_id).await
}

#[derive(Deserialize)]
struct RefreshBody {
    refresh_token: String,
}

async fn refresh(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<RefreshBody>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Sqlite { db, .. } => Ok(Json(auth::refresh(db, &body.refresh_token, &request_id)?)),
        Backend::Postgres { .. } => Err(ApiError::new(
            StatusCode::NOT_IMPLEMENTED,
            "postgres_auth",
            "refresh is available on the SQLite backend",
            request_id,
        )),
    }
}

async fn enable_mfa(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Sqlite { db, .. } => auth::enable_mfa(db, &user.0)
            .map(Json)
            .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "mfa", e, request_id)),
        Backend::Postgres { .. } => Err(ApiError::new(
            StatusCode::NOT_IMPLEMENTED,
            "postgres_auth",
            "mfa",
            request_id,
        )),
    }
}

#[derive(Deserialize)]
struct ResetBody {
    user_id: String,
    password: String,
}

async fn password_reset(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<ResetBody>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let _user = require_user(&state, &headers, &request_id)?;
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Sqlite { db, .. } => {
            auth::admin_reset_password(db, &body.user_id, &body.password)
                .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "reset", e, &request_id))?;
            auth::audit(
                db,
                None,
                "permission_change",
                &request_id,
                "127.0.0.1",
                json!({"reset": body.user_id}),
            );
            Ok(Json(json!({"ok": true})))
        }
        Backend::Postgres { .. } => Err(ApiError::new(
            StatusCode::NOT_IMPLEMENTED,
            "postgres_auth",
            "reset",
            request_id,
        )),
    }
}

#[derive(Deserialize)]
struct ListQuery {
    limit: Option<i64>,
    offset: Option<i64>,
    sort: Option<String>,
}

async fn list_entity(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(entity): Path<String>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    authorize(&state, &user, &entity, "view", &request_id)?;
    let table = table_for(&entity);
    let mut backend = state.backend.lock().expect("lock");
    let session = session_for(&user);
    let rows = with_store(&mut backend, &session, |store| {
        store.list_table(table, query.limit.unwrap_or(50), query.offset.unwrap_or(0))
    })?;
    let _ = query.sort;
    Ok(Json(
        json!({"items": rows, "limit": query.limit.unwrap_or(50), "offset": query.offset.unwrap_or(0)}),
    ))
}

async fn get_entity(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((entity, id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    authorize(&state, &user, &entity, "view", &request_id)?;
    let table = table_for(&entity);
    let mut backend = state.backend.lock().expect("lock");
    let session = session_for(&user);
    let row = with_store(&mut backend, &session, |store| store.get_row(table, &id))?;
    match row {
        Some(value) => Ok(Json(filter_fields(&state, &user, &entity, value))),
        None => Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "not found",
            request_id,
        )),
    }
}

async fn create_entity(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(entity): Path<String>,
    Json(mut body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    authorize(&state, &user, &entity, "create", &request_id)?;
    reject_hidden_writes(&state, &user, &entity, &body, &request_id)?;
    let table = table_for(&entity).to_string();
    if body.get("id").is_none() {
        body["id"] = json!(Uuid::now_v7().to_string());
    }
    if table != "companies" {
        body["company_id"] = json!(user.1);
    }
    let mut backend = state.backend.lock().expect("lock");
    let session = session_for(&user);
    with_store(&mut backend, &session, |store| store.insert_row(&table, &body))?;
    if let Backend::Sqlite { db, .. } = &*backend {
        auth::audit(
            db,
            Some(&user.1),
            "create",
            &request_id,
            "127.0.0.1",
            json!({"table": table, "id": body["id"]}),
        );
    }
    Ok(Json(body))
}

async fn update_entity(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((entity, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    authorize(&state, &user, &entity, "edit", &request_id)?;
    reject_hidden_writes(&state, &user, &entity, &body, &request_id)?;
    let expected = body.get("row_version").and_then(|v| v.as_i64()).unwrap_or(1);
    let table = table_for(&entity);
    let mut backend = state.backend.lock().expect("lock");
    let session = session_for(&user);
    let ok = with_store(&mut backend, &session, |store| {
        store.update_row(table, &id, expected, &body)
    })?;
    if !ok {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "conflict",
            "stale row_version",
            request_id,
        ));
    }
    Ok(Json(json!({"id": id, "row_version": expected + 1})))
}

async fn delete_entity(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((entity, id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    authorize(&state, &user, &entity, "delete", &request_id)?;
    let table = table_for(&entity);
    let mut backend = state.backend.lock().expect("lock");
    let session = session_for(&user);
    let ok = with_store(&mut backend, &session, |store| store.soft_delete(table, &id))?;
    Ok(Json(json!({"deleted": ok})))
}

async fn restore_entity(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((entity, id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    authorize(&state, &user, &entity, "edit", &request_id)?;
    let table = table_for(&entity);
    let mut backend = state.backend.lock().expect("lock");
    let session = session_for(&user);
    let ok = with_store(&mut backend, &session, |store| store.restore(table, &id))?;
    Ok(Json(json!({"restored": ok})))
}

async fn put_blob(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(sha256): Path<String>,
    body: axum::body::Bytes,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let _user = require_user(&state, &headers, &request_id)?;
    if body.len() > 25 * 1024 * 1024 {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            "blob exceeds 25 MiB",
            request_id,
        ));
    }
    let dir = state.data_dir.join("blobs");
    std::fs::create_dir_all(&dir)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "io", e.to_string(), &request_id))?;
    if let Some(range) = headers.get("content-range").and_then(|v| v.to_str().ok()) {
        return resume_blob(&dir, &sha256, range, &body, &request_id);
    }
    let digest = hex::encode(Sha256::digest(&body));
    if digest != sha256 {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "hash_mismatch",
            "content hash mismatch",
            request_id,
        ));
    }
    std::fs::write(dir.join(&sha256), &body)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "io", e.to_string(), request_id))?;
    Ok(Json(json!({"sha256": sha256, "size": body.len()})))
}

fn resume_blob(
    dir: &std::path::Path,
    sha256: &str,
    range: &str,
    body: &[u8],
    request_id: &str,
) -> Result<Json<Value>, ApiError> {
    let parsed = range
        .strip_prefix("bytes ")
        .and_then(|rest| rest.split_once('/'))
        .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "range", "invalid Content-Range", request_id))?;
    let (span, total) = parsed;
    let (start, _end) = span
        .split_once('-')
        .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "range", "invalid Content-Range", request_id))?;
    let start: usize = start
        .parse()
        .map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "range", "invalid Content-Range", request_id))?;
    let total: usize = total
        .parse()
        .map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "range", "invalid Content-Range", request_id))?;
    if total > 25 * 1024 * 1024 {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            "blob exceeds 25 MiB",
            request_id,
        ));
    }
    let part = dir.join(format!("{sha256}.part"));
    let mut existing = std::fs::read(&part).unwrap_or_default();
    if existing.len() != start {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "range",
            "upload offset does not match received bytes",
            request_id,
        ));
    }
    existing.extend_from_slice(body);
    std::fs::write(&part, &existing)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "io", e.to_string(), request_id))?;
    if existing.len() < total {
        return Ok(Json(
            json!({"sha256": sha256, "received": existing.len(), "complete": false}),
        ));
    }
    let digest = hex::encode(Sha256::digest(&existing));
    if digest != sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "hash_mismatch",
            "content hash mismatch",
            request_id,
        ));
    }
    std::fs::rename(&part, dir.join(sha256))
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "io", e.to_string(), request_id))?;
    Ok(Json(
        json!({"sha256": sha256, "size": existing.len(), "complete": true}),
    ))
}

async fn head_blob(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(sha256): Path<String>,
) -> Result<StatusCode, ApiError> {
    let request_id = request_id(&headers);
    let _user = require_user(&state, &headers, &request_id)?;
    let path = state.data_dir.join("blobs").join(&sha256);
    if path.exists() {
        Ok(StatusCode::OK)
    } else {
        Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "blob not found",
            request_id,
        ))
    }
}

async fn get_blob(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(sha256): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let request_id = request_id(&headers);
    let _user = require_user(&state, &headers, &request_id)?;
    let path = state.data_dir.join("blobs").join(&sha256);
    let bytes = std::fs::read(path)
        .map_err(|_| ApiError::new(StatusCode::NOT_FOUND, "not_found", "blob not found", request_id))?;
    Ok(bytes)
}

async fn export_data(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(format): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    authorize(&state, &user, "accounts", "export", &request_id)?;
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Sqlite { db, .. } => {
            auth::audit(
                db,
                Some(&user.1),
                "export",
                &request_id,
                "127.0.0.1",
                json!({"format": format}),
            );
            let dir = state.data_dir.join("exports");
            std::fs::create_dir_all(&dir)
                .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "io", e.to_string(), &request_id))?;
            let body = match format.as_str() {
                "json" => {
                    let dest = dir.join("export.json");
                    ca_storage_sqlite::export_json(db.conn(), &dest).map_err(|e| {
                        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "export", e.to_string(), &request_id)
                    })?;
                    std::fs::read_to_string(dest).unwrap_or_else(|_| "{}".into())
                }
                "csv" => {
                    let dest = dir.join("csv");
                    ca_storage_sqlite::export_csv_tables(db.conn(), &dest).map_err(|e| {
                        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "export", e.to_string(), &request_id)
                    })?;
                    "csv export written".into()
                }
                "sql" => {
                    let dest = dir.join("export.sql");
                    ca_storage_sqlite::export_sql_dump(db.conn(), &dest).map_err(|e| {
                        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "export", e.to_string(), &request_id)
                    })?;
                    std::fs::read_to_string(dest).unwrap_or_default()
                }
                _ => {
                    return Err(ApiError::new(
                        StatusCode::BAD_REQUEST,
                        "format",
                        "use json, csv, or sql",
                        request_id,
                    ));
                }
            };
            Ok(body)
        }
        Backend::Postgres { .. } => Ok("[]".into()),
    }
}

async fn list_audit(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Sqlite { db, .. } => {
            let mut stmt = db
                .conn()
                .prepare("SELECT seq, event_kind, actor_id, subject_table, subject_id, created_at, detail_json FROM audit_events WHERE company_id IS NULL OR company_id = ?1 ORDER BY seq")
                .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e.to_string(), &request_id))?;
            let rows = stmt
                .query_map([&user.1], |r| {
                    Ok(json!({
                        "seq": r.get::<_, i64>(0)?,
                        "event_kind": r.get::<_, String>(1)?,
                        "actor_id": r.get::<_, Option<String>>(2)?,
                        "subject_table": r.get::<_, Option<String>>(3)?,
                        "subject_id": r.get::<_, Option<String>>(4)?,
                        "created_at": r.get::<_, String>(5)?,
                        "detail_json": r.get::<_, String>(6)?,
                    }))
                })
                .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e.to_string(), request_id))?;
            let items: Vec<Value> = rows.filter_map(|r| r.ok()).collect();
            Ok(Json(json!({"items": items})))
        }
        Backend::Postgres { .. } => Ok(Json(json!({"items": [] }))),
    }
}

async fn search(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    let q = query.get("q").cloned().unwrap_or_default();
    let mut backend = state.backend.lock().expect("lock");
    let session = session_for(&user);
    let rows = with_store(&mut backend, &session, |store| store.search(&q, 50))?;
    Ok(Json(json!({"items": rows})))
}

async fn list_proposals(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    let mut backend = state.backend.lock().expect("lock");
    let session = session_for(&user);
    let rows = with_store(&mut backend, &session, |store| {
        store.list_table("agent_proposals", 100, 0)
    })?;
    Ok(Json(json!({"items": rows})))
}

async fn approve_proposal(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let request_id = request_id(&headers);
    let user = require_user(&state, &headers, &request_id)?;
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Sqlite { db, .. } => {
            let clock = ca_storage_core::SystemClock;
            let mut db_mut = ca_storage_sqlite::Db::open(db.path())
                .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e.to_string(), &request_id))?;
            let actor = human_actor(&user);
            let mut engine = ca_app_commands::AppEngine {
                db: &mut db_mut,
                clock: &clock,
            };
            let result = ca_app_commands::approve_proposal(&mut engine, &actor, &id)
                .map_err(|e| ApiError::new(StatusCode::FORBIDDEN, "forbidden", e.message, request_id))?;
            Ok(Json(result))
        }
        Backend::Postgres { .. } => Err(ApiError::new(
            StatusCode::NOT_IMPLEMENTED,
            "postgres",
            "approve",
            request_id,
        )),
    }
}

async fn mcp_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: String,
) -> Result<impl IntoResponse, ApiError> {
    mcp::handle(state, headers, body).await
}

async fn mcp_get() -> impl IntoResponse {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(header::ALLOW, "POST")],
        "Streamable HTTP MCP accepts POST",
    )
}

async fn client_metadata(State(state): State<Arc<AppState>>) -> Json<Value> {
    let host = format!("http://{}", state.config.listen);
    Json(json!({
        "client_id": format!("{host}/oauth/client-metadata"),
        "client_name": "Contractor App MCP",
        "redirect_uris": [format!("{host}/oauth/callback")],
        "grant_types": ["authorization_code", "refresh_token"],
        "token_endpoint_auth_method": "none"
    }))
}

async fn protected_resource(State(state): State<Arc<AppState>>) -> Json<Value> {
    let host = format!("http://{}", state.config.listen);
    Json(json!({
        "resource": format!("{host}/mcp"),
        "authorization_servers": [host],
        "bearer_methods_supported": ["header"],
        "resource_name": "Contractor App MCP"
    }))
}

async fn auth_server_meta(State(state): State<Arc<AppState>>) -> Json<Value> {
    let host = format!("http://{}", state.config.listen);
    Json(json!({
        "issuer": host,
        "token_endpoint": format!("{host}/oauth/token"),
        "authorization_endpoint": format!("{host}/oauth/authorize"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token", "client_credentials"],
        "code_challenge_methods_supported": ["S256"],
        "client_id_metadata_document_supported": true,
        "resource_indicators_supported": true
    }))
}

async fn oauth_token(Json(body): Json<Value>) -> impl IntoResponse {
    let grant = body.get("grant_type").and_then(|v| v.as_str()).unwrap_or("");
    if grant.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "invalid_request",
                "error_description": "grant_type is required. LAN setups use server-issued agent tokens."
            })),
        );
    }
    (
        StatusCode::BAD_REQUEST,
        Json(json!({
            "error": "unsupported_grant_type",
            "error_description": "This server issues agent tokens through the admin CLI. Configure an identity provider before using OAuth grants.",
            "resource": body.get("resource").cloned().unwrap_or(Value::Null)
        })),
    )
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<Arc<AppState>>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| ws_loop(socket, state))
}

async fn ws_loop(mut socket: WebSocket, state: Arc<AppState>) {
    let mut rx = state.events.subscribe();
    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(text) => {
                        if socket.send(Message::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            incoming = socket.recv() => {
                if incoming.is_none() { break; }
            }
        }
    }
}

async fn openapi() -> Json<Value> {
    Json(crate::openapi_doc())
}

pub(crate) fn request_id(headers: &HeaderMap) -> String {
    headers
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| Uuid::now_v7().to_string())
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(ToOwned::to_owned)
}

pub(crate) fn require_user(
    state: &AppState,
    headers: &HeaderMap,
    request_id: &str,
) -> Result<(String, String, String), ApiError> {
    let token = bearer(headers).ok_or_else(|| {
        ApiError::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "missing bearer token",
            request_id,
        )
    })?;
    let backend = state.backend.lock().expect("lock");
    match &*backend {
        Backend::Sqlite { db, .. } => auth::resolve_access(db, &token)
            .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "invalid token", request_id)),
        Backend::Postgres { store } => {
            let pool = store.pool().clone();
            let hash = ca_security::hash_secret(&token);
            let found = store_block_on_lookup(&pool, &hash);
            found.ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "invalid token", request_id))
        }
    }
}

fn store_block_on_lookup(pool: &sqlx::PgPool, hash: &str) -> Option<(String, String, String)> {
    let pool = pool.clone();
    let hash = hash.to_string();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
        runtime.block_on(async move {
            sqlx::query_as::<_, (String, String, String)>(
                "SELECT user_id::text, company_id::text, device_id::text FROM access_tokens WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > now()",
            )
            .bind(hash)
            .fetch_optional(&pool)
            .await
            .ok()
            .flatten()
        })
    })
    .join()
    .ok()
    .flatten()
}

fn session_for(user: &(String, String, String)) -> TenantSession {
    TenantSession {
        company_id: user.1.clone(),
        user_id: user.0.clone(),
        role: "Owner/Admin".into(),
        branch_scope: String::new(),
    }
}

fn with_store<T>(
    backend: &mut Backend,
    session: &TenantSession,
    f: impl FnOnce(&mut dyn Store) -> Result<T, ca_storage_core::StorageError>,
) -> Result<T, ApiError> {
    let result = match backend {
        Backend::Sqlite { store, .. } => {
            store.begin_tenant(session).map_err(store_err)?;
            let out = f(store);
            let _ = store.commit();
            out
        }
        Backend::Postgres { store } => {
            store.begin_tenant(session).map_err(store_err)?;
            let out = f(store);
            let _ = store.commit();
            out
        }
    };
    result.map_err(store_err)
}

fn store_err(err: ca_storage_core::StorageError) -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, "store", err.to_string(), "store")
}

fn table_for(entity: &str) -> &str {
    match entity {
        "custom" | "custom_records" => "custom_records",
        other => other,
    }
}

fn authorize(
    state: &AppState,
    user: &(String, String, String),
    entity: &str,
    action: &str,
    request_id: &str,
) -> Result<(), ApiError> {
    let backend = state.backend.lock().expect("lock");
    if let Backend::Sqlite { db, .. } = &*backend {
        let role: String = db
            .conn()
            .query_row(
                "SELECT r.name FROM user_company_memberships m JOIN roles r ON r.id = m.role_id WHERE m.user_id = ?1 AND m.company_id = ?2",
                rusqlite::params![user.0, user.1],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| "Owner/Admin".into());
        let key = format!("{entity}.{action}");
        let allowed = ca_security::permissions_for_role(&role);
        if role == "Owner/Admin" || allowed.iter().any(|k| k == &key) {
            return Ok(());
        }
        auth::audit(
            db,
            Some(&user.1),
            "permission_denied",
            request_id,
            "127.0.0.1",
            json!({"key": key}),
        );
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "permission denied",
            request_id,
        ));
    }
    Ok(())
}

fn filter_fields(state: &AppState, user: &(String, String, String), entity: &str, mut value: Value) -> Value {
    let backend = state.backend.lock().expect("lock");
    let role = if let Backend::Sqlite { db, .. } = &*backend {
        db.conn()
            .query_row(
                "SELECT r.name FROM user_company_memberships m JOIN roles r ON r.id = m.role_id WHERE m.user_id = ?1 AND m.company_id = ?2",
                rusqlite::params![user.0, user.1],
                |r| r.get::<_, String>(0),
            )
            .unwrap_or_else(|_| "Owner/Admin".into())
    } else {
        "Owner/Admin".into()
    };
    if let Some(map) = value.as_object_mut() {
        let keys: Vec<String> = map.keys().cloned().collect();
        for key in keys {
            if ca_security::field_access_for_role(&role, entity, &key) == "hidden" {
                map.remove(&key);
            }
        }
    }
    value
}

fn reject_hidden_writes(
    state: &AppState,
    user: &(String, String, String),
    entity: &str,
    body: &Value,
    request_id: &str,
) -> Result<(), ApiError> {
    let backend = state.backend.lock().expect("lock");
    let role = if let Backend::Sqlite { db, .. } = &*backend {
        db.conn()
            .query_row(
                "SELECT r.name FROM user_company_memberships m JOIN roles r ON r.id = m.role_id WHERE m.user_id = ?1 AND m.company_id = ?2",
                rusqlite::params![user.0, user.1],
                |r| r.get::<_, String>(0),
            )
            .unwrap_or_else(|_| "Owner/Admin".into())
    } else {
        "Owner/Admin".into()
    };
    if let Some(map) = body.as_object() {
        for key in map.keys() {
            let access = ca_security::field_access_for_role(&role, entity, key);
            if access != "edit" {
                return Err(ApiError::new(
                    StatusCode::FORBIDDEN,
                    "field_forbidden",
                    format!("field {key} is not editable"),
                    request_id,
                ));
            }
        }
    }
    Ok(())
}

fn human_actor(user: &(String, String, String)) -> ca_core_domain::ActorContext {
    ca_core_domain::ActorContext::human(
        ca_core_domain::ActorId::parse(&user.0)
            .unwrap_or_else(|_| ca_core_domain::ActorId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789aa").unwrap()),
        ca_core_domain::CompanyId::parse(&user.1)
            .unwrap_or_else(|_| ca_core_domain::CompanyId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789ab").unwrap()),
        ca_core_domain::DeviceId::parse(&user.2)
            .unwrap_or_else(|_| ca_core_domain::DeviceId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789ac").unwrap()),
    )
}
