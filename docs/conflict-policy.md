# Conflict policy

Default rule: field-level last-writer-wins by HLC. Equal HLCs break ties by device id ordering. The merge is commutative, associative, and idempotent.

## Never field-LWW

Stored derived totals are recomputed from append-only source events:

- Invoice `amount_paid_minor` and `balance_minor` from `payment_allocations`
- Job `contract_value_minor` from the original contract plus approved change orders

## Review conflicts

These are never resolved silently:

- Posted or immutable financial documents (approved estimates, signed contracts, posted invoices, approved pay runs)
- Signature records
- Number sequence collisions
- Concurrent edits to the same financial aggregate (`estimates`, `invoices`, `change_orders`, `pay_runs`)
- Unique-constraint collisions during delta apply (`unique_collision`)
- Incompatible custom-schema changes (same `api_name`, different types)

## Soft delete

A delete with a later HLC hides the row. Later field edits stay in `change_log`. Restore is an explicit op.

## Append-only tables

Ledger postings, payments and allocations, `change_log`, and signature events merge by union on id. A duplicate id is ignored.

## Proposal decisions

The first decision accepted by the server wins. A later conflicting decision becomes a review conflict. Apply is idempotent by proposal id.

## Clock ahead

A remote HLC more than 5 minutes ahead is rejected with `clock_ahead`. The outbox stays queued. An admin can accept (audited override) or rebase and retry.
