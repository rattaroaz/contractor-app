//! Template model, merge fields, conditional blocks, and detail levels.

mod merge;
mod model;
mod render;
mod seed;

pub use merge::{MergeContext, ResolveMode, format_currency_minor, resolve_text};
pub use model::{Block, PageSpec, StyleSpec, Template, TemplateError, parse_template, validate_template};
pub use render::{RenderedDocument, detail_lines, render_template};
pub use seed::{default_templates, seed_template_json};

/// Font license recorded for embedded proposal PDFs.
pub const FONT_LICENSE: &str = "Liberation Sans, SIL Open Font License 1.1";
