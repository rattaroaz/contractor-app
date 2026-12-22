# craft-sheet

- Directory: `crates/sheet`
- Package: `craft-sheet`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub use a1::{CellRef, MAX_COLS, MAX_ROWS, Range, col_from_letters, col_letters, push_col, quote_sheet, sheet_needs_quotes};`
- `pub use style::{BorderStyle, HAlign, Pattern, Script, Underline, VAlign};`
- `pub use tables::{DEFAULT_PALETTE, builtin_format, builtin_format_id};`
- `pub use value::{CellError, Value, Visibility};`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
