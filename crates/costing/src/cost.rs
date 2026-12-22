//! Five-column job cost, ETC/EAC, margin, alerts, and WIP.

use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

/// Ledger column totals for one cost code or job.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostColumns {
    /// Original budget.
    pub budget_minor: i64,
    /// Approved change-order budget changes.
    pub approved_co_minor: i64,
    /// Open committed cost.
    pub committed_minor: i64,
    /// Posted actuals.
    pub actual_minor: i64,
    /// Forecast adjustments (ETC override delta).
    pub forecast_adjustment_minor: i64,
}

/// ETC method.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EtcMethod {
    /// `max(0, revised − actual − committed)`.
    RemainingBudget,
    /// Percent-complete: EAC = actual / % complete.
    PercentComplete,
    /// PM forecast override wins.
    PmOverride,
}

/// Computed 5-column figures.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FiveColumn {
    /// Original budget.
    pub budget_minor: i64,
    /// Approved COs.
    pub approved_co_minor: i64,
    /// Revised budget.
    pub revised_budget_minor: i64,
    /// Open committed.
    pub committed_minor: i64,
    /// Actuals.
    pub actual_minor: i64,
    /// Estimate to complete.
    pub etc_minor: i64,
    /// Estimate at completion.
    pub eac_minor: i64,
    /// Revised budget − EAC.
    pub projected_variance_minor: i64,
    /// Actual / revised budget, basis points.
    pub pct_spent_bp: i64,
    /// Percent complete, basis points.
    pub pct_complete_bp: i64,
}

/// WIP row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WipRow {
    /// Contract value.
    pub contract_value_minor: i64,
    /// Approved client COs.
    pub approved_co_minor: i64,
    /// Revised contract.
    pub revised_contract_minor: i64,
    /// Estimated total cost (EAC).
    pub estimated_total_cost_minor: i64,
    /// Cost to date.
    pub cost_to_date_minor: i64,
    /// Percent complete, basis points.
    pub pct_complete_bp: i64,
    /// Earned revenue.
    pub earned_revenue_minor: i64,
    /// Billed to date.
    pub billed_to_date_minor: i64,
    /// Overbilling.
    pub overbilling_minor: i64,
    /// Underbilling.
    pub underbilling_minor: i64,
    /// Gross profit to date.
    pub gross_profit_to_date_minor: i64,
    /// Backlog.
    pub backlog_minor: i64,
}

/// Margin erosion inputs.
#[derive(Clone, Debug)]
pub struct MarginAlertInput {
    /// Percent spent, basis points.
    pub pct_spent_bp: i64,
    /// Percent complete, basis points.
    pub pct_complete_bp: i64,
    /// Projected margin, basis points.
    pub projected_margin_bp: i64,
    /// Spent threshold, basis points (8500 = 85%).
    pub spent_threshold_bp: i64,
    /// Complete threshold, basis points (7000 = 70%).
    pub complete_threshold_bp: i64,
    /// Target margin, basis points.
    pub target_margin_bp: i64,
}

/// Default ETC and optional percent-complete / PM override.
pub fn compute_etc(
    revised_budget: i64,
    actual: i64,
    committed: i64,
    pct_complete_bp: i64,
    pm_override_etc: Option<i64>,
    method: EtcMethod,
) -> i64 {
    if let Some(override_etc) = pm_override_etc {
        return override_etc.max(0);
    }
    match method {
        EtcMethod::PmOverride => remaining(revised_budget, actual, committed),
        EtcMethod::PercentComplete if pct_complete_bp > 0 => {
            let eac = compute_eac(actual, committed, 0, pct_complete_bp, None, EtcMethod::PercentComplete);
            (eac - actual - committed).max(0)
        }
        _ => remaining(revised_budget, actual, committed),
    }
}

/// EAC = actual + committed + ETC, unless percent-complete method applies.
pub fn compute_eac(
    actual: i64,
    committed: i64,
    etc: i64,
    pct_complete_bp: i64,
    pm_override_eac: Option<i64>,
    method: EtcMethod,
) -> i64 {
    if let Some(override_eac) = pm_override_eac {
        return override_eac.max(0);
    }
    if method == EtcMethod::PercentComplete && pct_complete_bp > 0 {
        let pct = Decimal::from(pct_complete_bp) / Decimal::from(10_000);
        return (Decimal::from(actual) / pct)
            .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
            .to_string()
            .parse()
            .unwrap_or(actual);
    }
    actual + committed + etc
}

