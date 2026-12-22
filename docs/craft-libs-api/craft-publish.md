# craft-publish

- Directory: `crates/publish`
- Package: `craft-publish`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: default

## Public exports observed in `src/lib.rs`

- `pub mod http;`
- `pub mod oauth;`
- `pub mod youtube;`
- `pub enum PublishError {`
- `pub trait Control {`
- `pub struct ThreadControl<'a, F: FnMut(u64, u64)> {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
