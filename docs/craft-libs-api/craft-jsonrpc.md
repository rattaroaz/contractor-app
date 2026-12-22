# craft-jsonrpc

- Directory: `crates/jsonrpc`
- Package: `craft-jsonrpc`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: async-lines

## Public exports observed in `src/lib.rs`

- `pub mod async_lines;`
- `pub mod control;`
- `pub struct Limits {`
- `pub enum ParseError {`
- `pub enum LineError {`
- `pub fn read_line<R: BufRead>(reader: &mut R, max_bytes: usize) -> Result<Option<Vec<u8>>, LineError> {`
- `pub fn skip_line<R: BufRead>(reader: &mut R) -> std::io::Result<bool> {`
- `pub fn parse_json(bytes: &[u8], limits: Limits) -> Result<Value, ParseError> {`
- `pub struct Request<'a> {`
- `pub fn request(value: &Value, limits: Limits) -> Option<Request<'_>> {`
- `pub struct RpcError {`
- `pub fn error_response(id: Value, error: RpcError) -> Value {`
- `pub fn parse_error_response() -> Value {`
- `pub trait Handler {`
- `pub fn process<F, N>(value: &Value, limits: Limits, on_request: F, on_notification: N) -> Result<Option<Value>, ParseError>`
- `pub fn process_with<H: Handler>(value: &Value, limits: Limits, mut handler: H) -> Result<Option<Value>, ParseError> {`
- `pub fn process_legacy<F, N>(value: &Value, on_request: F, on_notification: N) -> Option<Value>`
- `pub fn process_legacy_with<H: Handler>(value: &Value, mut handler: H) -> Option<Value> {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
