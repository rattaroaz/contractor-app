# craft-ipc

- Directory: `crates/ipc`
- Package: `craft-ipc`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub mod activate;`
- `pub mod asset;`
- `pub mod auth;`
- `pub mod bulk;`
- `pub mod cache;`
- `pub mod client;`
- `pub mod discovery;`
- `pub mod error;`
- `pub mod fetch;`
- `pub mod ids;`
- `pub mod launch;`
- `pub mod moniker;`
- `pub mod payload;`
- `pub mod record;`
- `pub mod refresh;`
- `pub mod server;`
- `pub mod trust;`
- `pub mod watch;`
- `pub mod wire;`
- `pub use auth::{ensure_peer_user, generate_token, random_uuid, tokens_equal};`
- `pub use discovery::{Discovery, DocInfo, Endpoint, InstanceRecord, Protocol, RuntimeDir};`
- `pub use error::{ErrorObject, LinkError};`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
