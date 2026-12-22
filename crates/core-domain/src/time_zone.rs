use chrono::{DateTime, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

use crate::DomainError;

/// Company IANA time zone and DST rules (G-28).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompanyTimeZone {
    tz: Tz,
    name: String,
}

/// Result of resolving a local civil time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedLocal {
    /// UTC instant that the local time maps to.
    pub utc: DateTime<Utc>,
    /// True when the local time was skipped by a spring-forward and moved to the next valid instant.
    pub skipped_forward: bool,
    /// True when the local time was ambiguous and the first occurrence was chosen.
    pub ambiguous_first: bool,
}

impl CompanyTimeZone {
    /// Parse an IANA name such as `America/Phoenix`.
    pub fn parse(name: &str) -> Result<Self, DomainError> {
        let tz: Tz = name
            .parse()
            .map_err(|_| DomainError::Invalid(format!("unknown time zone {name}")))?;
        Ok(Self {
            tz,
            name: name.to_string(),
        })
    }

    /// IANA name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Resolve a local date and time with the DST rules:
    /// a skipped spring-forward time runs at the next valid instant;
    /// an ambiguous fall-back time uses the first occurrence.
    pub fn resolve_local(&self, date: NaiveDate, time: NaiveTime) -> Result<ResolvedLocal, DomainError> {
        let naive = NaiveDateTime::new(date, time);
        match self.tz.from_local_datetime(&naive) {
            LocalResult::Single(dt) => Ok(ResolvedLocal {
                utc: dt.with_timezone(&Utc),
                skipped_forward: false,
                ambiguous_first: false,
            }),
            LocalResult::Ambiguous(first, _second) => Ok(ResolvedLocal {
                utc: first.with_timezone(&Utc),
                skipped_forward: false,
                ambiguous_first: true,
            }),
            LocalResult::None => {
                // Walk forward minute by minute to the next valid local instant.
                let mut cursor = naive;
                for _ in 0..(48 * 60) {
                    cursor += Duration::minutes(1);
                    if let LocalResult::Single(dt) | LocalResult::Ambiguous(dt, _) =
                        self.tz.from_local_datetime(&cursor)
                    {
                        return Ok(ResolvedLocal {
                            utc: dt.with_timezone(&Utc),
                            skipped_forward: true,
                            ambiguous_first: false,
                        });
                    }
                }
                Err(DomainError::Invalid(format!(
                    "could not resolve local time {naive} in {}",
                    self.name
                )))
            }
        }
    }

    /// Local midnight at the start of `date`, as a UTC instant.
    pub fn local_midnight(&self, date: NaiveDate) -> Result<DateTime<Utc>, DomainError> {
        Ok(self.resolve_local(date, NaiveTime::from_hms_opt(0, 0, 0).unwrap())?.utc)
    }

    /// Calendar date of `utc` in this company zone.
    pub fn local_date(&self, utc: DateTime<Utc>) -> NaiveDate {
        utc.with_timezone(&self.tz).date_naive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phoenix_has_no_dst_gap() {
        let tz = CompanyTimeZone::parse("America/Phoenix").unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 3, 8).unwrap();
        let resolved = tz
            .resolve_local(date, NaiveTime::from_hms_opt(2, 30, 0).unwrap())
            .unwrap();
        assert!(!resolved.skipped_forward);
        assert!(!resolved.ambiguous_first);
    }

    #[test]
    fn new_york_spring_forward_skips_to_next_valid() {
        // 2026-03-08 02:30 does not exist in America/New_York.
        let tz = CompanyTimeZone::parse("America/New_York").unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 3, 8).unwrap();
        let resolved = tz
            .resolve_local(date, NaiveTime::from_hms_opt(2, 30, 0).unwrap())
            .unwrap();
        assert!(resolved.skipped_forward);
        let local = resolved.utc.with_timezone(&chrono_tz::America::New_York);
        assert_eq!(local.time(), NaiveTime::from_hms_opt(3, 0, 0).unwrap());
    }

    #[test]
    fn new_york_fall_back_uses_first_occurrence() {
        // 2026-11-01 01:30 occurs twice in America/New_York.
        let tz = CompanyTimeZone::parse("America/New_York").unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
        let resolved = tz
            .resolve_local(date, NaiveTime::from_hms_opt(1, 30, 0).unwrap())
            .unwrap();
        assert!(resolved.ambiguous_first);
        // First occurrence is still EDT (UTC-4), so 01:30 local = 05:30 UTC.
        assert_eq!(resolved.utc.to_rfc3339(), "2026-11-01T05:30:00+00:00");
    }

    #[test]
    fn day_boundary_is_local_midnight() {
        let tz = CompanyTimeZone::parse("America/New_York").unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 7, 4).unwrap();
        let midnight = tz.local_midnight(date).unwrap();
        assert_eq!(midnight.to_rfc3339(), "2026-07-04T04:00:00+00:00");
    }
}
