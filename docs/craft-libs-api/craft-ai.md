# craft-ai

- Directory: `crates/ai`
- Package: `craft-ai`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: local

## Public exports observed in `src/lib.rs`

- `pub mod fetch;`
- `pub mod local;`
- `pub mod probe;`
- `pub use error::AiError;`
- `pub use provider::OpenAiCompat;`
- `pub use provider::{GenOpts, Provider, ProviderInfo};`
- `pub use registry::{Arch, MODELS, ModelEntry, Quality, by_id, fits, suggest};`
- `pub use translate::{PdfGrammar, Segment, TranslateGrammar, is_protected_token, segment, translate_segments};`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
