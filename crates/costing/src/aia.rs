//! AIA-style G702/G703 math, retainage step-down, and stored-materials roll-forward.

use serde::{Deserialize, Serialize};

/// Configurable retainage step-down.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetainageStepDown {
    /// Starting retainage, basis points.
    pub initial_bp: i64,
    /// Reduced retainage, basis points.
    pub reduced_bp: i64,
    /// Job percent complete that triggers the step-down, basis points.
    pub trigger_bp: i64,
}

impl Default for RetainageStepDown {
    fn default() -> Self {
        Self {
            initial_bp: 1000,
            reduced_bp: 500,
            trigger_bp: 5000,
        }
    }
}

/// One SOV line input for an application.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiaLineInput {
    /// Scheduled value.
    pub scheduled_value_minor: i64,
    /// Previously completed work.
    pub previous_completed_minor: i64,
    /// Work completed this period, including stored materials installed this period.
    pub this_period_minor: i64,
    /// Stored materials remaining in Column F after roll-forward.
    pub stored_materials_minor: i64,
    /// Stored materials moved into Column E this period.
    pub stored_installed_minor: i64,
}

/// Computed G703 line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiaLine {
    /// Column D previous.
    pub previous_completed_minor: i64,
    /// Column E this period.
    pub this_period_minor: i64,
    /// Column F stored materials after roll-forward.
    pub stored_materials_minor: i64,
    /// Column G total completed and stored.
    pub total_completed_stored_minor: i64,
    /// Percent complete, basis points.
    pub percent_complete_bp: i64,
    /// Balance to finish.
    pub balance_to_finish_minor: i64,
    /// Retainage.
    pub retainage_minor: i64,
}

/// Application header totals.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiaTotals {
    /// Original contract sum.
    pub original_contract_sum_minor: i64,
    /// Net change by change orders.
    pub net_change_by_cos_minor: i64,
    /// Contract sum to date.
    pub contract_sum_to_date_minor: i64,
    /// Total completed and stored.
    pub total_completed_stored_minor: i64,
    /// Retainage.
    pub retainage_minor: i64,
    /// Total earned less retainage.
    pub total_earned_less_retainage_minor: i64,
    /// Previous certificates.
    pub previous_certificates_minor: i64,
    /// Current payment due.
    pub current_payment_due_minor: i64,
    /// Balance to finish including retainage.
    pub balance_to_finish_minor: i64,
}

/// Full application result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiaApplication {
    /// Lines.
    pub lines: Vec<AiaLine>,
    /// Totals.
    pub totals: AiaTotals,
}

/// Deduct installed stored materials from Column F so Column G is not double-counted.
pub fn roll_forward_stored(stored_materials_minor: i64, stored_installed_minor: i64) -> i64 {
    (stored_materials_minor - stored_installed_minor).max(0)
}

/// Compute AIA-style lines and application totals.
#[allow(clippy::too_many_arguments)]
pub fn compute_aia_application(
    original_contract_sum_minor: i64,
    net_change_by_cos_minor: i64,
    previous_certificates_minor: i64,
    job_pct_complete_bp: i64,
    retainage_bp: i64,
    stored_retainage_bp: Option<i64>,
    step_down: Option<&RetainageStepDown>,
    lines: &[AiaLineInput],
) -> AiaApplication {
    let effective_bp = match step_down {
        Some(step) if job_pct_complete_bp >= step.trigger_bp => step.reduced_bp,
        Some(step) => step.initial_bp,
        None => retainage_bp,
    };
    let stored_bp = stored_retainage_bp.unwrap_or(effective_bp);
    let mut out_lines = Vec::new();
    let mut total_g = 0i64;
    let mut total_retainage = 0i64;
    let mut scheduled = 0i64;
    for line in lines {
        let stored = roll_forward_stored(line.stored_materials_minor, line.stored_installed_minor);
        let this_period = line.this_period_minor + line.stored_installed_minor;
        let total = line.previous_completed_minor + this_period + stored;
        let completed_work = line.previous_completed_minor + this_period;
        let retainage = pct(completed_work, effective_bp) + pct(stored, stored_bp);
        let pct_bp = if line.scheduled_value_minor == 0 {
            0
        } else {
            ((total as i128 * 10_000) / line.scheduled_value_minor as i128) as i64
        };
        scheduled += line.scheduled_value_minor;
        total_g += total;
        total_retainage += retainage;
        out_lines.push(AiaLine {
            previous_completed_minor: line.previous_completed_minor,
            this_period_minor: this_period,
            stored_materials_minor: stored,
            total_completed_stored_minor: total,
            percent_complete_bp: pct_bp,
            balance_to_finish_minor: line.scheduled_value_minor - total,
            retainage_minor: retainage,
        });
    }
    let contract_sum = original_contract_sum_minor + net_change_by_cos_minor;
    let earned_less = total_g - total_retainage;
    AiaApplication {
        lines: out_lines,
        totals: AiaTotals {
            original_contract_sum_minor,
            net_change_by_cos_minor,
            contract_sum_to_date_minor: contract_sum,
            total_completed_stored_minor: total_g,
            retainage_minor: total_retainage,
            total_earned_less_retainage_minor: earned_less,
            previous_certificates_minor,
            current_payment_due_minor: earned_less - previous_certificates_minor,
            balance_to_finish_minor: scheduled.max(contract_sum) - earned_less,
        },
    }
}

fn pct(amount: i64, bp: i64) -> i64 {
    ((amount as i128 * bp as i128) / 10_000) as i64
}
