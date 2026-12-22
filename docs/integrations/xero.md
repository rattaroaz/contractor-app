# Xero Accounting API

Checked 2026-12-20.

- OAuth: https://developer.xero.com/documentation/guides/oauth2/auth-flow
- Scopes: https://developer.xero.com/documentation/guides/oauth2/scopes
- Accounting API: https://developer.xero.com/documentation/api/accounting/overview
- Tracking Categories: https://developer.xero.com/documentation/api/accounting/trackingcategories

Authorization endpoint: `https://login.xero.com/identity/connect/authorize`. Token endpoint: `https://identity.xero.com/connect/token`. Access tokens last 30 minutes. Refresh tokens last 60 days.

This app targets the Xero Accounting API (`https://api.xero.com/api.xro/2.0`) and Tracking Categories for job and cost-code dimensions. The Xero Projects API is not used.

Live sandbox connect is blocked until the owner provides sandbox credentials.
