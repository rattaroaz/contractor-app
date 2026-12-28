# Blockers and fallbacks

- P0-01 asked for branch `phase-0-foundation`. This run uses `cursor/phase-0-ui-spikes-2f03`.
- craft-libs has no `v0.1.0` tag. Pin is default-branch HEAD `5605b6cfd6592b4dd63af113949449e71cc97851`.
- P0-A09 Kill/Fallback Gate: `craft-table` failed business-list ergonomics. UI fallback to upstream egui 0.38.1 is recorded in ADR-0001.
- P0-13, P0-16, and P0-24 are superseded by ADR-0001 and left unchecked.
- P0-A06: in-window navigation, tab-separated copy/paste, and IME commit were exercised. This VM has no IME daemon, and OS clipboard readback with `xclip` failed.
- P0-A07: a second window opened on the only monitor (`VNC-0` 1920×1200). The cross-monitor move and Windows issue #4963 were not tested.
- P0-06: CI workflow is written and has not been executed on GitHub in this environment.
- P0-30, P0-31, and P0-53 were completed in Phase 1.
- See `docs/blockers.md` for Phase 1 deferrals (backup encryption, craft-ipc MCP fallback, single-monitor VM).
- P0-G5 is open until the Phase 0 pull request is reviewed and merged.
- Remaining open items after the 2026-12-27 pass: process/PR merge gates, UI measurement gates U-01..U-15, play-tests, live QBO/Xero sandbox credentials, PostgreSQL (`CA_PG_URL` unset), Windows installer (NSIS install was cancelled), macOS packaging, 24–72h soak tests, and unpublished release gates.
- G-13 and P9-51 have purge and watermark code plus `g13_purge_requires_device_ack_then_sets_watermark`, but a returning-device re-snapshot was not run end to end.
- G-21 still needs an observed auto-send grant path; agents remain blocked from send without that scope.
- P8-23/P8-T10 need PostgreSQL. P11-02 needs a successful NSIS (or equivalent) installer build.
