# Agent architecture

## Call path

```text
Desktop UI ─┐
MCP agent  ─┼─► app-commands CommandBus / QueryBus ─► SqliteUnitOfWork ─► SQLite
(future API)┘         │
                      ├─ dry_run: simulate, preview, rollback
                      ├─ agent + approval policy: stage agent_proposals
                      └─ domain_events in the same transaction
```

`agent-mcp` is transport-independent in Phase 0. It registers `<domain>.<verb>` tools, JSON Schemas, and MCP annotations, then dispatches to `app-commands`. Customer proposal tools use `proposal.*`. Agent review tools use `agent_proposal.*`.

## Actor model

Every command and query receives `ActorContext { actor_type, actor_id, company_id, device_id, scopes, limits, dry_run, idempotency_key, request_id }`.

- `human` writes apply directly.
- `agent` queries are allowed within scopes. Money, delete, permission, and outbound-message commands are staged.
- Agents cannot approve, reject, or change their own scopes or limits.

## Approval policy

| Command class | Human | Agent |
|---|---|---|
| Query within scope | direct | direct |
| Company create/update | direct | requires approval |
| Estimate/invoice price edit | direct | requires approval (`risk_class = money`) |
| Delete | direct | requires approval (`destructive`) |
| `proposal.approve` / reject | human only | denied |
| Agent scope/limit changes | human only | denied |

Pending agent edits stay in `agent_proposals`. Staging does not change the target row's `approval_status`. Financial totals sum only `approval_status = 'approved'` and `deleted_at IS NULL`.

## Proposal lifecycle

```text
pending_approval ─► applied     (human approve, base HLC + content hash still match)
                 ├► rejected    (human reject)
                 └► superseded  (any row in base_versions_json changed)
```

Approval compares stored `hlc_ts` and content hash for every row the proposal read or wrote, not local `row_version`.

## Threat notes

Text from documents, email, notes, and portal input is untrusted data (G-25). Tool results that carry such text must mark it untrusted. A staged proposal shows the human the exact resulting change before apply. Agent tokens are stored only as SHA-256 hashes and compared in constant time.
