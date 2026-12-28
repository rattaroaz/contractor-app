use craft_dxf::model::Document;

use crate::DocError;

/// Neutral drawing primitive.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawPrim {
    /// Entity kind.
    pub kind: String,
    /// Layer name.
    pub layer: String,
    /// Vertices in drawing coordinates.
    pub points: Vec<(f64, f64)>,
}

/// Neutral drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawingModel {
    /// Layer names.
    pub layers: Vec<String>,
    /// Primitives.
    pub entities: Vec<DrawPrim>,
}

/// Load DXF or DWG into the neutral model.
pub trait CadLoader {
    /// Load ASCII DXF.
    fn load_dxf(&self, bytes: &[u8]) -> Result<DrawingModel, DocError>;
    /// Load DWG. Returns the DWG version and the converted drawing.
    fn load_dwg(&self, bytes: &[u8]) -> Result<(String, DrawingModel), DocError>;
}

/// craft-dxf / craft-dwg adapter.
#[derive(Debug, Default)]
pub struct CraftCadLoader;

impl CadLoader for CraftCadLoader {
    fn load_dxf(&self, bytes: &[u8]) -> Result<DrawingModel, DocError> {
        let tags = craft_dxf::parse(bytes).map_err(|e| DocError::Failed(e.to_string()))?;
        let doc = Document::read(&tags);
        let mut layers = Vec::new();
        for layer in doc.layers() {
            layers.push(layer.name.clone());
        }
        let mut entities = Vec::new();
        for record in &doc.entities {
            let kind = record.kind.to_string();
            let layer = record.groups().s(8).unwrap_or_else(|| "0".into());
            let mut points = Vec::new();
            if let (Some(x), Some(y)) = (record.groups().f(10), record.groups().f(20)) {
                points.push((x, y));
            }
            if let (Some(x), Some(y)) = (record.groups().f(11), record.groups().f(21)) {
                points.push((x, y));
            }
            entities.push(DrawPrim { kind, layer, points });
        }
        Ok(DrawingModel { layers, entities })
    }

    fn load_dwg(&self, bytes: &[u8]) -> Result<(String, DrawingModel), DocError> {
        let version = craft_dwg::version(bytes).unwrap_or_else(|| "unknown".into());
        craft_dwg::allow_in_process();
        let dxf = craft_dwg::dwg_to_dxf(bytes).map_err(DocError::Failed)?;
        let model = self.load_dxf(&dxf)?;
        Ok((version, model))
    }
}

/// Convert ASCII DXF bytes to a DWG payload for sample plans.
pub fn dxf_to_dwg(dxf: &[u8]) -> Result<Vec<u8>, DocError> {
    craft_dwg::allow_in_process();
    craft_dwg::dxf_to_dwg(dxf).map_err(DocError::Failed)
}
