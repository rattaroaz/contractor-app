# QuickBooks Online

Checked 2026-12-20.

- OAuth 2.0: https://developer.intuit.com/app/developer/qbo/docs/develop/authentication-and-authorization/oauth-2.0
- Discovery: https://developer.intuit.com/app/developer/qbo/docs/develop/authentication-and-authorization/oauth-openid-discovery-doc
- Scopes: https://developer.intuit.com/app/developer/qbo/docs/learn/scopes
- Limits and 45 s REST timeout: https://developer.intuit.com/app/developer/qbo/docs/learn/limits-and-throttles
- CDC: https://developer.intuit.com/app/developer/qbo/docs/develop/explore-the-quickbooks-online-api/change-data-capture
- Partner metering: https://developer.intuit.com/app/developer/qbo/docs/get-started/partner-faq

Authorization endpoint: `https://appcenter.intuit.com/connect/oauth2`. Token endpoint: `https://oauth.platform.intuit.com/oauth2/v1/tokens/bearer`. Scope used: `com.intuit.quickbooks.accounting`. Access tokens last 3600 seconds. Refresh tokens roll for 100 days.

The client HTTP timeout is 35 seconds. Change detection uses webhooks plus CDC (`/v3/company/{realmId}/cdc`) and batch endpoints. CDC look-back is 30 days and 1000 objects.

Retainage: QuickBooks Online has no native retainage field. Invoices post gross revenue plus a negative `Retainage Withheld` service line to `Retainage Receivable` (client) or `Retainage Payable` (sub).

Live sandbox connect is blocked until the owner provides sandbox credentials. Tests use recorded fixtures and the mock provider.
