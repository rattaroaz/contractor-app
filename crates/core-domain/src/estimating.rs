//! Estimate pricing math, totals order, and construction tax treatments.

use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

use crate::{Currency, DomainError, Money};

/// Pricing mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PricingMode {
    /// `price = cost × (1 + markup)`.
    Markup,
    /// `price = cost / (1 − margin)`.
    Margin,
}

/// Job/contract tax treatment (P3-63).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaxTreatment {
    /// Contractor is the consumer of materials; tax is in cost.
    LumpSumConsumer,
    /// Materials stated separately and taxed.
    SeparatedMaterialsTaxed,
    /// Arizona prime contracting TPT on 65% of gross receipts.
    AzPrimeContracting65pct,
    /// Maintenance, repair, replacement, alteration: tax paid at purchase.
    AzMrra,
    /// Resale exemption; certificate required.
    TaxExemptResale,
}

impl TaxTreatment {
    /// Parse storage text.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        match text {
            "lump_sum_consumer" => Ok(Self::LumpSumConsumer),
            "separated_materials_taxed" => Ok(Self::SeparatedMaterialsTaxed),
            "az_prime_contracting_65pct" => Ok(Self::AzPrimeContracting65pct),
            "az_mrra" => Ok(Self::AzMrra),
            "tax_exempt_resale" => Ok(Self::TaxExemptResale),
            other => Err(DomainError::Invalid(format!("unknown tax treatment {other}"))),
        }
    }

    /// Storage text.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LumpSumConsumer => "lump_sum_consumer",
            Self::SeparatedMaterialsTaxed => "separated_materials_taxed",
            Self::AzPrimeContracting65pct => "az_prime_contracting_65pct",
            Self::AzMrra => "az_mrra",
            Self::TaxExemptResale => "tax_exempt_resale",
        }
    }
}

/// One priced line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PricedLine {
    /// Quantity without waste.
    pub quantity: Decimal,
    /// Waste percent as a fraction (0.10 = 10%).
    pub waste: Decimal,
    /// Unit cost.
    pub unit_cost: Money,
    /// Markup fraction, if used.
    pub markup: Option<Decimal>,
    /// Margin fraction, if used.
    pub margin: Option<Decimal>,
    /// Taxable override. `None` follows the job treatment.
    pub taxable: Option<bool>,
    /// Material vs other.
    pub is_material: bool,
}

/// Estimate totals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstimateTotals {
    /// Sum of extended costs.
    pub cost: Money,
    /// Sum of extended prices before overhead.
    pub price: Money,
    /// Overhead amount.
    pub overhead: Money,
    /// Contingency amount.
    pub contingency: Money,
    /// Tax amount.
    pub tax: Money,
    /// Grand total.
    pub total: Money,
    /// Gross profit (price + overhead + contingency − cost).
    pub gross_profit: Money,
    /// Margin percent of selling price before tax, in basis points.
    pub margin_bp: i32,
}

/// Quantity with waste: `quantity × (1 + waste_pct)`.
pub fn qty_with_waste(quantity: Decimal, waste: Decimal) -> Decimal {
    quantity * (Decimal::ONE + waste)
}

/// Extended cost rounded half-away-from-zero at the line total.
pub fn extended_cost(quantity: Decimal, waste: Decimal, unit_cost: &Money) -> Result<Money, DomainError> {
    let qty = qty_with_waste(quantity, waste);
    let major = Decimal::from(unit_cost.minor()) / Decimal::from(100) * qty;
    Money::round_major(major, unit_cost.currency().clone())
}

/// Markup price.
pub fn markup_price(cost: &Money, markup: Decimal) -> Result<Money, DomainError> {
    let major = Decimal::from(cost.minor()) / Decimal::from(100) * (Decimal::ONE + markup);
    Money::round_major(major, cost.currency().clone())
}

/// Margin price. Rejects margin ≥ 100%.
pub fn margin_price(cost: &Money, margin: Decimal) -> Result<Money, DomainError> {
    if margin >= Decimal::ONE {
        return Err(DomainError::Invalid("margin must be less than 100%".into()));
    }
    let major = Decimal::from(cost.minor()) / Decimal::from(100) / (Decimal::ONE - margin);
    Money::round_major(major, cost.currency().clone())
}

