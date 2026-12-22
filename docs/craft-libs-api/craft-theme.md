# craft-theme

- Directory: `crates/theme`
- Package: `craft-theme`
- Classification: **UI** (egui mentioned in Cargo.toml: True)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub mod app_icons;`
- `pub mod code;`
- `pub mod color;`
- `pub mod contrast;`
- `pub mod dump;`
- `pub mod edit;`
- `pub mod format;`
- `pub mod graph;`
- `pub mod icon_pack;`
- `pub mod palettes;`
- `pub mod ramp;`
- `pub mod report;`
- `pub mod scale;`
- `pub mod selection;`
- `pub mod sizes;`
- `pub mod variant;`
- `pub use app_sizes::{AppSizes, SizeMap, SizeValue};`
- `pub use builtins::builtins;`
- `pub use color::{Hsb, Lab, Oklab, Oklch, Rgba, Srgba};`
- `pub use color_model::{`
- `pub use contrast::{contrast_ratio, ensure_contrast, extreme_ink, non_text_contrast_min, relative_luminance, text_contrast_min};`
- `pub use derive::{Anchoring, ContrastCheck, PassMove, Ramps, over};`
- `pub use explain::{ColorOrigin, Explained, PairReport, SizeLayer, SizeOrigin, explain, explain_sized};`
- `pub use id::{`
- `pub use identify::{Identify, identifiable_outline, visible_hover};`
- `pub use parts::{`
- `pub use ramp::{Mode, Ramp, RampKind};`
- `pub use resolve::{Resolved, resolve, resolve_sized};`
- `pub use scale::{Duration, Easing, Elevation, Opacity, Radius, Space, Stroke};`
- `pub use selection::{`
- `pub use shows::where_it_shows;`
- `pub use stateful::{FlagMask, Flags, Mix, Resolve, StateMix, Stateful};`
- `pub use theme::{`
- `pub use token_group::{GroupValues, TokenGroup};`
- `pub use tokens::{`
- `pub use values::{ColorSource, ControlDerivation};`
- `pub use variant::{CustomVariant, Emphasis, RadiusStep, Variant, VariantLook};`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
