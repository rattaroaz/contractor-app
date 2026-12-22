# craft-settings

- Directory: `crates/settings`
- Package: `craft-settings`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: testing

## Public exports observed in `src/lib.rs`

- `pub mod document;`
- `pub mod error;`
- `pub mod files;`
- `pub mod migrate;`
- `pub mod presets;`
- `pub mod remember;`
- `pub mod paths;`
- `pub mod profiles;`
- `pub mod recovery;`
- `pub mod store;`
- `pub mod testing;`
- `pub use document::MergeRule;`
- `pub use error::{LoadReport, MigrateError, ReadOnlyReason, SaveStatus, SectionError, SettingsError, Source, TickResult};`
- `pub use files::DiskFiles;`
- `pub use files::LocalStorage;`
- `pub use files::{Items, LocalStorageFiles};`
- `pub type BrowserFiles = LocalStorageFiles;`
- `pub use files::SettingsFiles;`
- `pub use migrate::LegacyFile;`
- `pub use paths::{Location, Portable, Probe, Resolved, Rule};`
- `pub use profiles::{ProfileError, Profiles};`
- `pub use remember::{Remembered, RememberedSection};`
- `pub use store::{OpenOptions, SettingsStore, SharedSettings};`
- `pub use toml_edit::DocumentMut;`
- `pub trait Settings: Serialize + DeserializeOwned + Default + Clone + PartialEq {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
