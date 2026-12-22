//! MCP tool contract plus local stdio and IPC transports.
//!
//! Tool names use `<domain>.<verb>`. Agent-proposal tools use `agent_proposal.*`.
//! Customer proposals use `proposal.*`.

mod auth;
mod ipc;
mod registry;
mod stdio;

pub use auth::{TokenHash, generate_token, hash_token, tokens_equal};
#[cfg(unix)]
pub use ipc::{bind_unix, serve_stream};
pub use ipc::{endpoint_path, handle_ipc_line, token_path};
pub use registry::{ToolAnnotations, ToolRegistry, ToolResult, ToolSpec};
pub use stdio::{MAX_MESSAGE_BYTES, handle_bytes, handle_line, serve_stdio};

/// Standard result envelope.
pub use registry::Envelope;

/// MCP protocol version implemented by the selected SDK.
pub fn mcp_protocol_version() -> &'static str {
    rmcp::model::ProtocolVersion::LATEST.as_str()
}
