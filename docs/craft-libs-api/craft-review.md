# craft-review

- Directory: `crates/review`
- Package: `craft-review`
- Classification: **UI** (egui mentioned in Cargo.toml: True)
- Features: suite

## Public exports observed in `src/lib.rs`

- `pub mod annotate;`
- `pub mod comments;`
- `pub mod revisions;`
- `pub mod signature;`
- `pub mod versions;`
- `pub mod collab;`
- `pub mod ui;`
- `pub mod testing {`
- `pub use annotate::{`
- `pub use annotate::{AnnotationEdit, Placement};`
- `pub use comments::{`
- `pub use revisions::{Revision, RevisionAction, RevisionKind};`
- `pub use signature::{SavedSignature, SignatureDraft, SignatureImage, SignatureTab};`
- `pub use versions::{Branch, BranchId, BranchState, HistoryRow, Version, VersionId};`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
