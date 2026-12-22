use ca_core_domain::CompanyTimeZone;
use serde::{Deserialize, Serialize};

/// Create or rename payload for a company.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreateCompany {
    /// Company id (canonical UUID).
    pub id: String,
    /// Display name.
    pub name: String,
    /// IANA time zone.
    pub time_zone: String,
}

/// Update company name and time zone.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompanyUpdate {
    /// Company id.
    pub id: String,
    /// New name.
    pub name: String,
    /// New time zone.
    pub time_zone: String,
}

/// Read a company.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GetCompany {
    /// Company id.
    pub id: String,
}

/// Agent or human price edit on an estimate or invoice.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FinancialPriceEdit {
    /// `estimates` or `invoices`.
    pub table: String,
    /// Row id.
    pub id: String,
    /// New total in minor units.
    pub total_minor: i64,
    /// Optional second row for multi-row staleness tests.
    pub secondary_table: Option<String>,
    /// Optional second row id.
    pub secondary_id: Option<String>,
}

/// Validate a company write.
pub fn validate_company(name: &str, time_zone: &str) -> Result<(), crate::CommandError> {
    if name.trim().is_empty() {
        return Err(crate::CommandError::validation("name", "name is required"));
    }
    CompanyTimeZone::parse(time_zone).map_err(|e| crate::CommandError::validation("time_zone", e.to_string()))?;
    Ok(())
}

/// Approved financial totals for a company.
pub fn financial_totals_query(db: &ca_storage_sqlite::Db, company_id: &str) -> Result<(i64, i64), crate::CommandError> {
    ca_storage_sqlite::financial_totals(db.conn(), company_id).map_err(|e| crate::CommandError::conflict(e.to_string()))
}
