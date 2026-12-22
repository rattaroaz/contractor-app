//! Pure time, purchasing, job-cost, WIP, AIA, and billing math.

mod aia;
mod billing;
mod cost;
mod match3;
mod tax;
mod time;

pub use aia::{
    AiaApplication, AiaLine, AiaLineInput, AiaTotals, RetainageStepDown, compute_aia_application, roll_forward_stored,
};
pub use billing::{ProgressDraw, aging_bucket, ar_aging_row, cash_flow_week, percent_complete_draw, tm_invoice_total};
pub use cost::{
    CostColumns, EtcMethod, FiveColumn, MarginAlertInput, WipRow, compute_eac, compute_etc, five_column, margin_alert,
    projected_margin, wip_row,
};
pub use match3::{MatchLine, MatchResult, MatchTolerances, three_way_match};
pub use tax::{BillingTaxInput, billing_tax, certificate_expired};
pub use time::{
    HoursSplit, OvertimeRules, PrevailingRate, burdened_labor_cost, hours_from_clock, round_hours,
    select_prevailing_rate, split_overtime,
};

/// Hours rounding rule documented for P6-03: nearest 0.25 hour, half away from zero.
pub const HOURS_ROUNDING: &str = "nearest_quarter_hour";
