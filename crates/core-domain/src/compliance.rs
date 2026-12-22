//! Subcontractor compliance status, gate, retainage, and 1099 math.

use chrono::NaiveDate;

/// Required document kinds for a company.
pub const DEFAULT_REQUIRED_DOCS: &[&str] = &[
    "coi_general_liability",
    "coi_auto_liability",
    "coi_umbrella",
    "coi_workers_comp",
    "state_contractor_license",
    "w9",
];

/// One compliance document snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComplianceDoc {
    /// Document kind.
    pub doc_kind: String,
    /// Expiry date.
    pub expires_on: Option<NaiveDate>,
    /// Coverage in minor units.
    pub coverage_limit_minor: Option<i64>,
    /// Additional insured ongoing.
    pub endorsement_additional_insured_ongoing: bool,
    /// Additional insured completed ops.
    pub endorsement_additional_insured_completed_ops: bool,
    /// Waiver of subrogation.
    pub endorsement_waiver_of_subrogation: bool,
    /// Primary and noncontributory.
    pub endorsement_primary_noncontributory: bool,
}

/// Gate configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComplianceRules {
    /// Required kinds.
    pub required_kinds: Vec<String>,
    /// Minimum coverage by kind.
    pub min_coverage_minor: i64,
    /// Expiring window in days.
    pub expiring_within_days: i64,
    /// Require the four endorsements on liability COIs.
    pub require_endorsements: bool,
}

impl Default for ComplianceRules {
    fn default() -> Self {
        Self {
            required_kinds: DEFAULT_REQUIRED_DOCS.iter().map(|s| (*s).to_string()).collect(),
            min_coverage_minor: 100_000_000,
            expiring_within_days: 30,
            require_endorsements: true,
        }
    }
}

/// Status of one required kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KindStatus {
    /// Kind.
    pub doc_kind: String,
    /// `compliant`, `expiring`, `expired`, or `missing`.
    pub status: String,
    /// Human reason.
    pub reason: String,
}

/// Overall status as of a date.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComplianceStatus {
    /// Worst status.
    pub status: String,
    /// Per-kind rows.
    pub kinds: Vec<KindStatus>,
}

fn worse(current: &str, next: &str) -> String {
    let rank = |s: &str| match s {
        "missing" => 3,
        "expired" => 2,
        "expiring" => 1,
        _ => 0,
    };
    if rank(next) > rank(current) {
        next.to_string()
    } else {
        current.to_string()
    }
}

/// Compute compliance as of `as_of`.
pub fn compliance_as_of(docs: &[ComplianceDoc], rules: &ComplianceRules, as_of: NaiveDate) -> ComplianceStatus {
    let mut kinds = Vec::new();
    let mut overall = "compliant".to_string();
    for kind in &rules.required_kinds {
        let matching: Vec<&ComplianceDoc> = docs.iter().filter(|d| d.doc_kind == *kind).collect();
        let row = if matching.is_empty() {
            if kind == "coi_workers_comp" && docs.iter().any(|d| d.doc_kind == "workers_comp_exemption") {
                KindStatus {
                    doc_kind: kind.clone(),
                    status: "compliant".into(),
                    reason: "Workers-comp exemption on file".into(),
                }
            } else {
                KindStatus {
                    doc_kind: kind.clone(),
                    status: "missing".into(),
                    reason: format!("Missing {kind}"),
                }
            }
        } else {
            let doc = matching
                .iter()
                .max_by_key(|d| d.expires_on.unwrap_or(NaiveDate::MAX))
                .copied()
                .unwrap();
            if let Some(expires) = doc.expires_on {
                if expires < as_of {
                    KindStatus {
                        doc_kind: kind.clone(),
                        status: "expired".into(),
                        reason: format!("{kind} expired"),
                    }
                } else if (expires - as_of).num_days() <= rules.expiring_within_days {
                    KindStatus {
                        doc_kind: kind.clone(),
                        status: "expiring".into(),
                        reason: format!("{kind} expires within {} days", rules.expiring_within_days),
                    }
                } else {
                    coverage_or_endorsement(kind, doc, rules)
                }
            } else {
                coverage_or_endorsement(kind, doc, rules)
            }
        };
        overall = worse(&overall, &row.status);
        kinds.push(row);
    }
    kinds.sort_by(|a, b| a.doc_kind.cmp(&b.doc_kind));
    ComplianceStatus { status: overall, kinds }
}

