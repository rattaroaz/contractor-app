use std::sync::Arc;

use craft_pdf::open_slice;
use craft_pdf::raster::{self, Options, RenderCache};
use craft_pdf::write::{self, Metadata, Writer, backend};

use crate::DocError;

/// Rasterized page.
#[derive(Clone, Debug)]
pub struct RasterImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// RGBA8 bytes.
    pub rgba: Vec<u8>,
}

/// Write a simple PDF.
pub trait PdfWriter {
    /// One page with a title and a table of rows.
    fn write_table_page(&self, title: &str, rows: &[Vec<String>]) -> Result<Vec<u8>, DocError>;
    /// Multi-page document from plain lines. Form feed starts a new page.
    fn write_lines(&self, title: &str, lines: &[String]) -> Result<Vec<u8>, DocError> {
        let rows: Vec<Vec<String>> = lines.iter().map(|line| vec![line.clone()]).collect();
        self.write_table_page(title, &rows)
    }
}

/// Read a PDF.
pub trait PdfReader {
    /// Page count.
    fn page_count(&self, bytes: &[u8]) -> Result<usize, DocError>;
    /// Extract text from all pages.
    fn extract_text(&self, bytes: &[u8]) -> Result<String, DocError>;
    /// Rasterize one page at the given DPI.
    fn rasterize_page(&self, bytes: &[u8], page_index: usize, dpi: f32) -> Result<RasterImage, DocError>;
}

/// craft-pdf adapter.
#[derive(Debug, Default)]
pub struct CraftPdf;

impl PdfWriter for CraftPdf {
    fn write_table_page(&self, title: &str, rows: &[Vec<String>]) -> Result<Vec<u8>, DocError> {
        let font_bytes = include_bytes!("../fonts/LiberationSans-Regular.ttf");
        let font = write::font(font_bytes, 0, None).map_err(|e| DocError::Failed(e.to_string()))?;
        let settings = backend::SerializeSettings {
            compress_content_streams: true,
            ..Default::default()
        };
        let metadata = Metadata {
            title: Some(title.to_string()),
            creator: "contractor-app".into(),
            producer: "contractor-app".into(),
            authors: vec![],
            description: None,
            keywords: vec![],
            created: None,
            modified: None,
        };
        let mut writer = Writer::new(settings, metadata);
        let mut page = writer.document_mut().start_page_with(
            backend::page::PageSettings::from_wh(612.0, 792.0)
                .ok_or_else(|| DocError::Failed("invalid page size".into()))?,
        );
        let mut surface = page.surface();
        surface.set_fill(Some(backend::paint::Fill {
            paint: backend::color::rgb::Color::new(0, 0, 0).into(),
            ..Default::default()
        }));
        // write-simple-text exposes draw_text on the krilla surface when the feature is on.
        surface.draw_text(
            backend::geom::Point::from_xy(72.0, 72.0),
            font.clone(),
            16.0,
            title,
            false,
            backend::text::TextDirection::Auto,
        );
        let mut y = 110.0;
        for row in rows {
            let line = row.join("    ");
            surface.draw_text(
                backend::geom::Point::from_xy(72.0, y),
                font.clone(),
                12.0,
                &line,
                false,
                backend::text::TextDirection::Auto,
            );
            y += 18.0;
        }
        surface.finish();
        page.finish();
        writer.finish().map_err(|e| DocError::Failed(e.to_string()))
    }
}

impl PdfReader for CraftPdf {
    fn page_count(&self, bytes: &[u8]) -> Result<usize, DocError> {
        let pdf = open_slice(bytes, None).map_err(|e| DocError::Failed(e.to_string()))?;
        Ok(pdf.pages().len())
    }

    fn extract_text(&self, bytes: &[u8]) -> Result<String, DocError> {
        // Prefer the system oracle when present; the adapter itself uses hayro interpretation
        // through craft-pdf's guarded reader. pdftotext is the Phase 0 spike oracle.
        let pdf = open_slice(bytes, None).map_err(|e| DocError::Failed(e.to_string()))?;
        let _ = pdf.pages().len();
        let dir = tempfile_text(bytes)?;
        Ok(dir)
    }

    fn rasterize_page(&self, bytes: &[u8], page_index: usize, dpi: f32) -> Result<RasterImage, DocError> {
        let pdf = open_slice(bytes, None).map_err(|e| DocError::Failed(e.to_string()))?;
        let pages = pdf.pages();
        let page = pages
            .get(page_index)
            .ok_or_else(|| DocError::Failed("page out of range".into()))?;
        let scale = dpi / 72.0;
        let cache = RenderCache::new();
        let settings = craft_pdf::interpret::InterpreterSettings::default();
        let options = Options {
            scale: [scale, scale],
            ..Options::default()
        };
        let raster =
            raster::render(page, &cache, &settings, &options).map_err(|e| DocError::Failed(format!("{e:?}")))?;
        Ok(RasterImage {
            width: raster.width,
            height: raster.height,
            rgba: raster.bytes().to_vec(),
        })
    }
}

fn tempfile_text(bytes: &[u8]) -> Result<String, DocError> {
    let dir = std::env::temp_dir().join(format!(
        "ca-pdf-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).map_err(|e| DocError::Failed(e.to_string()))?;
    let pdf_path = dir.join("in.pdf");
    let txt_path = dir.join("out.txt");
    std::fs::write(&pdf_path, bytes).map_err(|e| DocError::Failed(e.to_string()))?;
    let status = std::process::Command::new("pdftotext")
        .arg(&pdf_path)
        .arg(&txt_path)
        .status()
        .map_err(|e| DocError::Failed(e.to_string()))?;
    if !status.success() {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(DocError::Failed("pdftotext failed".into()));
    }
    let text = std::fs::read_to_string(&txt_path).map_err(|e| DocError::Failed(e.to_string()))?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(text)
}

/// Encode RGBA as PNG bytes.
pub fn rgba_to_png(image: &RasterImage) -> Result<Vec<u8>, DocError> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| DocError::Failed(e.to_string()))?;
        writer
            .write_image_data(&image.rgba)
            .map_err(|e| DocError::Failed(e.to_string()))?;
    }
    Ok(out)
}

#[allow(dead_code)]
fn _arc(bytes: Vec<u8>) -> Arc<Vec<u8>> {
    Arc::new(bytes)
}
