# craft-markdown

- Directory: `crates/markdown`
- Package: `craft-markdown`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub mod extracted;`
- `pub use craft_flow::MAX_TABLE_CELLS;`
- `pub use blocks::{Refs, import, import_on, parse};`
- `pub use export::escape;`
- `pub use export::export;`
- `pub use inlines::parse_inlines;`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
