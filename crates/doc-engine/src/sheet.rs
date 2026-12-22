use craft_xlsx::{
    Cell, CellRef, CellValue, Document, Limits, Package, Row, SheetEntry, SheetKind, StringItem, Visibility, Workbook,
    Worksheet,
};

use crate::DocError;

/// Neutral sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetData {
    /// Sheet name.
    pub name: String,
    /// Rows of cell text.
    pub rows: Vec<Vec<String>>,
}

/// Spreadsheet read/write.
pub trait SpreadsheetIo {
    /// Write an xlsx workbook.
    fn write_xlsx(&self, sheet: &SheetData) -> Result<Vec<u8>, DocError>;
    /// Read the first sheet.
    fn read_xlsx(&self, bytes: &[u8]) -> Result<SheetData, DocError>;
    /// Write CSV.
    fn write_csv(&self, sheet: &SheetData) -> Result<String, DocError>;
    /// Read CSV.
    fn read_csv(&self, text: &str) -> Result<SheetData, DocError>;
}

/// craft-xlsx + craft-csv adapter.
#[derive(Debug, Default)]
pub struct CraftSpreadsheet;

impl SpreadsheetIo for CraftSpreadsheet {
    fn write_xlsx(&self, sheet: &SheetData) -> Result<Vec<u8>, DocError> {
        let mut strings = Vec::new();
        let mut rows = Vec::new();
        for (r, row) in sheet.rows.iter().enumerate() {
            let mut cells = Vec::new();
            for (c, value) in row.iter().enumerate() {
                let idx = strings.len() as u32;
                strings.push(StringItem::plain(value));
                let at = CellRef::new(r as u32, c as u32);
                cells.push(Cell {
                    at,
                    value: CellValue::Shared(idx),
                    ..Cell::default()
                });
            }
            rows.push(Row {
                index: r as u32,
                cells,
                ..Row::default()
            });
        }
        let doc = Document {
            workbook: Workbook {
                sheets: vec![SheetEntry {
                    name: sheet.name.clone(),
                    sheet_id: 1,
                    visibility: Visibility::Visible,
                    rel_id: String::new(),
                    kind: SheetKind::Worksheet,
                    part: None,
                }],
                ..Workbook::default()
            },
            shared_strings: strings,
            worksheets: vec![Some(Worksheet {
                rows,
                ..Worksheet::default()
            })],
            ..Document::default()
        };
        doc.write().map_err(|e| DocError::Failed(e.to_string()))
    }

    fn read_xlsx(&self, bytes: &[u8]) -> Result<SheetData, DocError> {
        let mut package = Package::open(bytes, &Limits::default()).map_err(|e| DocError::Failed(e.to_string()))?;
        let workbook = package.workbook().map_err(|e| DocError::Failed(e.to_string()))?;
        let strings = package.shared_strings().map_err(|e| DocError::Failed(e.to_string()))?;
        let name = workbook.sheets[0].name.clone();
        let mut rows = Vec::new();
        package
            .sheet(&workbook.sheets[0], |row| {
                let mut line = Vec::new();
                for cell in &row.cells {
                    let value = cell.value.resolve(&strings, workbook.date_1904);
                    line.push(format!("{value:?}"));
                }
                rows.push(line);
                Ok(())
            })
            .map_err(|e| DocError::Failed(e.to_string()))?;
        Ok(SheetData { name, rows })
    }

    fn write_csv(&self, sheet: &SheetData) -> Result<String, DocError> {
        let mut out = String::new();
        for row in &sheet.rows {
            for (i, field) in row.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                craft_csv::push_field(&mut out, field, ',');
            }
            out.push('\n');
        }
        Ok(out)
    }

    fn read_csv(&self, text: &str) -> Result<SheetData, DocError> {
        let rows = craft_csv::records(text, ',', '"', 10_000, 1_000);
        Ok(SheetData {
            name: "csv".into(),
            rows,
        })
    }
}
