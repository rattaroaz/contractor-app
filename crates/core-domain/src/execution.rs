//! Overdue dates, statutory lien waivers, and preliminary-notice deadlines.

use chrono::{Duration, NaiveDate};

use crate::time_zone::CompanyTimeZone;

/// Twelve statutory lien-waiver states.
pub const STATUTORY_WAIVER_STATES: &[&str] = &["AZ", "CA", "FL", "GA", "MA", "MI", "MS", "MO", "NV", "TX", "UT", "WY"];

/// Statute citation and notarization rule for one state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaiverStatute {
    /// Two-letter state.
    pub state: &'static str,
    /// Citation.
    pub citation: &'static str,
    /// Source URL or official reporter.
    pub source: &'static str,
    /// Date the source was checked.
    pub checked_on: &'static str,
    /// Whether notarization is required.
    pub requires_notarization: bool,
}

/// Recorded statutory sources, checked 2026-12-20.
pub fn waiver_statutes() -> Vec<WaiverStatute> {
    vec![
        WaiverStatute {
            state: "AZ",
            citation: "A.R.S. § 33-1008",
            source: "https://www.azleg.gov/ars/33/01008.htm",
            checked_on: "2026-12-20",
            requires_notarization: false,
        },
        WaiverStatute {
            state: "CA",
            citation: "Cal. Civ. Code §§ 8132, 8134, 8136, 8138",
            source: "https://leginfo.legislature.ca.gov/faces/codes_displayText.xhtml?lawCode=CIV&division=4.&title=2.&part=6.&chapter=4.&article=",
            checked_on: "2026-12-20",
            requires_notarization: false,
        },
        WaiverStatute {
            state: "FL",
            citation: "Fla. Stat. § 713.20",
            source: "http://www.leg.state.fl.us/statutes/index.cfm?App_mode=Display_Statute&URL=0700-0799/0713/Sections/0713.20.html",
            checked_on: "2026-12-20",
            requires_notarization: false,
        },
        WaiverStatute {
            state: "GA",
            citation: "O.C.G.A. § 44-14-366",
            source: "https://law.justia.com/codes/georgia/title-44/chapter-14/article-8/part-3/section-44-14-366/",
            checked_on: "2026-12-20",
            requires_notarization: false,
        },
        WaiverStatute {
            state: "MA",
            citation: "M.G.L. c. 254 § 32",
            source: "https://malegislature.gov/Laws/GeneralLaws/PartII/TitleIV/Chapter254/Section32",
            checked_on: "2026-12-20",
            requires_notarization: false,
        },
        WaiverStatute {
            state: "MI",
            citation: "MCL 570.1115",
            source: "http://legislature.mi.gov/doc.aspx?mcl-570-1115",
            checked_on: "2026-12-20",
            requires_notarization: false,
        },
        WaiverStatute {
            state: "MS",
            citation: "Miss. Code Ann. §§ 85-7-419, 85-7-433",
            source: "https://law.justia.com/codes/mississippi/title-85/chapter-7/article-21/section-85-7-433/",
            checked_on: "2026-12-20",
            requires_notarization: true,
        },
        WaiverStatute {
            state: "MO",
            citation: "Mo. Rev. Stat. § 429.005",
            source: "https://revisor.mo.gov/main/OneSection.aspx?section=429.005",
            checked_on: "2026-12-20",
            requires_notarization: false,
        },
        WaiverStatute {
            state: "NV",
            citation: "NRS 108.2457",
            source: "https://www.leg.state.nv.us/NRS/NRS-108.html#NRS108Sec2457",
            checked_on: "2026-12-20",
            requires_notarization: false,
        },
        WaiverStatute {
            state: "TX",
            citation: "Tex. Prop. Code § 53.284",
            source: "https://statutes.capitol.texas.gov/Docs/PR/htm/PR.53.htm",
            checked_on: "2026-12-20",
            requires_notarization: false,
        },
        WaiverStatute {
            state: "UT",
            citation: "Utah Code § 38-1a-802",
            source: "https://le.utah.gov/xcode/Title38/Chapter1A/38-1a-S802.html",
            checked_on: "2026-12-20",
            requires_notarization: false,
        },
        WaiverStatute {
            state: "WY",
            citation: "Wyo. Stat. § 29-10-101",
            source: "https://wyoleg.gov/statutes/compress/title29.pdf",
            checked_on: "2026-12-20",
            requires_notarization: true,
        },
    ]
}

/// Look up one statutory state.
pub fn waiver_statute(state: &str) -> Option<WaiverStatute> {
    waiver_statutes()
        .into_iter()
        .find(|row| row.state.eq_ignore_ascii_case(state))
}

/// Preliminary notice deadline from first furnishing.
pub fn preliminary_deadline(state: &str, first_furnishing: NaiveDate) -> Option<(String, NaiveDate)> {
    match state.to_ascii_uppercase().as_str() {
        "AZ" => Some(("preliminary_notice".into(), first_furnishing + Duration::days(20))),
        "CA" => Some(("preliminary_notice".into(), first_furnishing + Duration::days(20))),
        "FL" => Some(("notice_to_owner".into(), first_furnishing + Duration::days(45))),
        _ => None,
    }
}

/// True when `due` is before the company-local date of `now_utc`.
pub fn is_overdue(tz: &CompanyTimeZone, due: NaiveDate, now_utc: chrono::DateTime<chrono::Utc>) -> bool {
    tz.local_date(now_utc) > due
}

/// Parse `YYYY-MM-DD`.
pub fn parse_date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn statutory_states_and_notice_deadlines() {
        assert_eq!(STATUTORY_WAIVER_STATES.len(), 12);
        assert!(waiver_statute("AZ").unwrap().citation.contains("33-1008"));
        assert!(waiver_statute("CA").unwrap().citation.contains("8132"));
        assert!(waiver_statute("MS").unwrap().requires_notarization);
        assert!(waiver_statute("WY").unwrap().requires_notarization);
        assert!(!waiver_statute("TX").unwrap().requires_notarization);
        let start = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert_eq!(preliminary_deadline("AZ", start).unwrap().1, start + Duration::days(20));
        assert_eq!(preliminary_deadline("FL", start).unwrap().1, start + Duration::days(45));
    }

    #[test]
    fn overdue_uses_company_local_date() {
        let tz = CompanyTimeZone::parse("America/Phoenix").unwrap();
        let due = NaiveDate::from_ymd_opt(2026, 12, 19).unwrap();
        let now = Utc.with_ymd_and_hms(2026, 12, 20, 8, 0, 0).unwrap();
        assert!(is_overdue(&tz, due, now));
    }
}
