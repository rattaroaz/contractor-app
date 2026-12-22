# craft-host

- Directory: `crates/host`
- Package: `craft-host`
- Classification: **UI** (egui mentioned in Cargo.toml: True)
- Features: ui

## Public exports observed in `src/lib.rs`

- `pub mod queue;`
- `pub mod target;`
- `pub mod time;`
- `pub use files::{`
- `pub use services::ThreadJobs;`
- `pub use services::{AppIconSource, AppInfo, Commands, InlineJobs, Jobs, ManualJobs, MemorySections, NoCommands, Section, SectionStore, Wake};`
- `pub use ui::HostScope;`
- `pub struct Host {`
- `pub struct HostBuilder {`
- `pub fn default_jobs() -> Arc<dyn Jobs> {`
- `pub fn default_jobs() -> Arc<dyn Jobs> {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
