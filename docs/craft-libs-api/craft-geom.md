# craft-geom

- Directory: `crates/geom`
- Package: `craft-geom`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: (none declared or default only)

## Public exports observed in `src/lib.rs`

- `pub mod anchors;`
- `pub mod arc;`
- `pub mod bez;`
- `pub mod corners;`
- `pub mod curvature;`
- `pub mod hit;`
- `pub mod path;`
- `pub mod projective;`
- `pub mod recognize;`
- `pub mod shapes;`
- `pub mod snap;`
- `pub use anchors::Anchors;`
- `pub use arc::ArcPath;`
- `pub use kurbo;`
- `pub use kurbo::{Affine, BezPath, CubicBez, Line, ParamCurve, PathEl, PathSeg, Point, Rect, Shape, Size, Vec2};`
- `pub use path::{Anchor, AnchorKind, FillRule, PathData, SubPath};`
- `pub use projective::Homography;`
- `pub const EPS: f64 = 1e-9;`
- `pub const MAX_FLATTEN_PER_CURVE: f64 = 4096.0;`
- `pub const MAX_FLATTEN_LENGTH: f64 = 1e60;`
- `pub const MIN_FLATTEN_TOLERANCE: f64 = 1e-100;`
- `pub fn flatten(path: impl IntoIterator<Item = PathEl>, tolerance: f64, mut callback: impl FnMut(PathEl)) {`
- `pub fn union_opt(a: Option<Rect>, b: Option<Rect>) -> Option<Rect> {`
- `pub fn normalize_deg(mut a: f64) -> f64 {`
- `pub fn constrain_angle(v: Vec2, step_deg: f64) -> Vec2 {`
- `pub fn constrain_angle_from(v: Vec2, step_deg: f64, base_deg: f64) -> Vec2 {`
- `pub fn constrain_axes(deg: f64) -> Option<Affine> {`
- `pub fn rotate_deg(deg: f64) -> Affine {`
- `pub fn constrain_rotation(base: f64) -> Option<f64> {`
- `pub fn rect_from_points(a: Point, b: Point) -> Rect {`
- `pub fn reference_point(r: Rect, index: usize) -> Point {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
