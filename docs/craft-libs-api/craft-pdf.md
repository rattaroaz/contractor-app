# craft-pdf

- Directory: `crates/pdf`
- Package: `craft-pdf`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: default

## Public exports observed in `src/lib.rs`

- `pub mod cos;`
- `pub mod crypt;`
- `pub mod filters;`
- `pub mod spool_raster;`
- `pub use hayro_interpret as interpret;`
- `pub mod settings;`
- `pub use hayro_syntax as syntax;`
- `pub use link::safe_url;`
- `pub use read::*;`
- `pub mod paths;`
- `pub mod raster;`
- `pub mod testing;`
- `pub mod write;`
- `pub mod write_raster;`
- `pub mod classic;`
- `pub mod fonts;`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
