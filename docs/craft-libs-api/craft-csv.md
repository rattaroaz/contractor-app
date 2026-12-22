# craft-csv

- Directory: `crates/csv`
- Package: `craft-csv`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub mod sylk;`
- `pub use decode::{decode_text, decode_utf8};`
- `pub fn sniff_delimiter(text: &str, quote: char) -> u8 {`
- `pub fn sniff_csv_delimiter(text: &str, quote: char) -> u8 {`
- `pub fn parse_records(text: &str, delim: char, quote: char, max_fields: usize, on_record: impl FnMut(Vec<String>) -> bool) {`
- `pub fn records(text: &str, delim: char, quote: char, max_records: usize, max_fields: usize) -> Vec<Vec<String>> {`
- `pub fn field_len(field: &str, delim: char) -> usize {`
- `pub fn push_field(out: &mut String, field: &str, delim: char) {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
