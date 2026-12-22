# craft-automation

- Directory: `crates/automation`
- Package: `craft-automation`
- Classification: **UI** (egui mentioned in Cargo.toml: True)
- Features: suite

## Public exports observed in `src/lib.rs`

- `pub mod actions;`
- `pub mod agents;`
- `pub mod ui;`
- `pub mod access;`
- `pub mod args;`
- `pub mod control;`
- `pub mod dialogs;`
- `pub mod dock;`
- `pub mod files;`
- `pub mod notices;`
- `pub mod preferences;`
- `pub mod profiler;`
- `pub mod protocol;`
- `pub mod screenshot;`
- `pub mod security;`
- `pub mod synthetic;`
- `pub mod trace;`
- `pub mod window;`
- `pub mod client;`
- `pub mod server;`
- `pub use control::{ControlChannel, ControlRequest, ControlResponse, Dispatch, Reply};`
- `pub use protocol::REPLY_DEADLINE;`
- `pub use screenshot::Captures;`
- `pub use security::AutomationError;`
- `pub mod testing {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
