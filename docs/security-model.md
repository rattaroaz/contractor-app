# Security model

## Authentication

Server users live in `users`. Passwords are hashed with Argon2id (19 MiB, 2 iterations, 1 lane). Verification is constant-time with respect to the stored hash. Access tokens are short-lived opaque tokens. Refresh tokens are stored hashed, rotated on use, and revocable. Login registers a `device_id`.

Failed logins are audited. After five failures the account locks for 15 minutes.

Optional TOTP MFA stores recovery codes hashed. OIDC login is behind the `oidc_enabled` company setting and is documented for identity-provider deployments; the default is off.

## Authorization

Roles use `<entity>.<action>` keys plus `financials.view_margins`, `payroll.view_pay_rates`, `admin.manage_users`, `admin.manage_customization`, and `sync.manage`.

System roles: Owner/Admin, Office Manager, Estimator, Project Manager, Field Lead, Crew, Accounting, Read-only. Field Lead and Crew cannot see margins or pay rates.

Field permissions are `hidden`, `read`, or `edit`. Hidden fields are omitted from responses. Writes to non-editable fields are rejected.

Crew and Field Lead job lists can be limited to assigned jobs.

Desktop standalone mode uses the same role and field-permission tables for local profiles.

## Tenant isolation

PostgreSQL enables row-level security on every tenant table. Policies use `company_id = NULLIF(current_setting('app.company_id', true), '')::uuid`, so a missing or empty setting yields no rows. `app.company_id`, `app.user_id`, `app.role`, and `app.branch_scope` are set with `SET LOCAL` inside an explicit transaction, which is safe behind PgBouncer transaction pooling.

The application role is not a superuser and does not have `BYPASSRLS`. `FORCE ROW LEVEL SECURITY` is applied so the table owner cannot bypass policies. Migrations run as a separate role.

SQLite has no RLS. Every repository query includes `company_id`.

## Agents

Agent principals are separate from human users. Tokens are hashed, rotatable, expiring, and revocable. Agent scopes can only narrow the sponsoring role. Agents cannot approve proposals. Dollar and rate limits are enforced server-side and breaches are audited.

## Audit

`change_log` records field-level old and new values. `audit_events` records login, failed login, permission change, export, backup, and restore. Both are append-only. Optional hash chaining stores the previous entry hash; `ca-server verify-audit` detects tampering.

## Hooks

Webhook and agent hook URLs must be HTTPS. Localhost is allowed for testing. Private and link-local addresses are blocked unless an admin allows LAN hooks.
