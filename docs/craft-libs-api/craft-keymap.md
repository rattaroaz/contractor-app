# craft-keymap

- Directory: `crates/keymap`
- Package: `craft-keymap`
- Classification: **UI** (egui mentioned in Cargo.toml: True)
- Features: egui

## Public exports observed in `src/lib.rs`

- `pub mod chord;`
- `pub mod command;`
- `pub mod editor;`
- `pub mod egui;`
- `pub mod global;`
- `pub mod import;`
- `pub mod keymap;`
- `pub mod keytips;`
- `pub mod layout;`
- `pub mod mnemonic;`
- `pub mod profiles;`
- `pub mod reserved;`
- `pub mod scope;`
- `pub use chord::foreign::Flavor;`
- `pub use chord::{Button, Chord, Click, Key, MAX_CHORD_TEXT, Mods, ParseError, Platform, PressKind, Trigger};`
- `pub use command::{CommandRef, MAX_KEY};`
- `pub use commands::KeymapCommands;`
- `pub use editor::{ClickRecorded, DOUBLE_PRESS, EditSession, MAX_UNDO, MAX_UNDO_BYTES, Recorded, Recorder};`
- `pub use import::{`
- `pub use keymap::{`
- `pub use layout::{COMMON_SYMBOLS, KeyInput, Layout, SYMBOL_TABLE, SymbolLayout};`
- `pub use matcher::{Hit, Matcher, Press};`
- `pub use parity::ReturnGlyph;`
- `pub use profiles::{Builtins, MAX_EXPORT_BYTES, MAX_SET_NAME, MAX_SETS, ProfileError, Profiles, SetProblem};`
- `pub use scope::{Active, CommandScope, MAX_SCOPE_NAME, Scope, ScopeKind, Scopes};`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
