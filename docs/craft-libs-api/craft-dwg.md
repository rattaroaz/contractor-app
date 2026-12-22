# craft-dwg

- Directory: `crates/dwg`
- Package: `craft-dwg`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub const VERSIONS: &[(&str, &str)] = &[`
- `pub fn is_dwg(bytes: &[u8]) -> bool {`
- `pub fn version(bytes: &[u8]) -> Option<String> {`
- `pub struct Limits {`
- `pub mod worker;`
- `pub use worker::{`
- `pub use native::{`
- `pub type Unwritten = std::collections::BTreeMap<String, usize>;`
- `pub const WORKER_ARG: &str = "--dwg-worker";`
- `pub fn serve_if_asked() -> Option<i32> {`
- `pub fn use_own_worker() {}`
- `pub fn allow_in_process() {}`
- `pub fn decode(bytes: &[u8], limits: Limits) -> Result<(Vec<u8>, Vec<String>), String> {`
- `pub fn encode_as(dxf: &[u8], version: &str) -> Result<Vec<u8>, String> {`
- `pub fn encode_noted(dxf: &[u8], version: &str) -> Result<(Vec<u8>, Unwritten), String> {`
- `pub fn encode_kept_noted(dxf: &[u8], version: &str, kept: Option<&str>) -> Result<(Vec<u8>, Unwritten), String> {`
- `pub fn dwg_to_dxf(_bytes: &[u8]) -> Result<Vec<u8>, String> {`
- `pub fn dwg_to_dxf_noted(_bytes: &[u8], _limits: Limits) -> Result<(Vec<u8>, Vec<String>), String> {`
- `pub fn dwg_to_dxf_with(_bytes: &[u8], _limits: Limits) -> Result<Vec<u8>, String> {`
- `pub fn dxf_to_dwg(_dxf: &[u8]) -> Result<Vec<u8>, String> {`
- `pub fn dxf_to_dwg_as(_dxf: &[u8], _version: &str) -> Result<Vec<u8>, String> {`
- `pub fn dxf_to_dwg_noted(_dxf: &[u8], _version: &str) -> Result<(Vec<u8>, Unwritten), String> {`
- `pub fn dxf_to_dwg_kept_as(_dxf: &[u8], _version: &str, _kept: &str) -> Result<Vec<u8>, String> {`
- `pub fn dxf_to_dwg_kept_noted(_dxf: &[u8], _version: &str, _kept: &str) -> Result<(Vec<u8>, Unwritten), String> {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
