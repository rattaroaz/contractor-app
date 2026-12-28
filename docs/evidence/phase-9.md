# Phase 9 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Branch `cursor/phase-9-offline-sync-0dde`. Version `0.10.0`. Proof is kept outside git in the Phase 9 proof bundle.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `scripts/check-deps.sh` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked` ×3 | 218 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |

UI gate: compiled debug binary at `1024×768`, `1280×800`, and `1400×900`, light and dark, for Audit, Audit Field changes, Server Connection, Migrate, Conflicts, Users & Roles, and Settings. Probe `fit_scale` 1, `overflow_count` 0, non-empty widgets. Audit Field changes shows `Old -> New` with ASCII arrows. Events opens selected. Server Connection uses a 2-column grid.

Sync: custom HLC engine recorded in `docs/adr/ADR-0005-sync-engine.md`. Protocol in `docs/sync-protocol.md`. Conflict policy in `docs/conflict-policy.md`. SQLite schema 28. PostgreSQL schema 29. Simulation ran 2000 seeds with zero divergence.

PostgreSQL tests ran against a local PostgreSQL 16 instance with `CA_PG_URL` as the migrator and `CA_PG_APP_URL` as `ca_app`.

P9-G2 stays unchecked because the two-desktop P9-T13 scenario was not run end to end. P9-G4 stays unchecked because the Phase 9 pull request is not merged. P9-G5 stays unchecked because P9-T14 and P9-T15 are not fully verified.

| ID | Verification | Result |
|---|---|---|
| P9-49 | ADR-0005 custom engine | recorded |
| P9-01 | `docs/sync-protocol.md` | recorded |
| P9-T1 | LWW commutative/associative/idempotent | pass |
| P9-T2 | 2000 seeds, zero divergence | pass |
| P9-T3 | `p9_t3_push_is_idempotent` | pass |
| P9-T8 | `p9_t8_blob_hash_round_trip` | pass |
| P9-T17 | `p9_t17_child_before_parent_parks_then_applies` | pass |
| P9-T18 | `p9_t18_unique_collision_records_conflict_and_continues` | pass |
| P9-T22 | `p9_t22_outbox_compaction_leaves_payloads_untouched` | pass |
| M1 | Audit `Old -> New` | screenshot |
| M2 | Export CSV handler | wired |
| M3 | filtered counts and `ScrollArea::both()` | screenshot |
| M4 | Audit `selected_row` on 0 events | screenshot |
| M5 | unused `tower`, `tower-http`, `serde_json`, `chrono` removed | clippy |
| M6 | Phase 8 evidence SQLite 27 / PostgreSQL 28 | recorded |
| P9-G1 | fmt/clippy/test | 218 passed |
| P9-G3 | 2000 seeds | pass |
| P9-12 | resumable `Content-Range` upload of `hello-blob-resume` completed and GET returned the original bytes | pass |
| G-27 | denied agent calls store `duration_ms`, `args_hash`, and `request_id` | `empty_and_deny_scopes_block_agent_commands` |
| G-29 | `g29_standalone_outbox_retention_archives_then_prunes` restores the append-only trigger | pass |
