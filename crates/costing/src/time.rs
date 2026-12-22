//! Time rounding, overtime split, prevailing wage, and burdened labor cost.

use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

/// Company overtime rules.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OvertimeRules {
    /// Daily hours after which overtime starts.
    pub daily_ot_after_hours: Option<Decimal>,
    /// Weekly hours after which overtime starts.
    pub weekly_ot_after_hours: Option<Decimal>,
    /// Overtime multiplier, typically 1.5.
    pub ot_multiplier: Decimal,
    /// Daily hours after which double time starts.
    pub double_time_after_hours: Option<Decimal>,
    /// Double-time multiplier.
    pub dt_multiplier: Option<Decimal>,
    /// Seventh consecutive day rule.
    pub seventh_day_rule: bool,
}

impl Default for OvertimeRules {
    fn default() -> Self {
        Self {
            daily_ot_after_hours: Some(Decimal::from(8)),
            weekly_ot_after_hours: Some(Decimal::from(40)),
            ot_multiplier: Decimal::new(15, 1),
            double_time_after_hours: Some(Decimal::from(12)),
            dt_multiplier: Some(Decimal::from(2)),
            seventh_day_rule: false,
        }
    }
}

/// Regular / overtime / double-time hours.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoursSplit {
    /// Regular hours.
    pub regular: Decimal,
    /// Overtime hours.
    pub overtime: Decimal,
    /// Double-time hours.
    pub double_time: Decimal,
}

/// One prevailing-wage rate row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrevailingRate {
    /// Jurisdiction.
    pub jurisdiction: String,
    /// Trade classification.
    pub trade_classification: String,
    /// Base rate in minor units.
    pub base_rate_minor: i64,
    /// Fringe rate in minor units.
    pub fringe_rate_minor: i64,
    /// Inclusive start date `YYYY-MM-DD`.
    pub effective_from: String,
    /// Inclusive end date, if any.
    pub effective_to: Option<String>,
}

/// Round hours to the nearest 0.25, half away from zero.
pub fn round_hours(hours: Decimal) -> Decimal {
    (hours * Decimal::from(4)).round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero) / Decimal::from(4)
}

/// Elapsed hours minus unpaid breaks, then rounded.
pub fn hours_from_clock(elapsed_minutes: i64, break_minutes: i64) -> Decimal {
    let worked = (elapsed_minutes - break_minutes).max(0);
    round_hours(Decimal::from(worked) / Decimal::from(60))
}

/// Split a week's daily hours into regular, OT, and DT.
pub fn split_overtime(daily_hours: &[Decimal], rules: &OvertimeRules) -> HoursSplit {
    let mut regular = Decimal::ZERO;
    let mut overtime = Decimal::ZERO;
    let mut double_time = Decimal::ZERO;
    let dt_mult = rules.dt_multiplier.unwrap_or(Decimal::from(2));
    let _ = dt_mult;
    for (index, hours) in daily_hours.iter().enumerate() {
        let mut remaining = (*hours).max(Decimal::ZERO);
        let seventh = rules.seventh_day_rule && index == 6 && daily_hours.iter().take(6).all(|h| *h > Decimal::ZERO);
        if seventh {
            let first = remaining.min(Decimal::from(8));
            overtime += first;
            remaining -= first;
            double_time += remaining;
            continue;
        }
        if let Some(dt_after) = rules.double_time_after_hours
            && remaining > dt_after
        {
            double_time += remaining - dt_after;
            remaining = dt_after;
        }
        if let Some(ot_after) = rules.daily_ot_after_hours
            && remaining > ot_after
        {
            overtime += remaining - ot_after;
            remaining = ot_after;
        }
        regular += remaining;
    }
    if let Some(weekly) = rules.weekly_ot_after_hours
        && regular > weekly
    {
        let extra = regular - weekly;
        regular = weekly;
        overtime += extra;
    }
    HoursSplit {
        regular,
        overtime,
        double_time,
    }
}

/// Select the prevailing rate in effect on `on_date`.
pub fn select_prevailing_rate<'a>(
    rates: &'a [PrevailingRate],
    jurisdiction: &str,
    trade: &str,
    on_date: &str,
) -> Option<&'a PrevailingRate> {
    rates
        .iter()
        .filter(|rate| {
            rate.jurisdiction == jurisdiction
                && rate.trade_classification == trade
                && rate.effective_from.as_str() <= on_date
                && rate.effective_to.as_deref().is_none_or(|end| on_date <= end)
        })
        .max_by(|a, b| a.effective_from.cmp(&b.effective_from))
}

/// Burdened labor cost = hours × rate × (1 + burden) + OT/DT premiums.
pub fn burdened_labor_cost(split: &HoursSplit, rate_minor: i64, burden_pct: Decimal, rules: &OvertimeRules) -> i64 {
    let burden = Decimal::ONE + burden_pct;
    let rate = Decimal::from(rate_minor);
    let regular = split.regular * rate * burden;
    let ot = split.overtime * rate * rules.ot_multiplier * burden;
    let dt_mult = rules.dt_multiplier.unwrap_or(Decimal::from(2));
    let dt = split.double_time * rate * dt_mult * burden;
    (regular + ot + dt)
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_string()
        .parse()
        .unwrap_or(0)
}
