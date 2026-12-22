//! Mapping between internal records and QuickBooks Online / Xero payloads.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Mapped invoice ready to push.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MappedInvoice {
    /// Provider payload.
    pub payload: Value,
    /// Gross minor units.
    pub gross_minor: i64,
    /// Retainage withheld minor units.
    pub retainage_minor: i64,
}

/// Mapped payment.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MappedPayment {
    /// Provider payload.
    pub payload: Value,
    /// Amount minor units.
    pub amount_minor: i64,
}

fn hash_payload(payload: &Value) -> String {
    hex::encode(Sha256::digest(payload.to_string().as_bytes()))
}

fn dollars(minor: i64) -> f64 {
    minor as f64 / 100.0
}

/// QBO has no native retainage field. Map retainage as gross revenue plus a
/// negative Retainage Withheld service line posting to Retainage Receivable
/// (client) or Retainage Payable (sub).
pub fn qbo_retainage_lines(gross_minor: i64, retainage_minor: i64, side: &str) -> Vec<Value> {
    let account = if side == "sub" {
        "Retainage Payable"
    } else {
        "Retainage Receivable"
    };
    let mut lines = vec![json!({
        "DetailType": "SalesItemLineDetail",
        "Amount": dollars(gross_minor),
        "Description": "Contract revenue",
        "SalesItemLineDetail": {"ItemRef": {"name": "Services"}}
    })];
    if retainage_minor > 0 {
        lines.push(json!({
            "DetailType": "SalesItemLineDetail",
            "Amount": -dollars(retainage_minor),
            "Description": "Retainage Withheld",
            "SalesItemLineDetail": {
                "ItemRef": {"name": "Retainage Withheld"},
                "AccountRef": {"name": account}
            }
        }));
    }
    lines
}

/// Map an internal invoice to a QBO Invoice payload.
pub fn map_internal_invoice_to_qbo(
    customer_external_id: &str,
    doc_number: &str,
    gross_minor: i64,
    retainage_minor: i64,
) -> MappedInvoice {
    let payload = json!({
        "DocNumber": doc_number,
        "CustomerRef": {"value": customer_external_id},
        "Line": qbo_retainage_lines(gross_minor, retainage_minor, "client")
    });
    MappedInvoice {
        payload,
        gross_minor,
        retainage_minor,
    }
}

/// Map an internal invoice to a Xero Accounting API invoice with Tracking Categories.
pub fn map_internal_invoice_to_xero(
    contact_id: &str,
    invoice_number: &str,
    gross_minor: i64,
    retainage_minor: i64,
    job_tracking: &str,
    cost_code_tracking: &str,
) -> MappedInvoice {
    let net = gross_minor - retainage_minor;
    let payload = json!({
        "Type": "ACCREC",
        "InvoiceNumber": invoice_number,
        "Contact": {"ContactID": contact_id},
        "LineItems": [{
            "Description": "Contract revenue",
            "Quantity": 1,
            "UnitAmount": dollars(net),
            "AccountCode": "200",
            "Tracking": [
                {"Name": "Job", "Option": job_tracking},
                {"Name": "Cost Code", "Option": cost_code_tracking}
            ]
        }],
        "Status": "AUTHORISED"
    });
    MappedInvoice {
        payload,
        gross_minor,
        retainage_minor,
    }
}

/// Map a recorded QBO customer fixture.
pub fn map_qbo_customer(payload: &Value) -> Value {
    json!({
        "external_id": payload.get("Id").and_then(|v| v.as_str()).unwrap_or(""),
        "display_name": payload.get("DisplayName").and_then(|v| v.as_str()).unwrap_or(""),
        "email": payload.pointer("/PrimaryEmailAddr/Address").and_then(|v| v.as_str()).unwrap_or(""),
        "hash": hash_payload(payload)
    })
}

/// Map a recorded QBO invoice fixture.
pub fn map_qbo_invoice(payload: &Value) -> Value {
    json!({
        "external_id": payload.get("Id").and_then(|v| v.as_str()).unwrap_or(""),
        "doc_number": payload.get("DocNumber").and_then(|v| v.as_str()).unwrap_or(""),
        "total_minor": ((payload.get("TotalAmt").and_then(|v| v.as_f64()).unwrap_or(0.0) * 100.0).round() as i64),
        "hash": hash_payload(payload)
    })
}

/// Map a recorded Xero contact fixture.
pub fn map_xero_contact(payload: &Value) -> Value {
    json!({
        "external_id": payload.get("ContactID").and_then(|v| v.as_str()).unwrap_or(""),
        "display_name": payload.get("Name").and_then(|v| v.as_str()).unwrap_or(""),
        "email": payload.get("EmailAddress").and_then(|v| v.as_str()).unwrap_or(""),
        "hash": hash_payload(payload)
    })
}

/// Map a recorded Xero invoice fixture.
pub fn map_xero_invoice(payload: &Value) -> Value {
    json!({
        "external_id": payload.get("InvoiceID").and_then(|v| v.as_str()).unwrap_or(""),
        "doc_number": payload.get("InvoiceNumber").and_then(|v| v.as_str()).unwrap_or(""),
        "total_minor": ((payload.get("Total").and_then(|v| v.as_f64()).unwrap_or(0.0) * 100.0).round() as i64),
        "hash": hash_payload(payload)
    })
}

/// Compare internal vs external totals and list mismatches.
pub fn reconcile_totals(kind: &str, internal: &[(String, i64)], external: &[(String, i64)]) -> Vec<Value> {
    let mut mismatches = Vec::new();
    for (id, amount) in internal {
        match external.iter().find(|(eid, _)| eid == id) {
            Some((_, ext)) if ext != amount => mismatches.push(json!({
                "kind": kind,
                "id": id,
                "internal_minor": amount,
                "external_minor": ext,
                "reason": "amount_mismatch"
            })),
            None => mismatches.push(json!({
                "kind": kind,
                "id": id,
                "internal_minor": amount,
                "external_minor": Value::Null,
                "reason": "missing_external"
            })),
            _ => {}
        }
    }
    for (id, amount) in external {
        if !internal.iter().any(|(iid, _)| iid == id) {
            mismatches.push(json!({
                "kind": kind,
                "id": id,
                "internal_minor": Value::Null,
                "external_minor": amount,
                "reason": "missing_internal"
            }));
        }
    }
    mismatches
}

/// Human-readable field diff between two JSON objects.
pub fn field_diff(ours: &Value, theirs: &Value) -> Vec<Value> {
    let mut keys: Vec<String> = Vec::new();
    if let Some(map) = ours.as_object() {
        keys.extend(map.keys().cloned());
    }
    if let Some(map) = theirs.as_object() {
        for key in map.keys() {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
    }
    keys.sort();
    keys.into_iter()
        .filter_map(|key| {
            let left = ours.get(&key).cloned().unwrap_or(Value::Null);
            let right = theirs.get(&key).cloned().unwrap_or(Value::Null);
            if left == right {
                None
            } else {
                Some(json!({
                    "field": key,
                    "ours": left,
                    "theirs": right,
                    "label": format!("{key}: {left} -> {right}")
                }))
            }
        })
        .collect()
}
