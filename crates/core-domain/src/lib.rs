//! Pure domain types for the contractor application.
//!
//! No I/O, no UI, no SQL.

mod actor;
mod compliance;
mod error;
mod estimating;
mod execution;
mod ids;
mod jobs;
mod money;
mod normalize;
mod quantity;
mod scheduling;
mod time_zone;

pub use actor::{ActorContext, ActorId, ActorLimits, ActorType, ApprovalStatus, ScopeSet};
pub use compliance::{
    ComplianceDoc, ComplianceRules, ComplianceStatus, DEFAULT_1099_THRESHOLD_MINOR, DEFAULT_REQUIRED_DOCS, KindStatus,
    backup_withholding_minor, compliance_as_of, gate_blocks, is_1099_excluded_corp, retainage_minor,
};
pub use error::DomainError;
pub use estimating::{
    EstimateTotals, PricedLine, PricingMode, TaxTreatment, TotalsInput, burdened_labor, compute_totals, extended_cost,
    margin_price, markup_price, qty_with_waste, toggle_pricing,
};
pub use execution::{
    STATUTORY_WAIVER_STATES, WaiverStatute, is_overdue, parse_date, preliminary_deadline, waiver_statute,
    waiver_statutes,
};
pub use ids::{CompanyId, DeterministicIdGen, DeviceId, EntityId, IdGen, SystemIdGen, UserId};
pub use jobs::{DEFAULT_STAGES, JOB_STATUSES, STARTER_COST_CODES, job_transition_allowed};
pub use money::{Currency, Money, Percent, format_currency_minor};
pub use normalize::{DEFAULT_COUNTRY, nfc, normalize_address, normalize_email, normalize_phone, phone_digits};
pub use quantity::{Quantity, Unit};
pub use scheduling::{
    EngineAssignment, EngineConflict, EngineDep, EngineTask, add_working_days, cascade, critical_path,
    detect_conflicts, detect_cycle, end_from_duration, is_working_day, next_working_day, prev_working_day,
    working_duration,
};
pub use time_zone::{CompanyTimeZone, ResolvedLocal};

/// UTC milliseconds since the Unix epoch.
pub type UnixMillis = i64;
