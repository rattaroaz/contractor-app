# craft-i18n

- Directory: `crates/i18n`
- Package: `craft-i18n`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: collate

## Public exports observed in `src/lib.rs`

- `pub mod catalog;`
- `pub mod matcher;`
- `pub use bidi::{file_name, isolate, ltr, path, strip_isolates};`
- `pub use message::MessageMatch;`
- `pub use age::{AGE_SHOWN_AS_DATE, AgeStyle, relative_age};`
- `pub use collate::Collator;`
- `pub use date::{`
- `pub use fold::{Folded, Folder, to_display_upper};`
- `pub use format::{Digits, Format};`
- `pub use number::{DecimalDigit, NumberError, ascii_digits, decimal_digit, parse_number};`
- `pub use region::{HourCycle, Measurement, Paper, Region};`
- `pub use scripts::{Direction, Han, Script, base_direction, direction, han, scripts};`
- `pub use size::{FileSize, SizeUnit};`
- `pub use words::{Count, Counted, Word, WordRows, WordSet, WordTemplate, Words};`
- `pub type Embedded = [(&'static str, &'static str, &'static str)];`
- `pub type CatalogSource = Box<dyn FnOnce() -> Result<String, String> + Send>;`
- `pub struct Lang(usize);`
- `pub struct I18n {`
- `pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {`
- `pub fn fmt_plain(template: &str, args: &[(&str, &str)]) -> String {`
- `pub fn plural_forms(locale: &str) -> usize {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