/// Toggle that preserves price and recomputes the other percentage.
pub fn toggle_pricing(cost: &Money, price: &Money, to: PricingMode) -> Result<Decimal, DomainError> {
    if cost.minor() == 0 {
        return Ok(Decimal::ZERO);
    }
    let c = Decimal::from(cost.minor());
    let p = Decimal::from(price.minor());
    match to {
        PricingMode::Markup => Ok((p / c) - Decimal::ONE),
        PricingMode::Margin => {
            if p.is_zero() {
                return Err(DomainError::Invalid("cannot derive margin from zero price".into()));
            }
            Ok(Decimal::ONE - (c / p))
        }
    }
}

/// Burdened labor cost = base × (1 + burden).
pub fn burdened_labor(base: &Money, burden: Decimal) -> Result<Money, DomainError> {
    markup_price(base, burden)
}

fn round_money(amount: Decimal, currency: Currency) -> Result<Money, DomainError> {
    Money::round_major(amount, currency)
}

/// Inputs for estimate totals.
#[derive(Clone, Debug)]
pub struct TotalsInput {
    /// Pricing mode.
    pub mode: PricingMode,
    /// Default markup fraction.
    pub default_markup: Decimal,
    /// Default margin fraction.
    pub default_margin: Decimal,
    /// Overhead fraction.
    pub overhead_pct: Decimal,
    /// Contingency fraction.
    pub contingency_pct: Decimal,
    /// Tax rate fraction.
    pub tax_rate: Decimal,
    /// Tax treatment.
    pub treatment: TaxTreatment,
    /// Tax on gross when true.
    pub tax_on_gross: bool,
    /// Retainage fraction.
    pub retainage_pct: Decimal,
    /// Currency.
    pub currency: Currency,
}

/// Totals order: section/line prices → subtotal → overhead → contingency → tax → total.
/// Rounding is half-away-from-zero at each money step.
pub fn compute_totals(lines: &[PricedLine], input: &TotalsInput) -> Result<EstimateTotals, DomainError> {
    let mode = input.mode;
    let default_markup = input.default_markup;
    let default_margin = input.default_margin;
    let overhead_pct = input.overhead_pct;
    let contingency_pct = input.contingency_pct;
    let tax_rate = input.tax_rate;
    let treatment = input.treatment;
    let tax_on_gross = input.tax_on_gross;
    let retainage_pct = input.retainage_pct;
    let currency = input.currency.clone();
    let mut cost = Money::zero(currency.clone());
    let mut price = Money::zero(currency.clone());
    let mut taxable_price = Money::zero(currency.clone());
    for line in lines {
        let ext_cost = extended_cost(line.quantity, line.waste, &line.unit_cost)?;
        let ext_price = match mode {
            PricingMode::Markup => markup_price(&ext_cost, line.markup.unwrap_or(default_markup))?,
            PricingMode::Margin => margin_price(&ext_cost, line.margin.unwrap_or(default_margin))?,
        };
        cost = cost.checked_add(&ext_cost)?;
        price = price.checked_add(&ext_price)?;
        if line_is_taxable(line, treatment) {
            taxable_price = taxable_price.checked_add(&ext_price)?;
        }
    }
    let overhead = percent_of(&price, overhead_pct)?;
    let after_overhead = price.checked_add(&overhead)?;
    let contingency = percent_of(&after_overhead, contingency_pct)?;
    let after_contingency = after_overhead.checked_add(&contingency)?;
    let tax_base = tax_base(
        treatment,
        &after_contingency,
        &taxable_price,
        tax_on_gross,
        retainage_pct,
        &currency,
    )?;
    let tax = percent_of(&tax_base, tax_rate)?;
    let total = after_contingency.checked_add(&tax)?;
    let gross_profit = after_contingency.checked_sub(&cost)?;
    let margin_bp = if after_contingency.minor() == 0 {
        0
    } else {
        let ratio = Decimal::from(gross_profit.minor()) / Decimal::from(after_contingency.minor());
        (ratio * Decimal::from(10_000))
            .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
            .to_string()
            .parse()
            .unwrap_or(0)
    };
    Ok(EstimateTotals {
        cost,
        price,
        overhead,
        contingency,
        tax,
        total,
        gross_profit,
        margin_bp,
    })
}

