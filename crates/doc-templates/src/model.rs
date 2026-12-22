use serde::{Deserialize, Serialize};

/// Template parse or validation failure.
#[derive(Debug, thiserror::Error)]
pub enum TemplateError {
    /// JSON could not be parsed.
    #[error("{0}")]
    Parse(String),
    /// Template is missing required structure.
    #[error("{0}")]
    Invalid(String),
}

/// Page geometry in PDF points.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PageSpec {
    /// `letter` or `a4`.
    #[serde(default = "default_size")]
    pub size: String,
    /// Margins in points: top, right, bottom, left.
    #[serde(default = "default_margins")]
    pub margins: [f32; 4],
}

fn default_size() -> String {
    "letter".into()
}

fn default_margins() -> [f32; 4] {
    [72.0, 72.0, 72.0, 72.0]
}

impl Default for PageSpec {
    fn default() -> Self {
        Self {
            size: default_size(),
            margins: default_margins(),
        }
    }
}

/// Named text style.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StyleSpec {
    /// Font size in points.
    #[serde(default = "default_font")]
    pub font_size: f32,
    /// Bold flag.
    #[serde(default)]
    pub bold: bool,
}

fn default_font() -> f32 {
    12.0
}

/// One template block.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    /// Plain text with merge fields.
    Text {
        /// Body.
        text: String,
        /// Optional style name.
        #[serde(default)]
        style: Option<String>,
        /// Optional visibility formula.
        #[serde(default)]
        show_if: Option<String>,
        /// Required merge fields that block finalization when missing.
        #[serde(default)]
        required: Vec<String>,
    },
    /// Rich text stored as plain paragraphs.
    RichText {
        /// Paragraphs.
        paragraphs: Vec<String>,
        /// Optional visibility formula.
        #[serde(default)]
        show_if: Option<String>,
    },
    /// Logo or image placeholder.
    Image {
        /// Merge field or literal label.
        #[serde(default)]
        src: String,
        /// Optional visibility formula.
        #[serde(default)]
        show_if: Option<String>,
    },
    /// Generic table.
    Table {
        /// Column headers.
        headers: Vec<String>,
        /// Row merge source, usually `lines`.
        #[serde(default)]
        rows_from: String,
        /// Optional visibility formula.
        #[serde(default)]
        show_if: Option<String>,
    },
    /// Estimate or proposal line items.
    LineItems {
        /// Optional visibility formula.
        #[serde(default)]
        show_if: Option<String>,
        /// Hide unit prices.
        #[serde(default)]
        hide_unit_prices: bool,
    },
    /// Totals block.
    Totals {
        /// Optional visibility formula.
        #[serde(default)]
        show_if: Option<String>,
    },
    /// Signature block.
    Signature {
        /// Role label.
        #[serde(default)]
        role: String,
        /// Optional visibility formula.
        #[serde(default)]
        show_if: Option<String>,
    },
    /// Force a new page.
    PageBreak,
    /// Vertical spacer in points.
    Spacer {
        /// Height.
        #[serde(default = "default_spacer")]
        height: f32,
    },
}

fn default_spacer() -> f32 {
    16.0
}

/// Full document template.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Template {
    /// Display name.
    pub name: String,
    /// Kind.
    #[serde(default)]
    pub kind: String,
    /// Page.
    #[serde(default)]
    pub page: PageSpec,
    /// Header text.
    #[serde(default)]
    pub header: String,
    /// Footer text.
    #[serde(default)]
    pub footer: String,
    /// Named styles.
    #[serde(default)]
    pub styles: std::collections::BTreeMap<String, StyleSpec>,
    /// Blocks.
    pub blocks: Vec<Block>,
    /// Client documents never render internal cost fields.
    #[serde(default = "default_true")]
    pub client_document: bool,
}

fn default_true() -> bool {
    true
}

/// Parse template JSON.
pub fn parse_template(body: &str) -> Result<Template, TemplateError> {
    serde_json::from_str(body).map_err(|e| TemplateError::Parse(e.to_string()))
}

/// Validate required structure.
pub fn validate_template(template: &Template) -> Result<(), TemplateError> {
    if template.name.trim().is_empty() {
        return Err(TemplateError::Invalid("template name is required".into()));
    }
    if template.blocks.is_empty() {
        return Err(TemplateError::Invalid("template needs at least one block".into()));
    }
    if !matches!(template.page.size.as_str(), "letter" | "a4") {
        return Err(TemplateError::Invalid("page size must be letter or a4".into()));
    }
    Ok(())
}
