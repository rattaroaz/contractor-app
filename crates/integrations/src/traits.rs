//! Provider traits used by the integration worker.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Provider failure.
#[derive(Clone, Debug, thiserror::Error)]
pub enum ProviderError {
    /// Temporary failure; retry later.
    #[error("retry: {0}")]
    Retry(String),
    /// Provider asked the caller to wait.
    #[error("rate limited")]
    RateLimited {
        /// Seconds to wait.
        retry_after_secs: u64,
    },
    /// Permanent failure.
    #[error("{0}")]
    Fatal(String),
    /// Simulated timeout after the provider accepted a create.
    #[error("timeout after accept")]
    TimeoutAfterAccept,
}

/// One external record.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExternalRecord {
    /// External id.
    pub external_id: String,
    /// Entity kind.
    pub entity: String,
    /// Payload.
    pub payload: Value,
    /// Content hash.
    pub hash: String,
}

/// Accounting provider (QuickBooks Online, Xero, or mock).
pub trait AccountingProvider {
    /// Provider key.
    fn provider(&self) -> &'static str;
    /// Create or update a customer.
    fn upsert_customer(&mut self, idempotency_key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError>;
    /// Create or update a vendor.
    fn upsert_vendor(&mut self, idempotency_key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError>;
    /// Create or update an invoice.
    fn upsert_invoice(&mut self, idempotency_key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError>;
    /// Create or update a bill.
    fn upsert_bill(&mut self, idempotency_key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError>;
    /// Create or update a payment.
    fn upsert_payment(&mut self, idempotency_key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError>;
    /// Void an invoice or bill.
    fn void_entity(&mut self, entity: &str, external_id: &str) -> Result<(), ProviderError>;
    /// Pull records changed since a cursor.
    fn pull_changes(&mut self, entity: &str) -> Result<Vec<ExternalRecord>, ProviderError>;
}

/// Card/ACH payment links.
pub trait PaymentProvider {
    /// Create a payment link.
    fn create_link(
        &mut self,
        invoice_id: &str,
        amount_minor: i64,
        idempotency_key: &str,
    ) -> Result<String, ProviderError>;
    /// Refund a payment.
    fn refund(&mut self, payment_id: &str, amount_minor: i64) -> Result<String, ProviderError>;
}

/// Outbound email.
pub trait EmailProvider {
    /// Send one message. Returns a provider id.
    fn send(&mut self, to: &str, subject: &str, body: &str) -> Result<String, ProviderError>;
}

/// Outbound SMS.
pub trait SmsProvider {
    /// Send one SMS.
    fn send(&mut self, to: &str, body: &str) -> Result<String, ProviderError>;
}

/// Calendar sync.
pub trait CalendarProvider {
    /// Push an appointment.
    fn upsert_event(&mut self, uid: &str, summary: &str, start: &str) -> Result<String, ProviderError>;
    /// Pull remote events.
    fn pull_events(&mut self) -> Result<Vec<ExternalRecord>, ProviderError>;
}
