# craft-xls

- Directory: `crates/xls`
- Package: `craft-xls`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: test-support

## Public exports observed in `src/lib.rs`

- `pub mod testing;`
- `pub use craft_sheet::{DEFAULT_PALETTE, quote_sheet, sheet_needs_quotes};`
- `pub use model::{`
- `pub use read::{is_encrypted, is_xls, read, read_with, read_with_password};`
- `pub enum Error {`
- `pub enum Warning {`
- `pub struct Read {`
- `pub struct Limits {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
