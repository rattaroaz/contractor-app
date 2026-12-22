# craft-timeline

- Directory: `crates/timeline`
- Package: `craft-timeline`
- Classification: **UI** (egui mentioned in Cargo.toml: True)
- Features: suite

## Public exports observed in `src/lib.rs`

- `pub mod ale;`
- `pub mod build;`
- `pub mod cache;`
- `pub mod clips;`
- `pub mod clock;`
- `pub mod edl;`
- `pub mod fcp7;`
- `pub mod fcpxml;`
- `pub mod frames;`
- `pub mod fx;`
- `pub mod interchange;`
- `pub mod markers;`
- `pub mod model;`
- `pub mod otio;`
- `pub mod path;`
- `pub mod preflight;`
- `pub mod rate;`
- `pub mod rates;`
- `pub mod report;`
- `pub mod time;`
- `pub mod timecode;`
- `pub mod ui;`
- `pub use build::Imported;`
- `pub use cache::{FrameCache, FrameCacheKey, FramePlayhead, FrameSize};`
- `pub use clips::{ClipEdge, ClipEdit, EdgeHit, EdgeZones, SnapTargets, TrimKind, edge_at, selection_trim, snap_time, snap_time_except};`
- `pub use clock::{ClockEvent, Follow, FollowMode, PlaybackClock, PlaybackState};`
- `pub use frames::{CancelToken, FrameRenderer, FrameServer, FrameStats, PlaybackRequest, playback_plan, prefetch_depth};`
- `pub use interchange::{Error, ExportOptions, FcpxmlVersion, Format, ImportOptions, Result, decode_text, detect_text};`
- `pub use markers::{Marker, MarkerColor, MarkerId, Srgb8};`
- `pub use model::{`
- `pub use rates::{FrameRate, PixelAspect, SampleRate};`
- `pub use report::{Level, Report, ReportEntry};`
- `pub use time::{TICKS_PER_SECOND, Tick, TimeRange, TimeView};`
- `pub use timecode::{TimeDisplay, TimeFormat, TimecodeError, format_time, parse_frames, parse_time};`
- `pub mod testing {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
