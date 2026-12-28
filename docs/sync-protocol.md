# Sync protocol

Protocol version: `1`.

## Standalone outbox retention

`sync_outbox` is append-only for application writes. Compaction is logical: the pusher sends a coalesced view and marks originals pushed. In standalone mode, `admin.retain_outbox` is the audited maintenance path. It copies aged rows that already exist in `change_log` into `sync_outbox_archive`, drops the delete trigger for that maintenance transaction, prunes the archived rows, and restores the trigger. `change_log` remains the permanent history.

## Transport

HTTPS carries push and pull batches. WebSocket `/ws` notifies connected clients that a new `server_seq` exists; clients then pull. gRPC is not used (ADR-0004, ADR-0005).

Compression: v1 sends identity JSON. Clients may gzip in a later protocol version after negotiation.

## Authentication

Bearer access tokens from `/api/v1/auth/login`. Device registration happens at `POST /sync/negotiate` with `device_id` and `device_name`. Tokens are stored in the OS keychain when available, otherwise a 0600 file under the data directory.

## Negotiation

`POST /sync/negotiate` with `{protocol_version, device_id, device_name}`. An incompatible version returns `update_required: true`.

## Change unit

```
Change {
  change_id, table, row_id, op, fields, base_row_version?,
  hlc, device_id, company_id, actor_user_id
}
```

`change_id` is the idempotency key. Re-sending the same id is acknowledged without reapplying.

## Push

`POST /sync/push` accepts a batch (max 500). The server validates company and field permissions, rejects HLCs more than 5 minutes ahead with `clock_ahead`, applies accepted changes in a transaction, assigns a monotonic `server_seq` per company, and returns per-change `accepted`, `merged`, `conflict`, or `rejected`.

## Pull

`GET /sync/pull?cursor=&limit=&device_id=` returns changes after the cursor that the user may see, `next_cursor`, and `has_more`. Hidden financial fields are omitted, not nulled. A device whose cursor is older than the tombstone purge watermark receives `resync_required`.

## Errors

| Code | Meaning |
|---|---|
| `update_required` | Protocol mismatch |
| `clock_ahead` | Remote HLC too far in the future |
| `resync_required` | Full re-snapshot required |
| `forbidden` | Table or field not writable |
| `payload_too_large` | Batch or blob limit |
| `unauthorized` | Missing or invalid token |

Retry with exponential backoff and jitter. Stable `change_id` values make retries safe.

## Blobs

`POST /blobs/{sha256}` uploads if missing and verifies the hash. `GET /blobs/{sha256}` downloads. `HEAD /blobs/{sha256}` checks existence. The Phase 8 `/api/v1/blobs/{sha256}` PUT/GET routes remain available.

## Apply order

Pulled deltas apply with `PRAGMA defer_foreign_keys = ON`. Orphans park in `parked_deltas` and retry after parents arrive. Unique collisions write `sync_conflicts` and the rest of the batch continues.

## Derived totals

After apply, replicas recompute invoice paid/balance and job contract value from append-only source events.

## Agent data

`agent_principals`, `agent_scopes`, `agent_limits`, `agent_proposals`, `agent_proposal_events`, and `domain_events` sync. Raw agent tokens never appear in payloads. Local MCP agents keep working against the local replica; proposals sync. Revoked agents are enforced after the next pull.

## Local agents

When connected, desktop-local schedulers for server-owned automations stay disabled to avoid duplicate reminders.
