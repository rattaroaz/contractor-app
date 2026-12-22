# Threat model

## Assets

- Company books: estimates, invoices, payments, job cost, payroll rates
- Customer and site records, including gate codes
- Documents, photos, signatures, and backups
- Agent tokens, integration refresh tokens, portal magic links
- Audit history

## Actors

- Office staff and admins
- Field crew
- Clients and subcontractors using portals
- Local or remote agents
- External attackers on the network or with a stolen laptop

## Trust boundaries

| Boundary | Trust rule |
|---|---|
| Desktop | Local SQLite and blobs stay on the machine. Optional encryption uses a key in the local keychain file. |
| Server | Auth, RBAC, and tenant isolation. TLS for non-loopback binds. |
| Portals | Magic links, CSRF, and role-specific data. Crew never sees pricing. |
| Integrations | Tokens stay encrypted. Agents cannot post, send, or create payment links. |
| MCP | Tokens are hashed. Agents cannot approve, sign, send, or post. |

## Agent threats

- Prompt injection through documents, email, SMS, or portal text. Untrusted content is data. Injection fixtures send nothing.
- Over-broad scopes. Defaults are read-only plus propose. Deny wins.
- Token theft. Tokens are shown once, stored hashed, rotatable, and redacted from logs and crash reports.
- Replay. Idempotency keys return the original result.
- Runaway loops. Fuel, rate limits, and proposal caps stop agents.
- Hook SSRF. Private and link-local URLs are blocked unless LAN hooks are allowed.
- Data exfiltration through tool results. Field permissions omit hidden fields.

## Mitigations

Release builds reject development flags. Newer schemas are refused. Pre-migration backups run before schema changes. Audit hash chains detect tampering. Optional features that send data off the machine stay off by default.
