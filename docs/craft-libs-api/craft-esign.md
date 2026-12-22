# craft-esign

- Directory: `crates/esign`
- Package: `craft-esign`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub use error::{Error, Result};`
- `pub use types::{`
- `pub trait Envelopes {`
- `pub trait EventIntake {`
- `pub trait SigningService: Envelopes + EventIntake {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
