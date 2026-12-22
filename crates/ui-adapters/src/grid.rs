/// Column measurement recorded by a grid spike.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnMeasure {
    /// Header text.
    pub header: String,
    /// Width in points.
    pub width: f32,
    /// Gap to the next column.
    pub gap: f32,
}

/// Neutral grid model.
pub trait GridModel {
    /// Row count.
    fn row_count(&self) -> usize;
    /// Column headers.
    fn headers(&self) -> &[String];
    /// Cell text.
    fn cell(&self, row: usize, col: usize) -> String;
}

/// Business-list grid: content-sized columns, no spreadsheet chrome.
pub trait BusinessGrid {
    /// Measure columns for the current model.
    fn measure(&self, model: &dyn GridModel) -> Vec<ColumnMeasure>;
}

/// Content-sized column widths from header and sampled cell text.
pub fn content_widths(model: &dyn GridModel, sample_rows: usize) -> Vec<ColumnMeasure> {
    let headers = model.headers();
    let mut widths = headers
        .iter()
        .map(|h| (h.len() as f32) * 8.0 + 16.0)
        .collect::<Vec<_>>();
    let rows = model.row_count().min(sample_rows);
    for r in 0..rows {
        for (c, width) in widths.iter_mut().enumerate() {
            let cell = model.cell(r, c);
            *width = width.max((cell.chars().count() as f32) * 8.0 + 16.0);
        }
    }
    let gap = 8.0;
    headers
        .iter()
        .enumerate()
        .map(|(i, h)| ColumnMeasure {
            header: h.clone(),
            width: widths[i].max(48.0),
            gap,
        })
        .collect()
}
