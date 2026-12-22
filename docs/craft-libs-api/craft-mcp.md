# craft-mcp

- Directory: `crates/mcp`
- Package: `craft-mcp`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub mod roots;`
- `pub const PROTOCOL_VERSION: &str = "2025-03-26";`
- `pub const SUPPORTED_PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];`
- `pub fn jsonrpc_limits() -> Limits {`
- `pub enum Policy {`
- `pub enum State {`
- `pub struct Session {`
- `pub fn tool_call(params: &Value) -> Result<(&str, Value), RpcError> {`
- `pub fn tool_list(tools: Value) -> Value {`
- `pub fn text_tool_result(text: &str, is_error: bool) -> Value {`
- `pub const MAX_COMPLETIONS: usize = 100;`
- `pub struct Page {`
- `pub fn page(params: Option<&Value>, mut items: Vec<Value>, page_size: usize) -> Result<Page, RpcError> {`
- `pub fn resource_list(page: Page) -> Value {`
- `pub fn resource_template_list(page: Page) -> Value {`
- `pub fn prompt_list(page: Page) -> Value {`
- `pub fn resource_read(params: &Value) -> Result<&str, RpcError> {`
- `pub fn resource_not_found(uri: &str) -> RpcError {`
- `pub fn text_contents(uri: &str, mime_type: Option<&str>, text: &str) -> Value {`
- `pub fn blob_contents(uri: &str, mime_type: Option<&str>, base64: &str) -> Value {`
- `pub fn read_result(contents: Vec<Value>) -> Value {`
- `pub fn prompt_get(params: &Value) -> Result<(&str, BTreeMap<&str, &str>), RpcError> {`
- `pub fn prompt_result(description: Option<&str>, messages: Vec<Value>) -> Value {`
- `pub fn text_message(role: &str, text: &str) -> Value {`
- `pub enum CompletionRef<'a> {`
- `pub struct Completion<'a> {`
- `pub fn completion_request(params: &Value) -> Result<Completion<'_>, RpcError> {`
- `pub fn completion_result(values: impl IntoIterator<Item = String>) -> Value {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
