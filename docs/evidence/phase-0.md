# Phase 0 evidence

Toolchain: `rustc 1.95.0 (59807616e 2026-04-14)`, `cargo 1.95.0 (f2d3ce0bd 2026-03-21)`.

| ID | Verification | Result |
|---|---|---|
| P0-01 | repo, `.gitignore` covers `target/`, `*.sqlite*`, `.evidence/` | done |
| P0-02 | `rustc --version` / `cargo --version` recorded in `docs/craft-libs-pin.md` | done |
| P0-03 | workspace crates + `ca-desktop` prints `ca-desktop 0.1.0` | done |
| P0-04 | `unsafe_code = forbid` workspace lint; clippy `-D warnings` | done |
| P0-05 | `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |
| P0-06 | `.github/workflows/ci.yml` | written; not executed on GitHub in this run |
| P0-07 | `scripts/check-deps.sh` | pass; planted UI write failed the lint, clean tree passed |
| P0-08 | `git ls-remote --tags` | no `v0.1.0`; pin `5605b6cfd6592b4dd63af113949449e71cc97851` |
| P0-09 | root Cargo.toml at pin | version 0.1.0, edition 2024, rust 1.95, egui 0.37 fork |
| P0-10 | candidate crates | all 46 directories present |
| P0-11 | `docs/craft-libs-api/*.md` | 46 files from source |
| P0-12 | classification | recorded in `docs/craft-libs-pin.md` |
| P0-13 | craft deps + patches | superseded by ADR-0001; egui/winit fork patch not applied; upstream `egui 0.38.1` |
| P0-14 | `cargo tree -d -p egui` | single `egui v0.38.1` after fallback |
| P0-15 | `craft-probe ui` | window opened; screenshots `.evidence/phase-0/fallback-1.png` … `fallback-3.png` |
| P0-16 | 100,000-row craft-table benchmark | superseded by ADR-0001; craft-table rejected; benchmark not run |
| P0-17 | PDF + pdftotext | text contained `Contractor PDF` |
| P0-18 | raster PNG | `.evidence/phase-0/spike-page.png` |
| P0-19 | DOCX round trip | `cargo test -p ca-doc-engine` |
| P0-20 | XLSX/CSV round trip | same test |
| P0-21 | DXF | layers `WALLS`, 4 entities |
| P0-22 | DWG | generated `AC1032`, 4 entities, in-process decode of trusted fixture |
| P0-23 | atomic write | `ca-files` test |
| P0-24 | craft-automation | superseded by ADR-0001; UI fallback does not use craft-automation |
| P0-25 | print | `CupsPdf` listed; job `CupsPdf-2` submitted |
| P0-26 | iCal | `FREQ=WEEKLY;COUNT=4` |
| P0-A04 | business grid on egui 0.38.1 | 3 identical runs. At 1024×768, 1280×800, and 1400×900: fit-scale 1, overflow 0, Job 72, Description 224, Date 88, Amount 80, gap 8, header/cell align delta 0. Screenshots `.evidence/phase-0/ui/run1-<size>-light-idle.png` |
| P0-A05 | horizontal scrollbar and frozen column | wide grid content 1212 > viewport 1007.66; solid bar in `.evidence/phase-0/ui/wide-hscroll.png`; scrolled capture `.evidence/phase-0/ui/r2-wide-scroll.png` keeps Job ids visible |
| P0-A06 | keyboard/clipboard/IME | unit tests plus in-window exercise: arrows moved selection to row 1 col 1, TSV copy/paste restored the cell, IME commit `屋根` recorded (`ime_commits` 1). No IME daemon on this VM. OS clipboard readback via `xclip` failed (`target STRING not available`) |
| P0-A07 | second window | `craft-probe-detached` opened beside the main window; second-viewport FPS 21.67. `xrandr` shows one output, `VNC-0` 1920×1200. Cross-monitor move and Windows issue #4963 not tested |
| P0-A08 | 200 dpi raster | 1699×2200 in about 676 ms |
| P0-A09 | Kill/Fallback | fallback to egui 0.38.1; ADR-0001 |
| P0-A01 | craft-ai-core | `Request::new` for `text.generate` |
| P0-A02 | craft-ipc | Unix socket JSON exchange succeeded |
| P0-A03 | MCP SDK | `rmcp` 3.16.0 reports protocol `2026-07-28`; craft-mcp-server removed |
| P0-27 | ADR-0001 | written |
| P0-28..P0-32 | adapter traits | implemented; doc-engine tree has no egui |
| P0-33..P0-36 | domain + HLC | unit/property tests |
| P0-37..P0-47 | SQLite foundation | storage tests P0-T5..T11, T24 |
| P0-48..P0-64 | agent foundation | command tests P0-T14..T23 |
| P0-T1 | 1,000,000 UUIDv7 ids | `one_million_v7_ids_are_unique` |
| P0-T2 | Money split property | `split_property` |
| P0-T3 | HLC order + rewind | property + unit tests |
| P0-T4 | remote HLC table | `receive_table` |
| P0-T12 | adapter round trip | `p0_t12_pdf_docx_xlsx_csv_dxf_roundtrip` |
| P0-T13 | check-deps | pass |
| P0-T25 | planted write | lint failed, then clean tree passed |
| P0-T26 | clean clone `--locked` | `/tmp/ca-clean` built with `cargo build --workspace --locked`; one `egui v0.38.1` |
| P0-G1 | fmt, clippy, test, build | rustc and clippy emitted 0 code warnings; `cargo test --workspace` 56 passed, 0 failed. Cargo may still print unused workspace dependency manifest notices. |
| P0-G2 | desktop + spike screenshots | `ca-desktop 0.1.0`; spike screenshots at the three gate sizes; Section 3.7 numbers above; ADR-0001 fallback recorded |
| P0-G3 | pin, API docs, ADR, agent architecture | present |
| P0-G6 | T14..T21 | passed |
| P0-G4 | this file | written |
| P0-G5 | merged PRs + UI Guy | not done |

Proof screenshots stay outside git under `.evidence/phase-0/ui/`. Latest captures: `run1-1024x768-light-idle.png`, `run1-1280x800-light-idle.png`, `run1-1400x900-light-idle.png`, `1024x768-light-hover.png`, `1024x768-light-focus.png`, `1024x768-dark-focus.png`, `wide-hscroll.png`, `r4_wide_scroll_hover_job.png`.

Section 3.7, identical across runs 1–3:

| Size | Content rect | Fit-scale | Overflow | Columns (width) | Gap | Align delta | Horizontal scroll needed |
|---|---|---|---|---|---|---|---|
| 1024×768 | 1023.66×768.00 | 1 | 0 | Job 72, Description 224, Date 88, Amount 80 | 8 | 0 | no |
| 1280×800 | 1280.34×800.34 | 1 | 0 | same | 8 | 0 | no |
| 1400×900 | 1399.59×900.38 | 1 | 0 | same | 8 | 0 | no |
