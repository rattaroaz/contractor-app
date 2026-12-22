# craft-ical

- Directory: `crates/ical`
- Package: `craft-ical`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub mod lines;`
- `pub mod rrule;`
- `pub mod values;`
- `pub mod zones;`
- `pub use lines::{ContentLine, Lines, Param, fold, param_value};`
- `pub use rrule::{Freq, Recurrence, format_rrule, parse_rrule};`
- `pub use values::When;`
- `pub use zones::{TimeZones, Transition, VTimezone, ZoneRules, write_vtimezone};`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
