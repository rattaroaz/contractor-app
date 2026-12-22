# Custom metadata schema

Local REST shapes, implemented as HTTP on the server in Phase 8:

- `GET /v1/schema`
- `GET /v1/entities/{api_name}`
- `POST /v1/entities/{api_name}`
- `GET /v1/entities/{api_name}/{id}`
- `PATCH /v1/entities/{api_name}/{id}`

`api_tokens` stores a hashed token, scopes, and `expires_at`. Loopback HTTP stays off unless enabled in settings.
