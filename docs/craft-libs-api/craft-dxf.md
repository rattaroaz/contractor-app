# craft-dxf

- Directory: `crates/dxf`
- Package: `craft-dxf`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub mod acis;`
- `pub mod drawing;`
- `pub mod lin_pat;`
- `pub mod model;`
- `pub mod mtext;`
- `pub mod mtext_tokens;`
- `pub mod paths;`
- `pub use version::Version;`
- `pub enum DxfError {`
- `pub type Result<T> = std::result::Result<T, DxfError>;`
- `pub enum Value {`
- `pub struct Tag {`
- `pub enum Kind {`
- `pub fn kind_of(code: i32) -> Kind {`
- `pub const MAX_TAGS: usize = 100_000_000;`
- `pub const MAX_TAGS_ENV: &str = "CADCRAFT_MAX_DXF_TAGS";`
- `pub fn max_tags() -> usize {`
- `pub use codepage::decode_code_page;`
- `pub fn parse(bytes: &[u8]) -> Result<Vec<Tag>> {`
- `pub fn parse_recovering(bytes: &[u8]) -> Result<(Vec<Tag>, Option<usize>)> {`
- `pub fn parse_with_limit(bytes: &[u8], max_tags: usize) -> Result<Vec<Tag>> {`
- `pub fn visit_with_limit(bytes: &[u8], max_tags: usize, mut visit: impl FnMut(Tag)) -> Result<()> {`
- `pub fn mif_escape_at(chars: &[char], i: usize) -> Option<char> {`
- `pub fn parse_ascii(text: &str) -> Result<Vec<Tag>> {`
- `pub fn parse_binary(b: &[u8]) -> Result<Vec<Tag>> {`
- `pub fn format_real(v: f64) -> String {`
- `pub const MAX_STRING_CHARS: usize = 250;`
- `pub fn string_groups(s: &str) -> Vec<String> {`
- `pub fn write_ascii(tags: &[Tag]) -> String {`
- `pub fn write_ascii_as(tags: &[Tag], utf8: bool) -> String {`
- `pub fn write_ascii_in(tags: &[Tag], code_page: &str) -> Vec<u8> {`
- `pub fn write_ascii_in_page(tags: &[Tag], code_page: &str) -> Vec<u8> {`
- `pub fn write_binary(tags: &[Tag], utf8: bool) -> Result<Vec<u8>> {`
- `pub fn write_binary_in(tags: &[Tag], code_page: &str) -> Result<Vec<u8>> {`
- `pub fn write_binary_lossy(tags: &[Tag], utf8: bool) -> Vec<u8> {`
- `pub fn is_binary(bytes: &[u8]) -> bool {`
- `pub struct Section {`
- `pub fn sections(tags: &[Tag]) -> Vec<Section> {`
- `pub struct SectionRef<'a> {`
- `pub fn section_slices(tags: &[Tag]) -> Vec<SectionRef<'_>> {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
