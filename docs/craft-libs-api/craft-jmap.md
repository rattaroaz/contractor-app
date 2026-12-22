# craft-jmap

- Directory: `crates/jmap`
- Package: `craft-jmap`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub mod address;`
- `pub mod classify;`
- `pub mod client;`
- `pub mod credentials;`
- `pub mod discovery;`
- `pub mod error;`
- `pub mod host;`
- `pub mod http;`
- `pub mod id;`
- `pub mod percent;`
- `pub mod redact;`
- `pub mod request;`
- `pub mod response;`
- `pub mod retry;`
- `pub mod session;`
- `pub mod template;`
- `pub use address::{Address, AddressError, Origin, Scheme};`
- `pub use classify::judge_response;`
- `pub use client::{Client, fetch_session, read_session, session_request};`
- `pub use credentials::{Credentials, CredentialsError};`
- `pub use discovery::session_address;`
- `pub use error::{BuildError, Error, LimitName, RequestProblem, Unusable};`
- `pub use host::{Host, HostScope};`
- `pub use http::{HttpExchange, HttpRequest, HttpResponse, Method, RequestKind, TransportError};`
- `pub use id::{Id, IdError};`
- `pub use redact::{Excerpt, Redactor};`
- `pub use request::{ApiRequest, CallId, ResultReference};`
- `pub use response::{ApiResponse, CallFailure, MethodError, MethodErrorKind, MethodResponse};`
- `pub use retry::{HttpDate, MAX_RETRY_DELAY, RetryAfter, UnixTime};`
- `pub use session::{Account, CAPABILITY_CORE, CAPABILITY_MAIL, CoreLimits, Session};`
- `pub use template::{AddressTemplate, TemplateError};`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