fn percent_of(money: &Money, pct: Decimal) -> Result<Money, DomainError> {
    let major = Decimal::from(money.minor()) / Decimal::from(100) * pct;
    round_money(major, money.currency().clone())
}

fn line_is_taxable(line: &PricedLine, treatment: TaxTreatment) -> bool {
    if let Some(flag) = line.taxable {
        return flag;
    }
    match treatment {
        TaxTreatment::SeparatedMaterialsTaxed => line.is_material,
        TaxTreatment::LumpSumConsumer | TaxTreatment::AzMrra | TaxTreatment::TaxExemptResale => false,
        TaxTreatment::AzPrimeContracting65pct => true,
    }
}

fn tax_base(
    treatment: TaxTreatment,
    gross: &Money,
    taxable_price: &Money,
    tax_on_gross: bool,
    retainage_pct: Decimal,
    currency: &Currency,
) -> Result<Money, DomainError> {
    let mut base = match treatment {
        TaxTreatment::LumpSumConsumer | TaxTreatment::AzMrra | TaxTreatment::TaxExemptResale => {
            Money::zero(currency.clone())
        }
        TaxTreatment::SeparatedMaterialsTaxed => taxable_price.clone(),
        TaxTreatment::AzPrimeContracting65pct => {
            let major = Decimal::from(gross.minor()) / Decimal::from(100) * Decimal::new(65, 2);
            round_money(major, currency.clone())?
        }
    };
    if !tax_on_gross {
        let retainage = percent_of(&base, retainage_pct)?;
        base = base.checked_sub(&retainage)?;
    }
    Ok(base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn usd(minor: i64) -> Money {
        Money::from_minor(minor, Currency::usd())
    }

    #[test]
    fn p3_t2_markup_margin_inverses() {
        let cost = usd(10_000);
        let price = markup_price(&cost, Decimal::new(25, 2)).unwrap();
        let margin = toggle_pricing(&cost, &price, PricingMode::Margin).unwrap();
        let back = margin_price(&cost, margin).unwrap();
        assert!((back.minor() - price.minor()).abs() <= 1);
        assert!(margin_price(&cost, Decimal::ONE).is_err());
    }

    #[test]
    fn p3_t3_worked_example() {
        // 10 units at $10.00 with 10% waste = 11 × $10.00 = $110.00 cost.
        // 25% markup → $137.50 price. Overhead 10% → $13.75. Contingency 5% of $151.25 → $7.56.
        // Subtotal after contingency $158.81. Separated materials tax 8% on $137.50 → $11.00.
        // Total $169.81.
        let line = PricedLine {
            quantity: Decimal::from(10),
            waste: Decimal::new(10, 2),
            unit_cost: usd(1000),
            markup: Some(Decimal::new(25, 2)),
            margin: None,
            taxable: Some(true),
            is_material: true,
        };
        let totals = compute_totals(
            &[line],
            &TotalsInput {
                mode: PricingMode::Markup,
                default_markup: Decimal::new(25, 2),
                default_margin: Decimal::ZERO,
                overhead_pct: Decimal::new(10, 2),
                contingency_pct: Decimal::new(5, 2),
                tax_rate: Decimal::new(8, 2),
                treatment: TaxTreatment::SeparatedMaterialsTaxed,
                tax_on_gross: true,
                retainage_pct: Decimal::ZERO,
                currency: Currency::usd(),
            },
        )
        .unwrap();
        assert_eq!(totals.cost.minor(), 11_000);
        assert_eq!(totals.price.minor(), 13_750);
        assert_eq!(totals.overhead.minor(), 1_375);
        assert_eq!(totals.contingency.minor(), 756);
        assert_eq!(totals.tax.minor(), 1_100);
        assert_eq!(totals.total.minor(), 16_981);
    }

    proptest! {
        #[test]
        fn markup_margin_round_trip(cost_minor in 1i64..1_000_000, markup_bp in 0i32..5_000) {
            let cost = usd(cost_minor);
            let markup = Decimal::from(markup_bp) / Decimal::from(10_000);
            let price = markup_price(&cost, markup).unwrap();
            let margin = toggle_pricing(&cost, &price, PricingMode::Margin).unwrap();
            prop_assert!(margin < Decimal::ONE);
            let back = margin_price(&cost, margin).unwrap();
            prop_assert!((back.minor() - price.minor()).abs() <= 1);
        }
    }
}
