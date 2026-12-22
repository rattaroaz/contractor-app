//! 3-way match of PO, receipt, and vendor bill lines.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Quantity and price tolerances as fractions (`0.02` = 2%).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchTolerances {
    /// Quantity tolerance fraction.
    pub quantity_pct: Decimal,
    /// Price tolerance fraction.
    pub price_pct: Decimal,
}

impl Default for MatchTolerances {
    fn default() -> Self {
        Self {
            quantity_pct: Decimal::new(2, 2),
            price_pct: Decimal::new(2, 2),
        }
    }
}

/// One comparable line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchLine {
    /// PO quantity.
    pub ordered_qty: Decimal,
    /// Received quantity.
    pub received_qty: Decimal,
    /// Billed quantity.
    pub billed_qty: Decimal,
    /// PO unit cost in minor units.
    pub po_unit_cost_minor: i64,
    /// Bill unit cost in minor units.
    pub bill_unit_cost_minor: i64,
}

/// Match outcome.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchResult {
    /// `matched` or `exception`.
    pub status: String,
    /// Human reasons.
    pub reasons: Vec<String>,
    /// Outstanding quantity still expected.
    pub backorder_qty: Decimal,
}

/// Compare PO, receipt, and bill quantities and prices.
pub fn three_way_match(lines: &[MatchLine], tolerances: &MatchTolerances) -> MatchResult {
    let mut reasons = Vec::new();
    let mut backorder = Decimal::ZERO;
    for (index, line) in lines.iter().enumerate() {
        let n = index + 1;
        let outstanding = (line.ordered_qty - line.received_qty).max(Decimal::ZERO);
        backorder += outstanding;
        if !within(line.billed_qty, line.received_qty, tolerances.quantity_pct) {
            reasons.push(format!(
                "Line {n}: billed quantity {} differs from received {}",
                line.billed_qty, line.received_qty
            ));
        }
        if line.received_qty > line.ordered_qty && !within(line.received_qty, line.ordered_qty, tolerances.quantity_pct)
        {
            reasons.push(format!(
                "Line {n}: received quantity {} exceeds ordered {}",
                line.received_qty, line.ordered_qty
            ));
        }
        let po = Decimal::from(line.po_unit_cost_minor);
        let bill = Decimal::from(line.bill_unit_cost_minor);
        if !within(bill, po, tolerances.price_pct) {
            reasons.push(format!(
                "Line {n}: billed price {} differs from PO price {}",
                line.bill_unit_cost_minor, line.po_unit_cost_minor
            ));
        }
    }
    MatchResult {
        status: if reasons.is_empty() {
            "matched".into()
        } else {
            "exception".into()
        },
        reasons,
        backorder_qty: backorder,
    }
}

fn within(actual: Decimal, expected: Decimal, tolerance: Decimal) -> bool {
    if expected.is_zero() {
        return actual.is_zero();
    }
    ((actual - expected).abs() / expected.abs()) <= tolerance
}
