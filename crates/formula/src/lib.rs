//! Spreadsheet-style formula language for estimates and assemblies.
//!
//! Grammar is documented in `docs/formula-language.md`. Evaluation never panics:
//! unknown variables, unit errors, and sandbox limits become [`Value::Error`].

mod eval;
mod parse;
mod token;
mod units;

pub use eval::{Context, Limits, evaluate, evaluate_parsed};
pub use parse::{Ast, parse, pretty};
pub use token::{Token, tokenize};
pub use units::{Dim, Unit};

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Maximum expression length accepted by the sandbox.
pub const MAX_LEN: usize = 4096;
/// Maximum AST depth.
pub const MAX_DEPTH: usize = 32;
/// Maximum evaluation steps.
pub const MAX_STEPS: usize = 10_000;

/// Formula failure. Callers display [`FormulaError::message`] in the cell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct FormulaError {
    /// Stable code.
    pub code: String,
    /// Human message.
    pub message: String,
}

impl FormulaError {
    /// Build an error.
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Runtime value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    /// Unitless decimal.
    Number(Decimal),
    /// Quantity with a unit.
    Quantity {
        /// Amount.
        amount: Decimal,
        /// Unit.
        unit: Unit,
    },
    /// Money in minor units.
    Money {
        /// Minor units.
        minor: i64,
        /// ISO currency.
        currency: String,
    },
    /// Boolean.
    Bool(bool),
    /// Text.
    Text(String),
    /// ISO date `YYYY-MM-DD`.
    Date(String),
    /// Cell error. Never a panic.
    Error(FormulaError),
}

impl Value {
    /// True when this is an error value.
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Error(_))
    }

    /// Display text for a grid cell.
    pub fn display(&self) -> String {
        match self {
            Self::Number(n) => n.normalize().to_string(),
            Self::Quantity { amount, unit } => format!("{} {}", amount.normalize(), unit.code()),
            Self::Money { minor, currency } => {
                let sign = if *minor < 0 { "-" } else { "" };
                let abs = minor.unsigned_abs();
                format!("{sign}{currency} {}.{:02}", abs / 100, abs % 100)
            }
            Self::Bool(v) => {
                if *v {
                    "true".into()
                } else {
                    "false".into()
                }
            }
            Self::Text(t) | Self::Date(t) => t.clone(),
            Self::Error(err) => format!("#ERR {}", err.message),
        }
    }
}

/// Parse and evaluate `source` against `ctx`.
pub fn eval(source: &str, ctx: &Context) -> Value {
    match parse(source) {
        Ok(ast) => evaluate_parsed(&ast, ctx),
        Err(err) => Value::Error(err),
    }
}

/// Collect variable names referenced by `source`.
pub fn referenced_vars(source: &str) -> Result<Vec<String>, FormulaError> {
    Ok(parse(source)?.vars())
}

/// Detect a circular reference among named formulas. Returns the cycle path.
pub fn detect_cycle(formulas: &[(String, String)]) -> Result<Vec<String>, FormulaError> {
    eval::topo_order(formulas).map(|_| Vec::new()).or_else(|err| {
        if err.code == "cycle" {
            Ok(err.message.split(" -> ").map(str::to_string).collect())
        } else {
            Err(err)
        }
    })
}

/// Deterministic evaluation order for named formulas.
pub fn evaluation_order(formulas: &[(String, String)]) -> Result<Vec<String>, FormulaError> {
    eval::topo_order(formulas)
}
