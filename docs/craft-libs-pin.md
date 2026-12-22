# craft-libs pin

## Toolchain

- `rustc --version`: `rustc 1.95.0 (59807616e 2026-04-14)`
- `cargo --version`: `cargo 1.95.0 (f2d3ce0bd 2026-03-21)`
- Pinned in `rust-toolchain.toml` as `1.95.0` with `rustfmt` and `clippy`.

## Pin

- Repository: `https://github.com/storytold/craft-libs`
- `git ls-remote --tags` on 2026-12-19 returned one tag only: `designcraft-dialogs-save-sheet` (`6707d4db1b48d3dcc389dc06ba575dccc31ed34c`).
- **No `v0.1.0` tag exists.**
- Default branch: `main`.
- Pinned SHA: `5605b6cfd6592b4dd63af113949449e71cc97851`
- Commit date: 2026-12-19 07:39:10 -0800
- Subject: `Merge pull request #10028 from dotCooCoo/fix/held-scope-modifier-frame`
- Reason: no release tag, so the pin is default-branch HEAD at inspection time.
- The same SHA is checked out as the `vendor/craft-libs` submodule so vendor path patches resolve.

## Root Cargo.toml at the pinned SHA

- workspace version `0.1.0`
- edition `2024`
- rust-version `1.95`
- license `MIT OR Apache-2.0`
- workspace dependency `egui = { version = "0.37", default-features = false }`
- `[patch.crates-io]` sends egui crates to `https://github.com/storytold/egui.git` rev `600b52a40c0198f45567e3768eb359182aae7675`
- patched `winit` is `https://github.com/storytold/winit.git` rev `60d49bec0ab21a0f085dd0f89587771d42fdeda4`
- vendor path patches: `krilla`, `hayro`, `hayro-interpret`, `hayro-syntax`, `hayro-jbig2`, `hayro-cmap`, `hayro-postscript`, `linesweeper`, `vello_common`, `vello_cpu`, `skrifa`, `kurbo`

Mismatch notes (not errors): earlier descriptions mentioned a `v0.1.0` tag and egui 0.36. Neither is true at this SHA. egui is 0.37 via the storytold fork.

## Patch policy after the Kill/Fallback Gate

`craft-pdf` write refuses an unpatched krilla (`CRAFT_UNWIND_POISONING`, `CRAFT_PRINT_COLOR`, `CRAFT_OPTIONAL_CONTENT`). Those vendor path patches stay in the root `Cargo.toml`.

The egui/winit fork patches are **not** mirrored after Phase 0.C. `craft-table` is a spreadsheet grid (A1 headings, fill handle) and failed business-list ergonomics. ADR-0001 records the fallback to upstream `egui 0.38.1` + `eframe 0.38.1`.

## Candidate crate classification

Headless (usable without egui): `craft-pdf`, `craft-docx`, `craft-wordmodel`, `craft-xlsx`, `craft-xls`, `craft-ods`, `craft-csv`, `craft-dxf`, `craft-dwg`, `craft-print` (default features), `craft-atomic`, `craft-ical`, `craft-ipc`, `craft-ai-core`, `craft-mcp`, `craft-mcp-server`, `craft-jsonrpc`, `craft-theme` (theme model; `ecolor` feature exists), `craft-esign`.

UI / egui-dependent: `craft-ui`, `craft-ui-shell`, `craft-table` (`ui` feature), `craft-automation` (`ui` feature), `craft-dialogs`, `craft-layers`, `craft-review` UI surfaces.

All 46 candidate directories listed in P0-10 exist at this SHA. Package names are `craft-<dir>`.

## B-01 re-verification

Appendix B facts were re-checked on 2026-12-19. HEAD moved from the roadmap's observed SHAs to `5605b6cfd6592b4dd63af113949449e71cc97851`. No `v0.1.0` tag. egui remains 0.37 in craft-libs, not 0.36.
