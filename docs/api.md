# HTTP API

Base path: `/api/v1`.

## Auth

- `POST /api/v1/auth/login` — email, password, optional TOTP. Returns access token, refresh token, and `device_id`.
- `POST /api/v1/auth/refresh` — rotates the refresh token.
- `POST /api/v1/auth/password-reset` — admin reset. Self-service reset waits for email in Phase 10.

Send `Authorization: Bearer <access_token>`.

## Entities

For built-in and custom entities:

- `GET /api/v1/{entity}?limit=&offset=&sort=`
- `POST /api/v1/{entity}`
- `GET /api/v1/{entity}/{id}`
- `PATCH /api/v1/{entity}/{id}` with `row_version` (409 on conflict)
- `DELETE /api/v1/{entity}/{id}` soft delete
- `POST /api/v1/{entity}/{id}/restore`

Custom records use `custom_records` or `custom`.

## Other

- `PUT/GET /api/v1/blobs/{sha256}` — content hash must match; 25 MiB limit
- `GET /api/v1/export/{json|csv|sql}` — admin export, audited
- `GET /api/v1/audit` — audit events
- `GET /api/v1/search?q=`
- `GET /api/v1/proposals` and `POST /api/v1/proposals/{id}/approve` — human approval
- `GET /ws` — change notifications
- `POST /mcp` — MCP Streamable HTTP
- `GET /openapi.json`

## Errors

```json
{"code":"conflict","message":"stale row_version","details":{},"request_id":"..."}
```

Validation errors list fields in `details.fields`.

## MCP authorization

The server is an OAuth 2.1 resource server:

- Protected Resource Metadata: `GET /.well-known/oauth-protected-resource` (RFC 9728)
- Authorization server metadata advertises Client ID Metadata Documents and resource indicators (RFC 8707)
- LAN setups may use server-issued agent tokens when no identity provider is configured

Sources checked 2026-12-20:

- https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization
- https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization
- Streamable HTTP transport notes from the 2026-07-28 MCP specification
