//! Progress draws, T&M totals, AR aging, and cash-flow weeks.

use serde::{Deserialize, Serialize};

/// Percent-complete draw result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressDraw {
    /// Computed draw, floored at 0.
    pub draw_minor: i64,
    /// Warning when the raw draw is negative.
    pub warning: Option<String>,
}

/// `draw = revised contract × % complete − prior billed − retainage`, floor 0.
pub fn percent_complete_draw(
    revised_contract_minor: i64,
    pct_complete_bp: i64,
    prior_billed_minor: i64,
    retainage_minor: i64,
) -> ProgressDraw {
    let earned = ((revised_contract_minor as i128 * pct_complete_bp as i128) / 10_000) as i64;
    let raw = earned - prior_billed_minor - retainage_minor;
    if raw < 0 {
        ProgressDraw {
            draw_minor: 0,
            warning: Some("Progress draw would be negative; floored at zero.".into()),
        }
    } else {
        ProgressDraw {
            draw_minor: raw,
            warning: None,
        }
    }
}

/// Labor × billable rate + materials × (1 + markup) + equipment.
pub fn tm_invoice_total(
    labor_hours_bp: i64,
    billable_rate_minor: i64,
    materials_cost_minor: i64,
    materials_markup_bp: i64,
    equipment_minor: i64,
) -> i64 {
    let labor = (labor_hours_bp as i128 * billable_rate_minor as i128) / 10_000;
    let materials = (materials_cost_minor as i128 * (10_000 + materials_markup_bp) as i128) / 10_000;
    (labor + materials + equipment_minor as i128) as i64
}

/// Aging bucket label for days overdue.
pub fn aging_bucket(days_overdue: i64) -> &'static str {
    match days_overdue {
        i if i <= 30 => "Current",
        i if i <= 60 => ">30",
        i if i <= 90 => ">60",
        i if i <= 120 => ">90",
        _ => ">120",
    }
}

/// One AR aging row amounts: current, >30, >60, >90, >120, open.
pub fn ar_aging_row(balance_minor: i64, days_overdue: i64) -> [i64; 6] {
    let mut cols = [0i64; 6];
    let idx = match aging_bucket(days_overdue) {
        "Current" => 0,
        ">30" => 1,
        ">60" => 2,
        ">90" => 3,
        _ => 4,
    };
    cols[idx] = balance_minor;
    cols[5] = balance_minor;
    cols
}

/// Net cash for a week: AR inflows minus AP/sub outflows.
pub fn cash_flow_week(ar_in_minor: i64, draws_in_minor: i64, ap_out_minor: i64, sub_out_minor: i64) -> i64 {
    ar_in_minor + draws_in_minor - ap_out_minor - sub_out_minor
}
