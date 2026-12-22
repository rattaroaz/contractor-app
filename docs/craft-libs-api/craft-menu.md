# craft-menu

- Directory: `crates/menu`
- Package: `craft-menu`
- Classification: **UI** (egui mentioned in Cargo.toml: True)
- Features: suite

## Public exports observed in `src/lib.rs`

- `pub mod bar;`
- `pub mod context;`
- `pub mod mac;`
- `pub mod ribbon;`
- `pub mod shortcuts;`
- `pub use bar::{MenuBarOutput, MenuBarUi};`
- `pub use craft_keymap::{Chord, CommandRef};`
- `pub use craft_ui::menu::Alternate;`
- `pub use customize::Customization;`
- `pub use documents::DOCUMENT_COMMAND_PREFIX;`
- `pub use driver::{Attempt, Backend, ClipboardKeys, CommandHook, Dispatch, Event, Gate, NativeMenu, REBUILD_RETRY, RebuildRetry};`
- `pub use help::{HelpCommand, HelpLabels, HelpLink, HelpMenu};`
- `pub use keymap::{ItemState, apply_keymap, apply_state};`
- `pub use keytips::{KeytipControl, Keytips, KeytipsOutput};`
- `pub use language::{LANGUAGE_COMMAND, LanguageChoice, LanguageLabels, LanguageMenu, LanguageRow};`
- `pub use layout::{Clash, Layout, LayoutOptions, Target, desktop_layout, layout, mac_layout, web_layout};`
- `pub use modal::{ModalRules, NAVIGATION_COMMANDS, PendingRule};`
- `pub use model::{`
- `pub use ribbon::{`
- `pub use theme::{THEME_COMMAND, ThemeChoice, ThemeLabels, ThemeMenu, ThemeRow};`
- `pub mod testing {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
