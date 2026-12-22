use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

use crate::DomainError;

/// ISO 4217 currency code.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Currency(String);

impl Currency {
    /// USD.
    pub fn usd() -> Self {
        Self("USD".into())
    }

    /// Parse a 3-letter uppercase code.
    pub fn parse(code: &str) -> Result<Self, DomainError> {
        if code.len() == 3 && code.chars().all(|c| c.is_ascii_uppercase()) {
            Ok(Self(code.to_string()))
        } else {
            Err(DomainError::Invalid(format!("invalid currency {code}")))
        }
    }

    /// Code text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Minor-unit exponent. Most currencies use 2; JPY uses 0.
    pub fn minor_digits(&self) -> u32 {
        match self.0.as_str() {
            "JPY" | "KRW" => 0,
            _ => 2,
        }
    }
}

/// Money stored as integer minor units plus a currency. Never a float.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Money {
    minor: i64,
    currency: Currency,
}

impl Money {
    /// Construct from minor units.
    pub fn from_minor(minor: i64, currency: Currency) -> Self {
        Self { minor, currency }
    }

    /// Zero in `currency`.
    pub fn zero(currency: Currency) -> Self {
        Self { minor: 0, currency }
    }

    /// Minor units.
    pub fn minor(&self) -> i64 {
        self.minor
    }

    /// Currency.
    pub fn currency(&self) -> &Currency {
        &self.currency
    }

    fn same_currency(&self, other: &Self) -> Result<(), DomainError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(DomainError::CurrencyMismatch {
                left: self.currency.as_str().into(),
                right: other.currency.as_str().into(),
            })
        }
    }

    /// Checked addition.
    pub fn checked_add(&self, other: &Self) -> Result<Self, DomainError> {
        self.same_currency(other)?;
        let minor = self.minor.checked_add(other.minor).ok_or(DomainError::Overflow)?;
        Ok(Self::from_minor(minor, self.currency.clone()))
    }

    /// Checked subtraction.
    pub fn checked_sub(&self, other: &Self) -> Result<Self, DomainError> {
        self.same_currency(other)?;
        let minor = self.minor.checked_sub(other.minor).ok_or(DomainError::Overflow)?;
        Ok(Self::from_minor(minor, self.currency.clone()))
    }

    /// Round a decimal major-unit amount half-away-from-zero to minor units.
    pub fn round_major(amount: Decimal, currency: Currency) -> Result<Self, DomainError> {
        let digits = currency.minor_digits();
        let scale = Decimal::from(10i64.pow(digits));
        let scaled = amount
            .checked_mul(scale)
            .ok_or(DomainError::Overflow)?
            .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
        let minor = scaled.to_string().parse::<i64>().map_err(|_| DomainError::Overflow)?;
        Ok(Self::from_minor(minor, currency))
    }

    /// Split into `n` parts without losing cents. Remainder cents go to the first parts.
    pub fn split(&self, n: u32) -> Result<Vec<Self>, DomainError> {
        if n == 0 {
            return Err(DomainError::Invalid("cannot split into 0 parts".into()));
        }
        let n_i = i64::from(n);
        let base = self.minor / n_i;
        let mut rem = self.minor % n_i;
        let step = if rem >= 0 { 1 } else { -1 };
        let mut out = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let extra = if rem != 0 {
                rem -= step;
                step
            } else {
                0
            };
            out.push(Self::from_minor(base + extra, self.currency.clone()));
        }
        Ok(out)
    }

    /// Allocate by integer weights without losing cents (largest remainder).
    pub fn allocate(&self, weights: &[u32]) -> Result<Vec<Self>, DomainError> {
        if weights.is_empty() || weights.iter().all(|w| *w == 0) {
            return Err(DomainError::Invalid("allocation weights must be positive".into()));
        }
        let total_w: i128 = weights.iter().map(|w| i128::from(*w)).sum();
        let amount = i128::from(self.minor);
        let mut parts: Vec<(i128, i128, usize)> = weights
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let raw = amount * i128::from(*w);
                (raw / total_w, raw % total_w, i)
            })
            .collect();
        let mut allocated: i128 = parts.iter().map(|p| p.0).sum();
        let mut remainder = amount - allocated;
        // Give leftover minor units to the largest remainders; sign follows the amount.
        let step = if remainder >= 0 { 1 } else { -1 };
        parts.sort_by(|a, b| b.1.abs().cmp(&a.1.abs()).then(a.2.cmp(&b.2)));
        let mut i = 0;
        let n = parts.len();
        while remainder != 0 {
            parts[i % n].0 += step;
            remainder -= step;
            allocated += step;
            i += 1;
        }
        let _ = allocated;
        parts.sort_by_key(|p| p.2);
        Ok(parts
            .into_iter()
            .map(|p| Self::from_minor(p.0 as i64, self.currency.clone()))
            .collect())
    }
}

