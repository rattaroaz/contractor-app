# ADR-0004 Storage backends

## Status

Accepted for Phase 8.

## Context

The roadmap listed `ADR-0003-storage-backends.md`, but ADR-0003 already records the plugin runtime. This ADR records the storage-backend decision.

## Decision

- SQLite WAL is the single-node self-hosting backend. One writer queue, `synchronous=FULL`, local disk only, one server process per file.
- PostgreSQL with sqlx is the scale-up backend. Row-level security isolates companies. Migrations run as a separate role.
- Both backends implement `ca_storage_core::Store`.
- Sync transport for v1 is HTTPS plus WebSocket notifications. gRPC/`tonic` is not used.
- Canonical checksums use lowercase UUID text, UTC RFC 3339 timestamps with millisecond precision, booleans as `true`/`false`, JSON with sorted keys, integer minor units, and a distinct NULL encoding.

## Consequences

Desktop standalone continues to use SQLite through `app-commands`. The server can open either backend. Cross-backend migration exports SQLite and validates row counts and checksums before a company moves to PostgreSQL.
