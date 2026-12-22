# craft-dialogs

- Directory: `crates/dialogs`
- Package: `craft-dialogs`
- Classification: **UI** (egui mentioned in Cargo.toml: True)
- Features: suite

## Public exports observed in `src/lib.rs`

- `pub mod save;`
- `pub mod service;`
- `pub mod ui;`
- `pub mod testing {`
- `pub use filter::Filter;`
- `pub use craft_host::Wake;`
- `pub type ShowHook = Box<dyn FnMut(&mut dyn FnMut())>;`
- `pub type Override = Box<dyn FnMut(&Request) -> Answer>;`
- `pub enum Kind {`
- `pub struct FileDialog {`
- `pub const FORMAT_LABEL: &str = "Format:";`
- `pub enum MessageLevel {`
- `pub enum MessageButtons {`
- `pub enum MessageResult {`
- `pub struct Message {`
- `pub enum Request {`
- `pub enum Answer {`
- `pub struct Dialogs<T> {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