/// Build the 5-column figures.
pub fn five_column(
    columns: &CostColumns,
    pct_complete_bp: i64,
    pm_override_etc: Option<i64>,
    method: EtcMethod,
) -> FiveColumn {
    let revised = columns.budget_minor + columns.approved_co_minor;
    let etc = if columns.forecast_adjustment_minor != 0 && pm_override_etc.is_none() {
        compute_etc(
            revised,
            columns.actual_minor,
            columns.committed_minor,
            pct_complete_bp,
            Some(
                (remaining(revised, columns.actual_minor, columns.committed_minor) + columns.forecast_adjustment_minor)
                    .max(0),
            ),
            method,
        )
    } else {
        compute_etc(
            revised,
            columns.actual_minor,
            columns.committed_minor,
            pct_complete_bp,
            pm_override_etc,
            method,
        )
    };
    let eac = compute_eac(
        columns.actual_minor,
        columns.committed_minor,
        etc,
        pct_complete_bp,
        None,
        if pm_override_etc.is_some() {
            EtcMethod::PmOverride
        } else {
            method
        },
    );
    let pct_spent_bp = if revised == 0 {
        0
    } else {
        ((columns.actual_minor as i128 * 10_000) / revised as i128) as i64
    };
    FiveColumn {
        budget_minor: columns.budget_minor,
        approved_co_minor: columns.approved_co_minor,
        revised_budget_minor: revised,
        committed_minor: columns.committed_minor,
        actual_minor: columns.actual_minor,
        etc_minor: etc,
        eac_minor: eac,
        projected_variance_minor: revised - eac,
        pct_spent_bp,
        pct_complete_bp,
    }
}

/// Projected revenue − EAC and margin basis points.
pub fn projected_margin(revised_contract_minor: i64, eac_minor: i64) -> (i64, i64) {
    let margin = revised_contract_minor - eac_minor;
    let bp = if revised_contract_minor == 0 {
        0
    } else {
        ((margin as i128 * 10_000) / revised_contract_minor as i128) as i64
    };
    (margin, bp)
}

/// True when spent/complete or margin thresholds trip.
pub fn margin_alert(input: &MarginAlertInput) -> bool {
    (input.pct_spent_bp > input.spent_threshold_bp && input.pct_complete_bp < input.complete_threshold_bp)
        || input.projected_margin_bp < input.target_margin_bp
}

/// Cost-to-cost WIP figures.
pub fn wip_row(
    contract_value_minor: i64,
    approved_co_minor: i64,
    eac_minor: i64,
    cost_to_date_minor: i64,
    billed_to_date_minor: i64,
    pm_pct_complete_bp: Option<i64>,
) -> WipRow {
    let revised = contract_value_minor + approved_co_minor;
    let pct_complete_bp = if let Some(pm) = pm_pct_complete_bp {
        pm
    } else if eac_minor <= 0 {
        0
    } else {
        ((cost_to_date_minor as i128 * 10_000) / eac_minor as i128) as i64
    };
    let earned = ((revised as i128 * pct_complete_bp as i128) / 10_000) as i64;
    let overbilling = (billed_to_date_minor - earned).max(0);
    let underbilling = (earned - billed_to_date_minor).max(0);
    WipRow {
        contract_value_minor,
        approved_co_minor,
        revised_contract_minor: revised,
        estimated_total_cost_minor: eac_minor,
        cost_to_date_minor,
        pct_complete_bp,
        earned_revenue_minor: earned,
        billed_to_date_minor,
        overbilling_minor: overbilling,
        underbilling_minor: underbilling,
        gross_profit_to_date_minor: earned - cost_to_date_minor,
        backlog_minor: revised - earned,
    }
}

fn remaining(revised: i64, actual: i64, committed: i64) -> i64 {
    (revised - actual - committed).max(0)
}
