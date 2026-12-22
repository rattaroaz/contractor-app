# ADR-0005: Sync engine evaluation

## Status

Accepted for Phase 9.

## Context

P9-49 requires a spike of proven Postgres-to-SQLite and local-first engines before building a custom transport. Candidates reviewed: PowerSync (`powersync` Rust crate), ElectricSQL, and Turso Sync.

This application needs:

- Field-level merges of concurrent edits to different columns
- Append-only financial events with derived-total recomputation
- Per-role field omission (scoped-out fields omitted, not nulled)
- Phase 7 custom-schema sync
- Agent proposal sync without raw tokens
- Offline standalone desktop that later migrates onto a server
- SQLite **and** PostgreSQL server backends

## Evaluation

| Requirement | PowerSync | ElectricSQL | Turso Sync | Custom HLC engine |
|---|---|---|---|---|
| Field-level merge | Row/bucket replication; last write is typically row-level | Shape replication from Postgres | Page/WAL replica | Field LWW by HLC with device-id ties |
| Append-only financial events | Possible if modeled as inserts, not native | Same | Same | Union on id, ignore duplicates |
| Per-role field omission | Bucket rules, not per-field omit-without-null | Shape filters | Not field-scoped | Pull omits hidden fields |
| Custom schema | Publication/schema coupling | Postgres publication | libSQL schema | Table-generic apply |
| Agent proposals | App-level | App-level | App-level | First server-accepted decision wins |
| Standalone then migrate | Designed around a hosted Postgres source | Designed around Postgres | Designed around Turso | Desktop SQLite uploads once, then replicas |
| SQLite server backend | PowerSync service expects Postgres | Electric expects Postgres | Turso cloud/libSQL | Same protocol on SQLite WAL and Postgres |

PowerSync, ElectricSQL, and Turso Sync are proven replicators. None of them implement this app's field-level HLC merge, financial aggregate review conflicts, omit-not-null field scoping, or standalone-to-either-backend migration without a large adapter that would reintroduce the custom rules anyway.

## Decision

Stay custom. Use the Phase 0 HLC, outbox, and change_log. Transport is HTTPS push/pull plus WebSocket "changes available" notifications. Apply the financial-aggregate concurrency rules in P9-13 and P9-17.

## Consequences

The server assigns `server_seq` per company. Clients pull by cursor. Conflicts that touch posted invoices, signed contracts, signature records, or number collisions stay open for human review.
