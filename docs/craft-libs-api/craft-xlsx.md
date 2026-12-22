# craft-xlsx

- Directory: `crates/xlsx`
- Package: `craft-xlsx`
- Classification: **headless** (egui mentioned in Cargo.toml: False)
- Features: test-support

## Public exports observed in `src/lib.rs`

- `pub mod ns;`
- `pub mod testing;`
- `pub use craft_drawingml;`
- `pub use craft_sheet::{`
- `pub use document::{Document, DrawingPart, KeptPart, PivotCachePart, PivotTablePart, TablePart, Worksheet, XlsxKind};`
- `pub use drawing::{Anchor, Drawing, Item, Marker, ObjectKind, Placement};`
- `pub use external::{ExternalBook, ExternalLink, ExternalName, ExternalSheetData};`
- `pub use features::{`
- `pub use package::{Package, is_xlsb};`
- `pub use pivot::{`
- `pub use richdata::{CellPicture, MAX_PICTURE, MAX_PICTURES_TOTAL, MAX_RECORDS};`
- `pub use sheet::{Cell, CellFormula, CellValue, Column, FormulaKind, Row, SheetPart, iso_date_serial};`
- `pub use strings::{PhoneticProps, PhoneticRun, StringItem, TextRun, decode_xstring, encode_xstring, rich_text, t_el};`
- `pub use styles::{`
- `pub use workbook::{DefinedName, PivotCacheEntry, SheetEntry, SheetKind, Workbook};`
- `pub use write::num;`
- `pub enum Error {`
- `pub struct Limits {`

Observed at craft-libs SHA `5605b6cfd6592b4dd63af113949449e71cc97851`. APIs above are copied from source, not guessed.
