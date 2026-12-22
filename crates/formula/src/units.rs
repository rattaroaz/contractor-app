use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::FormulaError;

/// Physical dimension used by unit arithmetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dim {
    /// Unitless.
    Scalar,
    /// Length.
    Length,
    /// Area.
    Area,
    /// Count / each.
    Count,
    /// Time.
    Time,
}

/// Supported estimate and takeoff units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Unit {
    /// Feet.
    Ft,
    /// Inches.
    In,
    /// Metres.
    M,
    /// Square feet.
    SqFt,
    /// Square metres.
    SqM,
    /// Linear feet (same dimension as feet).
    Lf,
    /// Each.
    Ea,
    /// Hours.
    Hr,
    /// Roofing squares (100 sq ft).
    Sq,
}

impl Unit {
    /// Parse a unit code.
    pub fn parse(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "ft" | "lf" | "feet" | "foot" => Some(Self::Ft),
            "in" | "inch" | "inches" => Some(Self::In),
            "m" | "meter" | "metre" => Some(Self::M),
            "sqft" | "sq_ft" | "sf" => Some(Self::SqFt),
            "sqm" | "sq_m" => Some(Self::SqM),
            "ea" | "each" => Some(Self::Ea),
            "hr" | "hour" | "hours" => Some(Self::Hr),
            "sq" | "square" | "squares" => Some(Self::Sq),
            _ => None,
        }
    }

    /// Canonical code.
    pub fn code(self) -> &'static str {
        match self {
            Self::Ft => "ft",
            Self::In => "in",
            Self::M => "m",
            Self::SqFt => "sqft",
            Self::SqM => "sqm",
            Self::Lf => "lf",
            Self::Ea => "ea",
            Self::Hr => "hr",
            Self::Sq => "sq",
        }
    }

    /// Dimension.
    pub fn dim(self) -> Dim {
        match self {
            Self::Ft | Self::In | Self::M | Self::Lf => Dim::Length,
            Self::SqFt | Self::SqM | Self::Sq => Dim::Area,
            Self::Ea => Dim::Count,
            Self::Hr => Dim::Time,
        }
    }

    /// Convert `amount` of this unit into `target`.
    pub fn convert(self, amount: Decimal, target: Unit) -> Result<Decimal, FormulaError> {
        if self == target || (matches!(self, Self::Ft | Self::Lf) && matches!(target, Self::Ft | Self::Lf)) {
            return Ok(amount);
        }
        if matches!((self, target), (Self::In, Self::Ft | Self::Lf)) {
            return amount
                .checked_div(Decimal::from(12))
                .ok_or_else(|| FormulaError::new("overflow", "unit conversion overflow"));
        }
        if matches!((self, target), (Self::Ft | Self::Lf, Self::In)) {
            return amount
                .checked_mul(Decimal::from(12))
                .ok_or_else(|| FormulaError::new("overflow", "unit conversion overflow"));
        }
        let base = to_base(self, amount)?;
        from_base(target, base, self.dim())
    }
}

fn to_base(unit: Unit, amount: Decimal) -> Result<Decimal, FormulaError> {
    let factor = match unit {
        Unit::Ft | Unit::Lf => Decimal::ONE,
        Unit::In => Decimal::ONE / Decimal::from(12),
        Unit::M => Decimal::new(328084, 5), // 3.28084 ft
        Unit::SqFt => Decimal::ONE,
        Unit::Sq => Decimal::from(100),
        Unit::SqM => Decimal::new(107639, 4), // 10.7639 sqft
        Unit::Ea | Unit::Hr => Decimal::ONE,
    };
    amount
        .checked_mul(factor)
        .ok_or_else(|| FormulaError::new("overflow", "unit conversion overflow"))
}

fn from_base(unit: Unit, base: Decimal, dim: Dim) -> Result<Decimal, FormulaError> {
    if unit.dim() != dim {
        return Err(FormulaError::new(
            "unit",
            format!("cannot convert {} to {}", dim_name(dim), unit.code()),
        ));
    }
    let factor = match unit {
        Unit::Ft | Unit::Lf => Decimal::ONE,
        Unit::In => Decimal::from(12),
        Unit::M => Decimal::ONE / Decimal::new(328084, 5),
        Unit::SqFt => Decimal::ONE,
        Unit::Sq => Decimal::ONE / Decimal::from(100),
        Unit::SqM => Decimal::ONE / Decimal::new(107639, 4),
        Unit::Ea | Unit::Hr => Decimal::ONE,
    };
    base.checked_mul(factor)
        .ok_or_else(|| FormulaError::new("overflow", "unit conversion overflow"))
}

fn dim_name(dim: Dim) -> &'static str {
    match dim {
        Dim::Scalar => "number",
        Dim::Length => "length",
        Dim::Area => "area",
        Dim::Count => "count",
        Dim::Time => "time",
    }
}

/// Multiply two quantities, applying length × length = area.
pub fn mul_units(left: Unit, right: Unit) -> Result<Unit, FormulaError> {
    match (left.dim(), right.dim()) {
        (Dim::Length, Dim::Length) => Ok(Unit::SqFt),
        (Dim::Scalar, d) | (d, Dim::Scalar) => {
            let _ = d;
            Ok(if left.dim() == Dim::Scalar { right } else { left })
        }
        _ => Err(FormulaError::new(
            "unit",
            format!("cannot multiply {} by {}", left.code(), right.code()),
        )),
    }
}
