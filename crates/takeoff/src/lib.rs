//! 2D takeoff geometry, calibration, and unit conversion.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Takeoff error.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum TakeoffError {
    /// Invalid geometry or calibration.
    #[error("{0}")]
    Invalid(String),
}

/// Point in drawing coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// X.
    pub x: f64,
    /// Y.
    pub y: f64,
}

impl Point {
    /// Construct a point.
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Euclidean distance.
    pub fn distance(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

/// Polyline length in drawing units.
pub fn polyline_length(points: &[Point]) -> f64 {
    points.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// Closed perimeter: polyline plus closing edge when the path is open.
pub fn perimeter(points: &[Point]) -> f64 {
    if points.len() < 2 {
        return 0.0;
    }
    let mut length = polyline_length(points);
    if points.first() != points.last() {
        length += points[0].distance(*points.last().unwrap());
    }
    length
}

/// Shoelace area. Absolute value so winding order does not matter.
pub fn shoelace_area(points: &[Point]) -> f64 {
    if points.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..points.len() {
        let j = (i + 1) % points.len();
        sum += points[i].x * points[j].y - points[j].x * points[i].y;
    }
    (sum / 2.0).abs()
}

/// Area with rectangular holes subtracted.
pub fn area_minus_holes(outer: &[Point], holes: &[Vec<Point>]) -> f64 {
    let mut area = shoelace_area(outer);
    for hole in holes {
        area -= shoelace_area(hole);
    }
    area.max(0.0)
}

/// Count markers.
pub fn count_markers(points: &[Point]) -> usize {
    points.len()
}

/// Calibration from two drawing points and a known real length.
pub fn calibrate(a: Point, b: Point, known_length: f64) -> Result<f64, TakeoffError> {
    let drawing = a.distance(b);
    if drawing <= f64::EPSILON {
        return Err(TakeoffError::Invalid("calibration points must be distinct".into()));
    }
    if known_length <= 0.0 {
        return Err(TakeoffError::Invalid("known length must be positive".into()));
    }
    Ok(known_length / drawing)
}

/// Apply units-per-drawing-unit to a drawing length.
pub fn real_length(drawing_length: f64, units_per_drawing_unit: f64) -> f64 {
    drawing_length * units_per_drawing_unit
}

/// Apply scale to an area (scale is linear).
pub fn real_area(drawing_area: f64, units_per_drawing_unit: f64) -> f64 {
    drawing_area * units_per_drawing_unit * units_per_drawing_unit
}

/// Architectural scale label such as `1/4" = 1'-0"` when the ratio matches a common scale.
pub fn scale_label(units_per_drawing_unit: f64, drawing_unit: &str, real_unit: &str) -> String {
    if drawing_unit == "in" && real_unit == "ft" {
        let inches_on_drawing_per_foot = 1.0 / units_per_drawing_unit;
        let candidates = [
            (12.0, "1\" = 1'-0\""),
            (6.0, "1/2\" = 1'-0\""),
            (3.0, "1/4\" = 1'-0\""),
            (1.5, "1/8\" = 1'-0\""),
            (0.75, "1/16\" = 1'-0\""),
        ];
        for (inches, label) in candidates {
            if (inches_on_drawing_per_foot - inches).abs() < 0.05 {
                return label.into();
            }
        }
    }
    format!("1 {drawing_unit} = {units_per_drawing_unit:.4} {real_unit}")
}

/// Convert a quantity between estimate/takeoff units.
pub fn convert_units(amount: Decimal, from: &str, to: &str) -> Result<Decimal, TakeoffError> {
    let from_u = ca_formula::Unit::parse(from).ok_or_else(|| TakeoffError::Invalid(format!("unknown unit {from}")))?;
    let to_u = ca_formula::Unit::parse(to).ok_or_else(|| TakeoffError::Invalid(format!("unknown unit {to}")))?;
    from_u
        .convert(amount, to_u)
        .map_err(|e| TakeoffError::Invalid(e.message))
}

/// Snap `point` to the nearest vertex within `tolerance`.
pub fn snap_to_vertex(point: Point, vertices: &[Point], tolerance: f64) -> Point {
    vertices
        .iter()
        .copied()
        .filter(|v| v.distance(point) <= tolerance)
        .min_by(|a, b| a.distance(point).partial_cmp(&b.distance(point)).unwrap())
        .unwrap_or(point)
}

/// Parse a minimal ASCII DXF into polylines and layers. Used when the CAD adapter is unavailable.
pub fn parse_dxf_geometry(text: &str) -> (Vec<String>, Vec<(String, Vec<Point>)>) {
    let mut layers = Vec::new();
    let mut lines = Vec::new();
    let rows: Vec<&str> = text.lines().collect();
    let mut i = 0;
    let mut current_layer = "0".to_string();
    while i + 1 < rows.len() {
        let code = rows[i].trim();
        let value = rows[i + 1].trim();
        if code == "2" && i >= 2 && rows[i - 2].trim() == "LAYER" {
            layers.push(value.to_string());
        }
        if code == "0" && value == "LINE" {
            let mut x1 = 0.0;
            let mut y1 = 0.0;
            let mut x2 = 0.0;
            let mut y2 = 0.0;
            let mut layer = current_layer.clone();
            i += 2;
            while i + 1 < rows.len() && rows[i].trim() != "0" {
                match rows[i].trim() {
                    "8" => layer = rows[i + 1].trim().to_string(),
                    "10" => x1 = rows[i + 1].trim().parse().unwrap_or(0.0),
                    "20" => y1 = rows[i + 1].trim().parse().unwrap_or(0.0),
                    "11" => x2 = rows[i + 1].trim().parse().unwrap_or(0.0),
                    "21" => y2 = rows[i + 1].trim().parse().unwrap_or(0.0),
                    _ => {}
                }
                i += 2;
            }
            current_layer = layer.clone();
            lines.push((layer, vec![Point::new(x1, y1), Point::new(x2, y2)]));
            continue;
        }
        i += 2;
    }
    if layers.is_empty() {
        layers.push("0".into());
    }
    (layers, lines)
}

/// Read `$INSUNITS` from a DXF header when present.
pub fn dxf_insunits(text: &str) -> Option<i32> {
    let rows: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i + 1 < rows.len() {
        if rows[i].trim() == "9" && rows[i + 1].trim() == "$INSUNITS" {
            let mut j = i + 2;
            while j + 1 < rows.len() {
                if rows[j].trim() == "70" {
                    return rows[j + 1].trim().parse().ok();
                }
                if rows[j].trim() == "9" || rows[j].trim() == "0" {
                    break;
                }
                j += 2;
            }
        }
        i += 2;
    }
    None
}

/// Map DXF `$INSUNITS` to an estimate unit. 1 = inches, 2 = feet, 4 = millimetres, 6 = metres.
pub fn insunits_unit(code: i32) -> Option<&'static str> {
    match code {
        1 => Some("in"),
        2 => Some("ft"),
        4 => Some("m"),
        5 => Some("m"),
        6 => Some("m"),
        _ => None,
    }
}
