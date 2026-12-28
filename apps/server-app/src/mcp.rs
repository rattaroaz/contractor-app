//! MCP Streamable HTTP transport and agent auth.

use std::sync::Arc;

use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use ca_agent_mcp::{ToolRegistry, handle_line};
use ca_app_commands::AppEngine;
use ca_security::hash_secret;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::{AppState, Backend};

/// Handle one Streamable HTTP POST.
pub async fn handle(state: Arc<AppState>, headers: HeaderMap, body: String) -> Result<impl IntoResponse, ApiError> {
    let request_id = headers
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("mcp")
        .to_string();
    if let Some(origin) = headers.get(axum::http::header::ORIGIN).and_then(|v| v.to_str().ok())
        && !origin_allowed(origin)
    {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "origin",
            "invalid Origin",
            request_id,
        ));
    }
    let accept = headers
        .get(axum::http::header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/json");
    if !accept.contains("application/json") && !accept.contains("text/event-stream") && accept != "*/*" {
        return Err(ApiError::new(
            StatusCode::NOT_ACCEPTABLE,
            "accept",
            "Accept must include application/json or text/event-stream",
            request_id,
        ));
    }
    let token = bearer(&headers);
    if token.is_none() {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "missing bearer token",
            request_id,
        ));
    }
    if body.len() > ca_agent_mcp::MAX_MESSAGE_BYTES {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            "message too large",
            request_id,
        ));
    }
    let parsed: Value = match serde_json::from_str(&body) {
        Ok(value) => value,
        Err(_) => {
            return Ok((
                StatusCode::OK,
                axum::Json(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"parse error"}})),
            )
                .into_response());
        }
    };
    if parsed.get("id").is_none() {
        return Ok((StatusCode::ACCEPTED, "").into_response());
    }
    let response = dispatch(&state, token.as_deref(), &body, &request_id)?;
    if accept.contains("text/event-stream") && !accept.contains("application/json") {
        let sse = format!("event: message\ndata: {response}\n\n");
        Ok((
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "text/event-stream")],
            sse,
        )
            .into_response())
    } else {
        Ok((
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "application/json")],
            response,
        )
            .into_response())
    }
}

fn dispatch(state: &AppState, token: Option<&str>, line: &str, request_id: &str) -> Result<String, ApiError> {
    let mut backend = state.backend.lock().expect("lock");
    match &mut *backend {
        Backend::Sqlite { db, .. } => {
            if let Some(token) = token {
                resolve_agent_token(db, token, request_id)?;
            }
            let clock = ca_storage_core::SystemClock;
            let mut engine = AppEngine { db, clock: &clock };
            let registry = ToolRegistry::foundation();
            let token_for_tools = token;
            Ok(handle_line(&registry, &mut engine, token_for_tools, line).unwrap_or_else(|| "{}".into()))
        }
        Backend::Postgres { store } => Ok(pg_dispatch(store, token, line)),
    }
}

fn pg_dispatch(store: &mut ca_storage_pg::PgStore, token: Option<&str>, line: &str) -> String {
    let parsed: Value = serde_json::from_str(line).unwrap_or(json!({}));
    let id = parsed.get("id").cloned().unwrap_or(json!(null));
    let method = parsed.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let registry = ToolRegistry::foundation();
    let result = match method {
        "initialize" => json!({
            "protocolVersion": ca_agent_mcp::mcp_protocol_version(),
            "capabilities": {"tools": {}, "resources": {}, "elicitation": {}},
            "serverInfo": {"name": "ca-server", "version": env!("CARGO_PKG_VERSION")}
        }),
        "ping" => json!({}),
        "tools/list" => {
            let tools: Vec<Value> = registry
                .list()
                .iter()
                .map(|tool| {
                    json!({
                        "name": tool.name,
                        "description": tool.description,
                        "inputSchema": tool.input_schema,
                        "annotations": {
                            "readOnlyHint": tool.annotations.read_only_hint,
                            "destructiveHint": tool.annotations.destructive_hint,
                            "idempotentHint": tool.annotations.idempotent_hint
                        }
                    })
                })
                .collect();
            json!({"tools": tools})
        }
        "tools/call" => {
            let _ = token;
            let name = parsed.pointer("/params/name").and_then(|v| v.as_str()).unwrap_or("");
            pg_tool(store, name)
        }
        _ => json!({"error": {"code": -32601, "message": "method not found"}}),
    };
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

fn pg_tool(store: &mut ca_storage_pg::PgStore, name: &str) -> Value {
    use ca_storage_core::{Store, TenantSession};
    let session = TenantSession {
        company_id: String::new(),
        user_id: String::new(),
        role: "agent".into(),
        branch_scope: String::new(),
    };
    let _ = store.begin_tenant(&session);
    let data = match name {
        "events.list" => store.list_table("domain_events", 50, 0).unwrap_or_default(),
        "jobs.list" => store.list_table("jobs", 50, 0).unwrap_or_default(),
        "custom.query_records" => store.list_table("custom_records", 50, 0).unwrap_or_default(),
        "agent_proposal.approve" => {
            let _ = store.commit();
            return json!({"ok": false, "error": {"code": "forbidden", "message": "agent principals cannot approve proposals"}});
        }
        _ => Vec::new(),
    };
    let _ = store.commit();
    json!({"ok": true, "data": data, "preview": null, "proposal": null, "warnings": [], "error": null})
}

fn resolve_agent_token(db: &ca_storage_sqlite::Db, token: &str, request_id: &str) -> Result<(), ApiError> {
    let hash = hash_secret(token);
    let found: i64 = db
        .conn()
        .query_row(
            "SELECT count(*) FROM agent_credentials WHERE token_hash = ?1 AND revoked_at IS NULL",
            [&hash],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let server: i64 = db
        .conn()
        .query_row(
            "SELECT count(*) FROM agent_server_tokens WHERE token_hash = ?1 AND revoked_at IS NULL",
            [&hash],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if found + server == 0 {
        // User access tokens are also accepted for MCP during LAN setup.
        if crate::auth::resolve_access(db, token).is_none() {
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "invalid or revoked agent token",
                request_id,
            ));
        }
    }
    Ok(())
}

fn origin_allowed(origin: &str) -> bool {
    origin.starts_with("http://127.0.0.1") || origin.starts_with("http://localhost") || origin.starts_with("https://")
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(ToOwned::to_owned)
}
