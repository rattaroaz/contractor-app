use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::DomainError;

/// Unit code such as `sqft`, `lf`, `ea`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Unit(String);

impl Unit {
    /// Parse a lowercase unit code.
    pub fn parse(code: &str) -> Result<Self, DomainError> {
        if !code.is_empty()
            && code
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            Ok(Self(code.to_string()))
        } else {
            Err(DomainError::Invalid(format!("invalid unit {code}")))
        }
    }

    /// Code text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Quantity stored as a decimal (never a binary float) plus a unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quantity {
    amount: Decimal,
    unit: Unit,
}

impl Quantity {
    /// Construct from a decimal string.
    pub fn parse(amount: &str, unit: Unit) -> Result<Self, DomainError> {
        let amount =
            Decimal::from_str_exact(amount).map_err(|_| DomainError::Invalid(format!("invalid quantity {amount}")))?;
        Ok(Self { amount, unit })
    }

    /// Decimal amount.
    pub fn amount(&self) -> Decimal {
        self.amount
    }

    /// Unit.
    pub fn unit(&self) -> &Unit {
        &self.unit
    }

    /// Canonical decimal string for storage.
    pub fn amount_text(&self) -> String {
        self.amount.normalize().to_string()
    }
}
