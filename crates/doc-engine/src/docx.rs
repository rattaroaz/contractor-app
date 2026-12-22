use craft_wordmodel::Document;

use crate::DocError;

/// DOCX read/write.
pub trait DocxWriter {
    /// Write plain text paragraphs to DOCX bytes.
    fn write_text(&self, text: &str) -> Result<Vec<u8>, DocError>;
    /// Read DOCX bytes back to plain text.
    fn read_text(&self, bytes: &[u8]) -> Result<String, DocError>;
}

/// craft-docx adapter.
#[derive(Debug, Default)]
pub struct CraftDocx;

impl DocxWriter for CraftDocx {
    fn write_text(&self, text: &str) -> Result<Vec<u8>, DocError> {
        let doc = Document::from_text(text);
        craft_docx::write(&doc).map_err(|e| DocError::Failed(e.to_string()))
    }

    fn read_text(&self, bytes: &[u8]) -> Result<String, DocError> {
        let doc = craft_docx::read(bytes).map_err(|e| DocError::Failed(e.to_string()))?;
        let mut out = String::new();
        for block in doc.body.iter() {
            if let craft_wordmodel::Block::Para(p) = &**block {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&p.plain_text());
            }
        }
        Ok(out)
    }
}
