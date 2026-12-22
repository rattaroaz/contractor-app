# craft-docx

- Directory: `crates/docx`
- Package: `craft-docx`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub fn set_application_name(name: &str) {`
- `pub fn application_name() -> &'static str {`
- `pub use bibliography::{MAX_SOURCES, Sources, read_sources};`
- `pub use chart_spec::{chart_items, chart_xml};`
- `pub use crypt::{`
- `pub use flat::{XmlKind, sniff_xml, write as write_flat, write_with_options as write_flat_with_options};`
- `pub use fonts::{EmbeddedFont, embedded_fonts};`
- `pub use read::{AltChunk, ChunkImporter, ReadOptions, lang_script, read};`
- `pub use smart_art::smart_art_items;`
- `pub use wordml2003_write::write as write_wordml2003;`
- `pub use write::{WriteOptions, write, write_as, write_as_with_options};`
- `pub const MAX_XML_FILE: usize = 1 << 30;`
- `pub fn read_xml(bytes: &[u8]) -> Result<craft_wordmodel::Document, DocxError> {`
- `pub fn package_title<R: std::io::Read>(package: R, max_part: u64) -> Option<String> {`
- `pub const PASSWORD_REQUIRED: &str = "this document is protected with a password";`
- `pub const WRONG_PASSWORD: &str = "the password is incorrect";`
- `pub fn read_with_password(bytes: &[u8], password: Option<&str>) -> Result<craft_wordmodel::Document, DocxError> {`
- `pub fn read_with(bytes: &[u8], opts: &ReadOptions) -> Result<craft_wordmodel::Document, DocxError> {`
- `pub enum Flavor {`
- `pub enum DocxError {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
