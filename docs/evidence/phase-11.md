# Phase 11 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Branch `cursor/phase-11-production-release-d5be`. Version `1.0.0`. Proof is kept outside git in the Phase 11 proof bundle.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `scripts/check-deps.sh` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo build --workspace --all-targets --locked` | 0 code warnings, 0 manifest unused-dep warnings |
| `cargo test --workspace --locked` ×3 | 262 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |
| `cargo deny check` | pass after documenting CDLA-Permissive-2.0 and RUSTSEC-2026-0386 |

UI gate: compiled debug binary at `1024×768`, `1280×800`, and `1400×900`, light and dark, for Integrations, Mapping, Queue, Conflicts, Communications All, Settings, Security, Updates, and Licenses. Probe `fit_scale` 1, `overflow_count` 0, non-empty widgets. Three Integrations runs produced identical measurements. Mapping and All tabs highlight on first open. Settings uses a 2-column grid. Security shows `Yes`/`No`.

Linux packaging: `contractor-app_1.0.0_amd64.deb` extracted and launched to the first-run wizard. Data was created under an isolated home. `ca-server` 1.0.0 from the release tarball bootstrapped SQLite and served `/healthz` and `/version`.

Upgrade fixture: Phase 10 desktop 0.11.0 wrote `fixtures/upgrade/phase-10-0.11.0/contractor.sqlite` with company data, CRM rows, an estimate, a document, an integration connection, and the Painting pack. Phase 11 opened it and kept those rows.

Windows and macOS installers were not built or launched in this environment. Those targets stay unverified. PostgreSQL server artifacts were not run because `CA_PG_URL` was unset. The 24–72 hour soak tests were not run. No GitHub Release was published.

P11-G2 stays unchecked because Windows and macOS installs were not verified. P11-G3 stays unchecked because the PostgreSQL backend was not run from release artifacts. P11-G4 stays unchecked because the 24–72 hour soak tests were not run. P11-G5 stays unchecked because no release was published. P11-G6 stays unchecked because the Phase 11 pull request is not merged.

| ID | Verification | Result |
|---|---|---|
| P11-01 | version 1.0.0, icon, MIT/Apache notices | recorded |
| P11-04 | Linux deb, desktop entry, tarball | pass |
| P11-05 | Windows signing marked unsigned | recorded |
| P11-06 | server tarball, systemd unit, Dockerfile | pass |
| P11-08 | desktop MIME associations | recorded |
| P11-09 | `p11_09_newer_schema_is_refused` | pass |
| P11-10 | `p11_t1_upgrade_fixture_from_prior_writer` | pass |
| P11-11 | Updates screen, check off by default | screenshot |
| P11-12 | `docs/protocol-compatibility.md` | recorded |
| P11-13 | `docs/threat-model.md` | recorded |
| P11-14 | `p11_14_blob_encryption_round_trip` | pass |
| P11-15 | Security secret scan | screenshot |
| P11-16 | `cargo deny check` | pass |
| P11-17 | `p11_17_security_headers_and_version` | pass |
| P11-19 | `p11_t2_fuzz_parsers_do_not_panic` | pass |
| P11-20 | `p11_20_audit_retention_query` | pass |
| P11-21 | `docs/privacy.md` | recorded |
| P11-22 | `docs/scale-targets.md` | recorded |
| P11-28 | `p11_t3_chaos_kill_during_write_and_corrupt_blob` | pass |
| P11-30 | crash scrub test | pass |
| P11-31 | `docs/user-guide/README.md` | recorded |
| P11-32 | `docs/admin-guide/README.md` | recorded |
| P11-33 | `SECURITY.md` | recorded |
| P11-34 | `docs/release-checklist.md` | recorded |
| P11-37 | release left unpublished | recorded |
| P11-38 | agent threats in threat model | recorded |
| P11-39 | crash scrub hides tokens | pass |
| P11-40 | `p11_t7_agent_permission_boundary_suite` | pass |
| P11-41 | `p11_t8_agent_safety_suite` | pass |
| P11-42 | `p11_t9_mcp_fuzz_no_panics` | pass |
| P11-45 | admin guide agent section | recorded |
| P11-46 | `p11_46_mcp_stdio_still_supported` | pass |
| P11-47 | release checklist agent suites | recorded |
| P11-T1 | prior-writer fixture | pass |
| P11-T2 | fuzz budget | pass |
| P11-T3 | chaos test | pass |
| P11-T4 | search baseline | pass |
| P11-T5 | Linux extract and launch | screenshot |
| P11-T7 | release `phase11` suite | pass |
| P11-T8 | release `phase11` suite | pass |
| P11-T9 | release MCP fuzz | pass |
| M1 | unused `chrono` removed from `ca-integrations` | build |
| M2 | `integration-mapping`, `integration-queue`, `inbox-all` probes | screenshot |
| P11-G1 | fmt/clippy/test | 262 passed |
| P11-G7 | release T7–T9 | pass |
