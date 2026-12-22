//! Thin UI adapter traits. craft-libs and egui types stay out of trait signatures.

mod grid;
mod shell;

pub use grid::{BusinessGrid, ColumnMeasure, GridModel, content_widths};
pub use shell::{AppShell, AutomationBridge, Dialogs, SettingsStore, ThemeMode};

/// Shared 8 px column gap used by business grids.
pub fn column_gap() -> f32 {
    let gap = egui::vec2(8.0, 0.0);
    gap.x
}

/// Adapter error.
#[derive(Debug, thiserror::Error)]
pub enum UiError {
    /// UI failure.
    #[error("{0}")]
    Failed(String),
}
