# Phase 8 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Branch `cursor/phase-8-optional-central-server-86e4`. Version `0.9.0`. Proof is kept outside git in the Phase 8 proof bundle.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked` ×3 | 197 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |
| `scripts/check-deps.sh` | pass |

UI gate: compiled debug binary at `1024×768`, `1280×800`, and `1400×900`, light and dark, for Users & Roles, Audit, plus refreshed Workflows, Automations, Views, and Formulas. Probe `fit_scale` 1, `overflow_count` 0, non-empty widgets. Workflows Active column shows `Yes`. Views opens on Table. Formulas opens on Editor with Expression and Wall sq ft in a 2-column grid. Automations opens on Rules.

Server: compiled `ca-server` answered `/healthz`, `/readyz`, and `/version` on the SQLite backend and on the PostgreSQL backend. SQLite schema version 27. PostgreSQL schema version 28. MCP Streamable HTTP `tools/list` returned the same 116 tools as desktop stdio. Desktop stdio `system.describe` reported `app_version` `0.9.0`.

Litestream was not installed on this VM. The example config and restore notes are in `deploy/litestream.yml` and `docs/server-operations.md`. Litestream is asynchronous DR with non-zero RPO, not HA failover.

PostgreSQL tests ran against a local PostgreSQL 16 instance. When `CA_PG_URL` is unset, those tests skip with an explicit message. CI provides a PostgreSQL service.

P8-G4 stays unchecked because the Phase 8 pull request is not merged. There is no play-test gate in Phase 8.

Items left unchecked are listed in the pull request Uncertainties section: backend-neutral command services, SQLite server read pool, table-owner RLS tests, full cross-backend checksum equality, webhook/automation workers, and the full agent MCP contract on both backends.

| ID | Verification | Result |
|---|---|---|
| P8-01 | `ca-server` axum binary | pass |
| P8-02 | TOML/env/CLI precedence in `docs/server-operations.md` | recorded |
| P8-03 | tracing request logs | recorded |
| P8-04 | `/healthz` `/readyz` `/version` | pass |
| P8-06 | non-loopback plain HTTP exits non-zero | `p8_plain_http_rejected_off_loopback` |
| P8-07 | `scripts/check-deps.sh` | pass |
| P8-10 | SQLite and PostgreSQL store tests | pass |
| P8-12 | mock NFS refusal | `p8_t8` |
| P8-13 | second instance lock | `p8_t8` |
| P8-16 | `crates/storage-pg` sqlx pool | pass |
| P8-17 | PostgreSQL migrations apply | schema 28 |
| P8-19 | RLS empty company setting yields no rows | `p8_t2` |
| P8-22 | SQLite company isolation | `p8_t3` |
| P8-25 | Argon2id hash/verify | `p8_t4` |
| P8-30 | bootstrap CLI | pass |
| P8-33 | system roles seeded | `p8_t5` |
| P8-38 | Users & Roles screen | screenshot |
| P8-42 | Audit screen | screenshot |
| P8-55 | `docs/server-operations.md` | recorded |
| M1 | per-screen tab fields | screenshots |
| M2 | Workflows Active `Yes` | probe |
| M3 | Formula editor 2-column grid | probe |
| P8-G1 | fmt/clippy/test | 197 passed |
| P8-G2 | SQLite and PostgreSQL health | recorded |
| P8-G3 | desktop standalone launch | pass |
| P8-11 | compiled `ca-server` SQLite `/readyz` used the read pool; schema 31; WAL/FULL pragmas applied on open | pass |
