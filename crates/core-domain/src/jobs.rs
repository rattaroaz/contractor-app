//! Built-in job status transitions used until Phase 7 state machines.

/// Allowed job statuses.
pub const JOB_STATUSES: &[&str] = &[
    "lead",
    "estimating",
    "proposed",
    "contracted",
    "scheduled",
    "in_progress",
    "punch",
    "complete",
    "closed",
    "cancelled",
];

/// True when `from` may move to `to`.
pub fn job_transition_allowed(from: &str, to: &str) -> bool {
    if from == to {
        return true;
    }
    matches!(
        (from, to),
        ("lead", "estimating" | "cancelled")
            | ("estimating", "proposed" | "cancelled")
            | ("proposed", "contracted" | "cancelled")
            | ("contracted", "scheduled" | "cancelled")
            | ("scheduled", "in_progress" | "cancelled")
            | ("in_progress", "punch" | "cancelled")
            | ("punch", "complete" | "cancelled")
            | ("complete", "closed")
    )
}

/// Default pipeline stage names in order.
pub const DEFAULT_STAGES: &[(&str, &str, i32, Option<i64>)] = &[
    ("New", "open", 1000, Some(7)),
    ("Contacted", "open", 2000, Some(7)),
    ("Site Visit Scheduled", "open", 3000, Some(10)),
    ("Estimating", "open", 5000, Some(14)),
    ("Proposal Sent", "open", 7000, Some(14)),
    ("Won", "won", 10000, None),
    ("Lost", "lost", 0, None),
];

/// Generic starter cost codes.
pub const STARTER_COST_CODES: &[(&str, &str, &str)] = &[
    ("01", "General conditions", "other"),
    ("02", "Site work", "other"),
    ("03", "Concrete", "material"),
    ("06", "Wood and plastics", "material"),
    ("09", "Finishes", "labor"),
    ("15", "Mechanical", "subcontract"),
    ("16", "Electrical", "subcontract"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_status_table_allows_forward_and_cancel() {
        assert!(job_transition_allowed("lead", "estimating"));
        assert!(job_transition_allowed("complete", "closed"));
        assert!(!job_transition_allowed("closed", "lead"));
        assert!(!job_transition_allowed("lead", "complete"));
    }
}
