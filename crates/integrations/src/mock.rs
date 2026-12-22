//! Mock providers that record requests and honor idempotency keys.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::traits::{
    AccountingProvider, CalendarProvider, EmailProvider, ExternalRecord, PaymentProvider, ProviderError, SmsProvider,
};

/// One recorded provider request.
#[derive(Clone, Debug)]
pub struct RecordedRequest {
    /// Operation.
    pub operation: String,
    /// Idempotency key.
    pub idempotency_key: String,
    /// Payload.
    pub payload: Value,
}

fn hash_payload(payload: &Value) -> String {
    hex::encode(Sha256::digest(payload.to_string().as_bytes()))
}

/// In-memory accounting provider.
#[derive(Default)]
pub struct MockAccounting {
    /// Recorded requests.
    pub requests: Vec<RecordedRequest>,
    /// Created records by idempotency key.
    pub created: BTreeMap<String, ExternalRecord>,
    next_id: u64,
    /// When true, the next create succeeds internally then returns TimeoutAfterAccept.
    pub timeout_after_accept: bool,
    /// Remote records available to pull.
    pub remote: Vec<ExternalRecord>,
}

impl MockAccounting {
    /// Count creates for an idempotency key.
    pub fn create_count(&self, key: &str) -> usize {
        self.requests.iter().filter(|r| r.idempotency_key == key).count()
    }

    fn upsert(&mut self, operation: &str, key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError> {
        self.requests.push(RecordedRequest {
            operation: operation.into(),
            idempotency_key: key.into(),
            payload: payload.clone(),
        });
        if let Some(existing) = self.created.get(key) {
            return Ok(existing.clone());
        }
        self.next_id += 1;
        let record = ExternalRecord {
            external_id: format!("ext-{}", self.next_id),
            entity: operation.into(),
            payload: payload.clone(),
            hash: hash_payload(payload),
        };
        self.created.insert(key.into(), record.clone());
        if self.timeout_after_accept {
            self.timeout_after_accept = false;
            return Err(ProviderError::TimeoutAfterAccept);
        }
        Ok(record)
    }
}

impl AccountingProvider for MockAccounting {
    fn provider(&self) -> &'static str {
        "mock"
    }

    fn upsert_customer(&mut self, idempotency_key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError> {
        self.upsert("customer", idempotency_key, payload)
    }

    fn upsert_vendor(&mut self, idempotency_key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError> {
        self.upsert("vendor", idempotency_key, payload)
    }

    fn upsert_invoice(&mut self, idempotency_key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError> {
        self.upsert("invoice", idempotency_key, payload)
    }

    fn upsert_bill(&mut self, idempotency_key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError> {
        self.upsert("bill", idempotency_key, payload)
    }

    fn upsert_payment(&mut self, idempotency_key: &str, payload: &Value) -> Result<ExternalRecord, ProviderError> {
        self.upsert("payment", idempotency_key, payload)
    }

    fn void_entity(&mut self, entity: &str, external_id: &str) -> Result<(), ProviderError> {
        self.requests.push(RecordedRequest {
            operation: format!("void:{entity}"),
            idempotency_key: external_id.into(),
            payload: json!({"external_id": external_id}),
        });
        Ok(())
    }

    fn pull_changes(&mut self, entity: &str) -> Result<Vec<ExternalRecord>, ProviderError> {
        Ok(self.remote.iter().filter(|r| r.entity == entity).cloned().collect())
    }
}

/// Mock payment provider.
#[derive(Default)]
pub struct MockPayment {
    /// Created links.
    pub links: Vec<(String, i64, String)>,
    /// Refunds.
    pub refunds: Vec<(String, i64)>,
}

impl PaymentProvider for MockPayment {
    fn create_link(
        &mut self,
        invoice_id: &str,
        amount_minor: i64,
        idempotency_key: &str,
    ) -> Result<String, ProviderError> {
        if let Some((_, _, key)) = self.links.iter().find(|(_, _, key)| key == idempotency_key) {
            return Ok(format!("https://pay.example.test/{key}"));
        }
        self.links
            .push((invoice_id.into(), amount_minor, idempotency_key.into()));
        Ok(format!("https://pay.example.test/{idempotency_key}"))
    }

    fn refund(&mut self, payment_id: &str, amount_minor: i64) -> Result<String, ProviderError> {
        self.refunds.push((payment_id.into(), amount_minor));
        Ok(format!("re-{payment_id}"))
    }
}

/// Mock email provider.
#[derive(Default)]
pub struct MockEmail {
    /// Sent messages.
    pub sent: Vec<(String, String, String)>,
}

impl EmailProvider for MockEmail {
    fn send(&mut self, to: &str, subject: &str, body: &str) -> Result<String, ProviderError> {
        self.sent.push((to.into(), subject.into(), body.into()));
        Ok(format!("email-{}", self.sent.len()))
    }
}

/// Mock SMS provider.
#[derive(Default)]
pub struct MockSms {
    /// Sent messages.
    pub sent: Vec<(String, String)>,
}

impl SmsProvider for MockSms {
    fn send(&mut self, to: &str, body: &str) -> Result<String, ProviderError> {
        self.sent.push((to.into(), body.into()));
        Ok(format!("sms-{}", self.sent.len()))
    }
}

/// Mock calendar provider.
#[derive(Default)]
pub struct MockCalendar {
    /// Events.
    pub events: Vec<(String, String, String)>,
}

impl CalendarProvider for MockCalendar {
    fn upsert_event(&mut self, uid: &str, summary: &str, start: &str) -> Result<String, ProviderError> {
        self.events.push((uid.into(), summary.into(), start.into()));
        Ok(uid.into())
    }

    fn pull_events(&mut self) -> Result<Vec<ExternalRecord>, ProviderError> {
        Ok(self
            .events
            .iter()
            .map(|(uid, summary, start)| ExternalRecord {
                external_id: uid.clone(),
                entity: "event".into(),
                payload: json!({"uid": uid, "summary": summary, "start": start}),
                hash: hash_payload(&json!({"uid": uid})),
            })
            .collect())
    }
}
