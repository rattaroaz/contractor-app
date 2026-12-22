# craft-quit

- Directory: `crates/quit`
- Package: `craft-quit`
- Classification: **UI** (egui mentioned in Cargo.toml: True)
- Features: ui

## Public exports observed in `src/lib.rs`

- `pub mod web;`
- `pub use close::{CloseAnswer, CloseGuard, CloseScope, GuardStep, QUIT_MENU_ID};`
- `pub use close::{intercept_close, on_menu_event};`
- `pub fn quit() -> bool {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
