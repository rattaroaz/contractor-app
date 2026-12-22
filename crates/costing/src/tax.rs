//! Billing tax using the construction tax engine treatments.

use ca_core_domain::TaxTreatment;
use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

/// Invoice tax inputs.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BillingTaxInput {
    /// Gross invoice amount before tax.
    pub gross_minor: i64,
    /// Taxable materials portion.
    pub taxable_materials_minor: i64,
    /// Tax rate fraction.
    pub tax_rate: Decimal,
    /// Treatment.
    pub treatment: TaxTreatment,
    /// Tax on gross when true; otherwise net of retainage.
    pub tax_on_gross: bool,
    /// Retainage withheld.
    pub retainage_minor: i64,
    /// Valid exemption certificate present.
    pub exempt: bool,
}

/// Compute invoice tax in minor units.
pub fn billing_tax(input: &BillingTaxInput) -> i64 {
    if input.exempt || matches!(input.treatment, TaxTreatment::TaxExemptResale) {
        return 0;
    }
    let mut base = match input.treatment {
        TaxTreatment::LumpSumConsumer | TaxTreatment::AzMrra | TaxTreatment::TaxExemptResale => 0,
        TaxTreatment::SeparatedMaterialsTaxed => input.taxable_materials_minor,
        TaxTreatment::AzPrimeContracting65pct => ((input.gross_minor as i128 * 65) / 100) as i64,
    };
    if !input.tax_on_gross {
        base = (base - input.retainage_minor).max(0);
    }
    (Decimal::from(base) * input.tax_rate)
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_string()
        .parse()
        .unwrap_or(0)
}

/// True when a certificate expiry date is before `on_date`.
pub fn certificate_expired(expires_on: Option<&str>, on_date: &str) -> bool {
    expires_on.is_some_and(|expires| expires < on_date)
}
