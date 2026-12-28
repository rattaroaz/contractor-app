//! MCP stdio JSON-RPC loop. Protocol on stdout, logs on stderr.

use std::io::{BufRead, Write};

use ca_app_commands::AppEngine;
use serde_json::{Value, json};

use crate::ToolRegistry;

/// Maximum accepted JSON-RPC message size.
pub const MAX_MESSAGE_BYTES: usize = 1_048_576;

/// Serve MCP on stdin/stdout until EOF.
pub fn serve_stdio(engine: &mut AppEngine<'_>, token: Option<&str>) -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let registry = ToolRegistry::foundation();
    let mut stdin = stdin.lock();
    loop {
        let mut buf = Vec::new();
        let n = stdin.read_until(b'\n', &mut buf)?;
        if n == 0 {
            break;
        }
        if buf.last() == Some(&b'\n') {
            buf.pop();
        }
        if buf.last() == Some(&b'\r') {
            buf.pop();
        }
        let response = handle_bytes(&registry, engine, token, &buf);
        if let Some(response) = response {
            writeln!(stdout, "{response}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

/// Handle one JSON-RPC message as raw bytes. Invalid UTF-8 never panics.
pub fn handle_bytes(
    registry: &ToolRegistry,
    engine: &mut AppEngine<'_>,
    token: Option<&str>,
    bytes: &[u8],
) -> Option<String> {
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Some(
            json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"message too large"}}).to_string(),
        );
    }
    match std::str::from_utf8(bytes) {
        Ok(line) => handle_line(registry, engine, token, line),
        Err(_) => Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"parse error"}}).to_string()),
    }
}

/// Handle one JSON-RPC line. Notifications return `None`.
pub fn handle_line(
    registry: &ToolRegistry,
    engine: &mut AppEngine<'_>,
    token: Option<&str>,
    line: &str,
) -> Option<String> {
    let parsed: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"parse error"}}).to_string(),
            );
        }
    };
    if !parsed.is_object() {
        return Some(
            json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"invalid request"}}).to_string(),
        );
    }
    let id = parsed.get("id").cloned();
    let method = match parsed.get("method") {
        Some(Value::String(method)) => method.as_str(),
        Some(_) => {
            return Some(
                json!({"jsonrpc":"2.0","id": id, "error":{"code":-32600,"message":"method must be a string"}})
                    .to_string(),
            );
        }
        None => "",
    };
    id.as_ref()?;
    let result = match method {
        "initialize" => json!({
            "protocolVersion": crate::mcp_protocol_version(),
            "capabilities": {"tools": {}, "resources": {}, "elicitation": {}},
            "serverInfo": {"name": "contractor-app", "version": env!("CARGO_PKG_VERSION")}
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
        "resources/list" => json!({"resources": [
            {"uri": "contractor://schema/entities", "name": "entities", "mimeType": "application/json"},
            {"uri": "schema://entities", "name": "entities", "mimeType": "application/json"}
        ]}),
        "resources/read" => {
            let uri = parsed
                .get("params")
                .and_then(|p| p.get("uri"))
                .and_then(|v| v.as_str())
                .unwrap_or("contractor://schema/entities");
            json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": "{\"resource\":\"schema\"}"}]})
        }
        "tools/call" => {
            let params = parsed.get("params").cloned().unwrap_or(json!({}));
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            let presented = args.get("token").and_then(|v| v.as_str()).or(token).unwrap_or("");
            let envelope = registry.call_with_token(engine, presented, name, &args);
            json!({"content": [{"type": "text", "text": serde_json::to_string(&envelope).unwrap_or_default()}], "isError": !envelope.ok})
        }
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id": id, "error":{"code":-32601,"message": format!("method not found: {method}")}})
                    .to_string(),
            );
        }
    };
    Some(json!({"jsonrpc":"2.0","id": id, "result": result}).to_string())
}
