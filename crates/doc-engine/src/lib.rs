//! Headless document adapters. craft-libs types stay out of the public traits.

mod cad;
mod docx;
mod error;
mod ical;
mod pdf;
mod print;
mod sheet;

pub use cad::{CadLoader, CraftCadLoader, DrawPrim, DrawingModel, dxf_to_dwg};
pub use docx::{CraftDocx, DocxWriter};
pub use error::DocError;
pub use ical::{CalEvent, export_ics, import_ics};
pub use pdf::{CraftPdf, PdfReader, PdfWriter, RasterImage, rgba_to_png};
pub use print::{CraftPrintSpooler, PrintSpooler};
pub use sheet::{CraftSpreadsheet, SheetData, SpreadsheetIo};

/// Confirm this crate's dependency tree is the headless set. Callers use `cargo tree`.
pub fn headless_marker() -> &'static str {
    "ca-doc-engine"
}
