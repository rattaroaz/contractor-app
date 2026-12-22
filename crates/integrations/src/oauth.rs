//! OAuth 2.0 endpoints recorded from official QuickBooks Online and Xero docs.

/// HTTP timeout used for provider REST calls. Intuit's REST timeout is 45 s
/// as of 2026-12-15; this client stays at 35 s so the app fails first.
pub const HTTP_TIMEOUT_SECS: u64 = 35;

/// QBO access token lifetime from Intuit OpenID docs (`expires_in` starts at 3600).
pub const QBO_ACCESS_TOKEN_SECS: u64 = 3600;
/// QBO refresh token rolling lifetime (100 days).
pub const QBO_REFRESH_TOKEN_SECS: u64 = 8_726_400;
/// Xero access token lifetime (30 minutes).
pub const XERO_ACCESS_TOKEN_SECS: u64 = 1800;
/// Xero refresh token lifetime (60 days).
pub const XERO_REFRESH_TOKEN_SECS: u64 = 5_184_000;

/// Supported OAuth providers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OauthProvider {
    /// QuickBooks Online.
    QuickBooksOnline,
    /// Xero Accounting API.
    Xero,
}

/// Official docs checked on 2026-12-20.
pub fn oauth_docs(provider: OauthProvider) -> &'static str {
    match provider {
        OauthProvider::QuickBooksOnline => {
            "https://developer.intuit.com/app/developer/qbo/docs/develop/authentication-and-authorization/oauth-2.0"
        }
        OauthProvider::Xero => "https://developer.xero.com/documentation/guides/oauth2/auth-flow",
    }
}

/// Authorization URL for the connect flow. Tokens stay on the server.
pub fn authorization_url(provider: OauthProvider, client_id: &str, redirect_uri: &str, state: &str) -> String {
    match provider {
        OauthProvider::QuickBooksOnline => format!(
            "https://appcenter.intuit.com/connect/oauth2?client_id={client_id}&redirect_uri={redirect_uri}&response_type=code&scope=com.intuit.quickbooks.accounting&state={state}"
        ),
        OauthProvider::Xero => format!(
            "https://login.xero.com/identity/connect/authorize?response_type=code&client_id={client_id}&redirect_uri={redirect_uri}&scope=openid%20profile%20email%20offline_access%20accounting.invoices%20accounting.payments%20accounting.contacts%20accounting.settings&state={state}"
        ),
    }
}

/// Token endpoint.
pub fn token_url(provider: OauthProvider) -> &'static str {
    match provider {
        OauthProvider::QuickBooksOnline => "https://oauth.platform.intuit.com/oauth2/v1/tokens/bearer",
        OauthProvider::Xero => "https://identity.xero.com/connect/token",
    }
}

/// QBO CDC endpoint template.
pub fn qbo_cdc_url(realm_id: &str, entities: &str, changed_since: &str) -> String {
    format!(
        "https://quickbooks.api.intuit.com/v3/company/{realm_id}/cdc?entities={entities}&changedSince={changed_since}"
    )
}

/// Xero Accounting API base. Tracking Categories live here, not in the Projects API.
pub fn xero_accounting_base() -> &'static str {
    "https://api.xero.com/api.xro/2.0"
}
