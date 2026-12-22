# craft-mcp-server

- Directory: `crates/mcp-server`
- Package: `craft-mcp-server`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub use content::{Contents, base64, image_result, text_result};`
- `pub use schema::{Effect, check_arguments, object, string, tool};`
- `pub use server::{Incoming, Info, Options, PROTOCOL_VERSION, Reference, SUPPORTED_VERSIONS, Server, Tools, read_message, response};`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
