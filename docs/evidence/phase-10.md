# Phase 10 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Branch `cursor/phase-10-integrations-portals-d027`. Version `0.11.0`. Proof is kept outside git in the Phase 10 proof bundle.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `scripts/check-deps.sh` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo build --workspace --all-targets --locked` | 0 code warnings, 0 manifest unused-dep warnings |
| `cargo test --workspace --locked` ×3 | 241 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |

UI gate: compiled debug binary at `1024×768`, `1280×800`, and `1400×900`, light and dark, for Integrations, Integration Conflicts, Portals, Communications, and Audit Field changes. Probe `fit_scale` 1, `overflow_count` 0, non-empty widgets. Three Integrations runs produced identical measurements. Audit Field changes shows `Old -> New` with ASCII arrows and a fully visible `Selected row 1` at `1024×768`. Integrations uses a 2-column grid. Portals shows `Yes`/`No`.

Portals: compiled `ca-server` served `/portal/crew`, `/portal/client`, and `/portal/sub`. Phone `390×844` and desktop `1280×800` screenshots are in the proof bundle. CSRF POST without a token returned 403.

SQLite schema 30. PostgreSQL schema 31. PostgreSQL tests skip when `CA_PG_URL` is unset.

Live QuickBooks Online / Xero sandbox checks were not run because sandbox credentials were not provided. QuickBooks Desktop remains optional/deferred.

P10-G4 stays unchecked because the Phase 10 pull request is not merged.

| ID | Verification | Result |
|---|---|---|
| P10-01 | provider traits in `ca-integrations` | recorded |
| P10-02 | `p10_t4_connect_hides_credentials` | pass |
| P10-03 | `integration_connections` migration | recorded |
| P10-04 | `integration_queue` unique idempotency key | recorded |
| P10-05 | `external_links` | recorded |
| P10-06 | backoff, retry-after, dead-letter helpers | pass |
| P10-07 | `p10_t2_conflict_detect_and_resolve` | pass |
| P10-08 | OAuth URLs and docs checked 2026-12-20 | recorded |
| P10-09 | `accounting.import_catalog` and mapping UI | screenshot |
| P10-10 | QBO retainage lines and Xero tracking mapping | `p10_t3` |
| P10-11 | `p10_t1_queue_retry_after_timeout_is_idempotent` | pass |
| P10-12 | CDC/webhook/batch docs and 35 s timeout | recorded |
| P10-13 | `accounting.void` enqueue | implemented |
| P10-14 | `accounting.reconciliation` | implemented |
| P10-56 | Xero Accounting API tracking categories | recorded |
| P10-17 | mock payment links | pass |
| P10-18 | `p10_t5_webhook_duplicate_and_partial_payment` | pass |
| P10-19 | payment links on client portal | screenshot |
| P10-20 | refund restores invoice balance | implemented |
| P10-21 | craft-jmap/mime inspected; mock email adapter | recorded |
| P10-22 | `p10_t6_filing_and_opt_out` | pass |
| P10-23 | SMS mock adapter and inbound ingest | implemented |
| P10-24 | `comms.timeline` | implemented |
| P10-25 | notification templates seeded | implemented |
| P10-26 | `comms.send_outbox` | pass |
| P10-27 | craft-dav inspected; `calendar.sync` | implemented |
| P10-28 | ADR-0006 | recorded |
| P10-29 | `portal_users` | recorded |
| P10-30 | `p10_t7_magic_link_single_use_and_crew_pricing` | pass |
| P10-31 | crew pricing hidden; sub prices masked | pass |
| P10-32 | manifest and service worker | screenshot |
| P10-33 | labels, headings, keyboard-sized controls | screenshot |
| P10-34 | CSRF, CSP, secure cookie | server test |
| P10-35 | crew portal assignments | screenshot |
| P10-36 | `portal.clock` | pass |
| P10-37 | crew daily log form | screenshot |
| P10-38 | crew portal shell | screenshot |
| P10-39 | client approve control | screenshot |
| P10-40 | `p10_t8_portal_sign_produces_verifiable_snapshot` | pass |
| P10-41 | `portal.submit_selection` | implemented |
| P10-42 | client invoices and payment links | screenshot |
| P10-43 | sub work orders with masked prices | screenshot |
| P10-44 | `portal.upload_coi` | implemented |
| P10-45 | sub pay application form | screenshot |
| P10-46 | Integrations screen | screenshot |
| P10-47 | Portals screen | screenshot |
| P10-48 | Communications inbox | screenshot |
| P10-49 | MCP tools registered | recorded |
| P10-50 | `p10_t12_agent_cannot_send_or_post` | pass |
| P10-51 | conflict diff uses the same `->` labels | pass |
| P10-52 | `p10_t13_injection_does_not_send` | pass |
| P10-53 | `portal.time_submitted` domain event | pass |
| P10-54 | `integration.conflict` domain event | implemented |
| P10-55 | `comms.review_queue` grouped by recipient | implemented |
| P10-T1 | timeout after accept, one external link | pass |
| P10-T2 | conflict resolve once | pass |
| P10-T3 | recorded QBO/Xero fixtures | pass |
| P10-T4 | ciphertext hides secret | pass |
| P10-T5 | Stripe signature, duplicate, partial pay | pass |
| P10-T6 | filing, unmatched, opt-out | pass |
| P10-T7 | magic link single-use, CSRF, crew pricing | pass |
| P10-T8 | portal sign verifies on desktop query | pass |
| P10-T9 | portal clock emits syncable event | pass |
| P10-T11 | desktop and portal screenshots | screenshot |
| P10-T12 | agent send/post/link denied | pass |
| P10-T13 | injection fixture sends nothing | pass |
| P10-T14 | reminder sent once | pass |
| M1 | Phase 9 evidence uses generic proof text | recorded |
| M2 | unused Cargo deps removed | build |
| M3 | Audit Field changes snapped to 28 px rows | screenshot |
| P10-G1 | fmt/clippy/test | 241 passed |
| P10-G2 | desktop and portal screenshots | pass |
| P10-G3 | live sandbox blocked on credentials | recorded |
| P10-G5 | P10-T12 through P10-T14 | pass |