/// Format minor units as `$1,234.56` with thousands grouping.
pub fn format_currency_minor(minor: i64) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    format!("{sign}${}.{:02}", group_thousands(abs / 100), abs % 100)
}

fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Percentage stored as integer basis points (`850` = 8.50%).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Percent {
    bp: i32,
}

impl Percent {
    /// Construct from basis points.
    pub fn from_bp(bp: i32) -> Self {
        Self { bp }
    }

    /// Basis points.
    pub fn bp(self) -> i32 {
        self.bp
    }

    /// Apply to money, rounding half-away-from-zero to the minor unit.
    pub fn apply(self, money: &Money) -> Result<Money, DomainError> {
        let product = Decimal::from(money.minor())
            .checked_mul(Decimal::from(self.bp))
            .ok_or(DomainError::Overflow)?
            / Decimal::from(10_000);
        let rounded = product.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
        let minor = rounded.to_string().parse::<i64>().map_err(|_| DomainError::Overflow)?;
        Ok(Money::from_minor(minor, money.currency().clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn format_currency_groups_thousands() {
        assert_eq!(format_currency_minor(0), "$0.00");
        assert_eq!(format_currency_minor(199), "$1.99");
        assert_eq!(format_currency_minor(200_000), "$2,000.00");
        assert_eq!(format_currency_minor(123_456), "$1,234.56");
        assert_eq!(format_currency_minor(-250_000), "-$2,500.00");
    }

    #[test]
    fn add_sub_exact() {
        let a = Money::from_minor(199, Currency::usd());
        let b = Money::from_minor(1, Currency::usd());
        assert_eq!(a.checked_add(&b).unwrap().minor(), 200);
        assert_eq!(a.checked_sub(&b).unwrap().minor(), 198);
    }

    #[test]
    fn split_sums_back() {
        let m = Money::from_minor(100, Currency::usd());
        let parts = m.split(3).unwrap();
        assert_eq!(parts.iter().map(|p| p.minor()).sum::<i64>(), 100);
        assert_eq!(parts.iter().map(|p| p.minor()).collect::<Vec<_>>(), vec![34, 33, 33]);
    }

    proptest! {
        #[test]
        fn split_property(amount in -1_000_000i64..1_000_000, n in 1u32..32) {
            let m = Money::from_minor(amount, Currency::usd());
            let parts = m.split(n).unwrap();
            prop_assert_eq!(parts.len(), n as usize);
            prop_assert_eq!(parts.iter().map(|p| p.minor()).sum::<i64>(), amount);
        }

        #[test]
        fn add_sub_property(a in -1_000_000i64..1_000_000, b in -1_000_000i64..1_000_000) {
            let left = Money::from_minor(a, Currency::usd());
            let right = Money::from_minor(b, Currency::usd());
            let sum = left.checked_add(&right).unwrap();
            prop_assert_eq!(sum.checked_sub(&right).unwrap(), left);
        }
    }
}
