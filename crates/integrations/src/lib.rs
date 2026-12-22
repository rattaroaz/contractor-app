//! Accounting, payments, email, SMS, and calendar adapters behind traits.
//!
//! Live provider HTTP is optional. Tests and sandbox-less installs use recorded
//! fixtures and mock providers. Credentials are encrypted at rest and never logged.

mod comms;
mod crypto;
mod mapping;
mod mock;
mod oauth;
mod portal;
mod queue;
mod traits;
mod webhook;

pub use comms::{
    FileMatch, InboundMessage, NotificationRule, RecipientPrefs, file_message, honor_opt_out, injection_is_inert,
    render_template,
};
pub use crypto::{decrypt_secret, encrypt_secret, redact_secrets, secret_fingerprint};
pub use mapping::{
    MappedInvoice, MappedPayment, field_diff, map_internal_invoice_to_qbo, map_internal_invoice_to_xero,
    map_qbo_customer, map_qbo_invoice, map_xero_contact, map_xero_invoice, qbo_retainage_lines, reconcile_totals,
};
pub use mock::{MockAccounting, MockCalendar, MockEmail, MockPayment, MockSms, RecordedRequest};
pub use oauth::{
    HTTP_TIMEOUT_SECS, OauthProvider, QBO_ACCESS_TOKEN_SECS, QBO_REFRESH_TOKEN_SECS, XERO_ACCESS_TOKEN_SECS,
    XERO_REFRESH_TOKEN_SECS, authorization_url, oauth_docs, qbo_cdc_url, token_url, xero_accounting_base,
};
pub use portal::{CSRF_HEADER, MagicLink, PortalKind, csrf_ok, hash_token, magic_link_valid, portal_can_see_pricing};
pub use queue::{Backoff, QueueItem, QueueStatus, WorkerDecision, classify_http, next_backoff, should_dead_letter};
pub use traits::{
    AccountingProvider, CalendarProvider, EmailProvider, ExternalRecord, PaymentProvider, ProviderError, SmsProvider,
};
pub use webhook::{sign_stripe, verify_hmac_sha256, verify_stripe_signature};

/// Official documentation checked for Phase 10.
pub fn official_docs() -> &'static [(&'static str, &'static str)] {
    &[
        (
            "qbo_oauth",
            "https://developer.intuit.com/app/developer/qbo/docs/develop/authentication-and-authorization/oauth-2.0",
        ),
        (
            "qbo_discovery",
            "https://developer.intuit.com/app/developer/qbo/docs/develop/authentication-and-authorization/oauth-openid-discovery-doc",
        ),
        (
            "qbo_scopes",
            "https://developer.intuit.com/app/developer/qbo/docs/learn/scopes",
        ),
        (
            "qbo_limits",
            "https://developer.intuit.com/app/developer/qbo/docs/learn/limits-and-throttles",
        ),
        (
            "qbo_cdc",
            "https://developer.intuit.com/app/developer/qbo/docs/develop/explore-the-quickbooks-online-api/change-data-capture",
        ),
        (
            "qbo_partner",
            "https://developer.intuit.com/app/developer/qbo/docs/get-started/partner-faq",
        ),
        (
            "xero_oauth",
            "https://developer.xero.com/documentation/guides/oauth2/auth-flow",
        ),
        (
            "xero_scopes",
            "https://developer.xero.com/documentation/guides/oauth2/scopes",
        ),
        (
            "xero_accounting",
            "https://developer.xero.com/documentation/api/accounting/overview",
        ),
        (
            "xero_tracking",
            "https://developer.xero.com/documentation/api/accounting/trackingcategories",
        ),
        ("stripe_webhooks", "https://docs.stripe.com/webhooks"),
    ]
}