fn coverage_or_endorsement(kind: &str, doc: &ComplianceDoc, rules: &ComplianceRules) -> KindStatus {
    if kind.starts_with("coi_")
        && kind != "coi_workers_comp"
        && doc.coverage_limit_minor.unwrap_or(0) < rules.min_coverage_minor
    {
        return KindStatus {
            doc_kind: kind.into(),
            status: "missing".into(),
            reason: format!("{kind} coverage below minimum"),
        };
    }
    if rules.require_endorsements
        && matches!(kind, "coi_general_liability" | "coi_auto_liability" | "coi_umbrella")
        && !(doc.endorsement_additional_insured_ongoing
            && doc.endorsement_additional_insured_completed_ops
            && doc.endorsement_waiver_of_subrogation
            && doc.endorsement_primary_noncontributory)
    {
        return KindStatus {
            doc_kind: kind.into(),
            status: "missing".into(),
            reason: format!("{kind} missing required endorsements"),
        };
    }
    KindStatus {
        doc_kind: kind.into(),
        status: "compliant".into(),
        reason: "On file".into(),
    }
}

/// True when the gate should block work orders or payments.
pub fn gate_blocks(status: &ComplianceStatus) -> bool {
    matches!(status.status.as_str(), "expired" | "missing")
}

/// Retainage withheld from a gross amount using basis points.
pub fn retainage_minor(gross_minor: i64, retainage_bp: i64) -> i64 {
    (gross_minor.saturating_mul(retainage_bp) + 5_000) / 10_000
}

/// 24% backup withholding.
pub fn backup_withholding_minor(gross_minor: i64, required: bool) -> i64 {
    if required {
        (gross_minor.saturating_mul(24) + 50) / 100
    } else {
        0
    }
}

/// C-corps and S-corps are excluded from 1099-NEC.
pub fn is_1099_excluded_corp(tax_classification: &str) -> bool {
    matches!(tax_classification, "c_corp" | "s_corp")
}

/// Default 2026 reporting threshold: $2,000.
pub const DEFAULT_1099_THRESHOLD_MINOR: i64 = 200_000;

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn good(kind: &str, expires: NaiveDate) -> ComplianceDoc {
        ComplianceDoc {
            doc_kind: kind.into(),
            expires_on: Some(expires),
            coverage_limit_minor: Some(100_000_000),
            endorsement_additional_insured_ongoing: true,
            endorsement_additional_insured_completed_ops: true,
            endorsement_waiver_of_subrogation: true,
            endorsement_primary_noncontributory: true,
        }
    }

    #[test]
    fn p5_t4_status_as_of_date() {
        let rules = ComplianceRules::default();
        let as_of = date(2026, 12, 20);
        let mut docs: Vec<_> = DEFAULT_REQUIRED_DOCS
            .iter()
            .map(|kind| good(kind, date(2027, 6, 1)))
            .collect();
        assert_eq!(compliance_as_of(&docs, &rules, as_of).status, "compliant");
        docs[0].expires_on = Some(date(2027, 1, 5));
        assert_eq!(compliance_as_of(&docs, &rules, as_of).status, "expiring");
        docs[0].expires_on = Some(date(2026, 12, 1));
        assert_eq!(compliance_as_of(&docs, &rules, as_of).status, "expired");
        docs.remove(0);
        assert_eq!(compliance_as_of(&docs, &rules, as_of).status, "missing");
        assert!(gate_blocks(&compliance_as_of(&docs, &rules, as_of)));
        assert_eq!(retainage_minor(10_000, 1000), 1_000);
        assert_eq!(backup_withholding_minor(10_000, true), 2_400);
        assert!(is_1099_excluded_corp("c_corp"));
        assert_eq!(DEFAULT_1099_THRESHOLD_MINOR, 200_000);
    }
}
