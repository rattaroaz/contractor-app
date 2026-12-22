# craft-ai-core

- Directory: `crates/ai-core`
- Package: `craft-ai-core`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub mod capability;`
- `pub mod conformance;`
- `pub mod connection;`
- `pub mod consent;`
- `pub mod draft;`
- `pub mod endpoint;`
- `pub mod error;`
- `pub mod history;`
- `pub mod ids;`
- `pub mod job;`
- `pub mod mock;`
- `pub mod model;`
- `pub mod payload;`
- `pub mod picks;`
- `pub mod provider;`
- `pub mod request;`
- `pub mod role;`
- `pub mod secret;`
- `pub mod spec;`
- `pub mod store;`
- `pub use capability::{CapabilityId, Modality};`
- `pub use connection::{Auth, Billing, Connection, Locality};`
- `pub use consent::{ConsentLedger, Disclosure};`
- `pub use draft::{ConnectionDraft, DraftError, Field, KeyChange, PRESETS, Prepared, Preset};`
- `pub use error::{AiError, ErrorKind};`
- `pub use history::{EndRecord, HistoryEntry, HistoryLog, HistoryRecord, Outcome, StartRecord};`
- `pub use ids::{AppId, ConnectionId, JobId, ModelId, RoleId, SecretRef};`
- `pub use job::{CostEstimate, Event, JobSnapshot, JobState, Output, Usage};`
- `pub use model::{CapabilitySpec, Features, InputRole, ModelInfo, Pricing};`
- `pub use payload::{Limits, MediaType, Payload, PayloadHandle, PayloadKind};`
- `pub use picks::{Catalog, Pick, PickedBy};`
- `pub use provider::Provider;`
- `pub use request::Request;`
- `pub use role::{Binding, Role};`
- `pub use secret::SecretString;`
- `pub use store::StoreFile;`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
