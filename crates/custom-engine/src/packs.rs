//! Trade pack manifests and bundled pack loading.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Pack manifest.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PackManifest {
    /// Pack id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Semver.
    pub version: String,
    /// Minimum app version.
    pub min_app_version: String,
    /// Pack body.
    #[serde(flatten)]
    pub body: Value,
}

/// Bundled pack ids in install order. Painting is first.
pub fn bundled_pack_ids() -> &'static [&'static str] {
    &["painting", "gc", "remodel", "mep", "roofing"]
}

/// Load a bundled pack JSON document.
pub fn load_bundled_pack(id: &str) -> Result<Value, String> {
    let raw = match id {
        "painting" => include_str!("../../../packs/painting/pack.json"),
        "gc" => include_str!("../../../packs/gc/pack.json"),
        "remodel" => include_str!("../../../packs/remodel/pack.json"),
        "mep" => include_str!("../../../packs/mep/pack.json"),
        "roofing" => include_str!("../../../packs/roofing/pack.json"),
        other => return Err(format!("unknown pack {other}")),
    };
    serde_json::from_str(raw).map_err(|err| err.to_string())
}

/// Validate required manifest fields.
pub fn validate_manifest(pack: &Value) -> Result<(), String> {
    for key in ["id", "name", "version", "min_app_version"] {
        if pack.get(key).and_then(Value::as_str).unwrap_or("").is_empty() {
            return Err(format!("manifest {key} is required"));
        }
    }
    Ok(())
}

/// Stable hash of a pack document.
pub fn pack_hash(pack: &Value) -> String {
    hex::encode(Sha256::digest(pack.to_string().as_bytes()))
}
