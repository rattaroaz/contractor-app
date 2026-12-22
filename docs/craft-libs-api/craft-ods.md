# craft-ods

- Directory: `crates/ods`
- Package: `craft-ods`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: test-support

## Public exports observed in `src/lib.rs`

- `pub mod testing;`
- `pub use content::read_content;`
- `pub use craft_sheet::{CellError, CellRef, MAX_COLS, MAX_ROWS, Range, Value};`
- `pub use model::{Cell, Sheet, ValueType, Workbook, date_serial, duration_days};`
- `pub enum Error {`
- `pub struct Options {`
- `pub fn is_ods(bytes: &[u8]) -> bool {`
- `pub fn read(bytes: &[u8], options: &Options) -> Result<Workbook, Error> {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
