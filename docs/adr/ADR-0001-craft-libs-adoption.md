# ADR-0001: craft-libs adoption and Phase 0.C Kill/Fallback Gate

## Status

Accepted for Phase 0, with a UI fallback.

## Context

Phase 0 pinned `storytold/craft-libs` at `5605b6cfd6592b4dd63af113949449e71cc97851`. The Kill/Fallback Gate (P0-A09) says: if the patched `storytold/egui` breaks required third-party crates, or `craft-table` fails 60 fps on 10,000 rows or fails business-list ergonomics (P0-A04 … P0-A06), fall back to upstream `egui 0.38.x` + `eframe` + `egui_extras::TableBuilder`.

## Evidence

- Headless spikes ran through `craft-probe headless`: PDF write/read/raster, DOCX, XLSX, CSV, DXF, DWG `AC1032`, atomic write, CUPS-PDF submit, iCalendar `FREQ=WEEKLY;COUNT=4`, `craft-ai-core` request, `craft-ipc` JSON exchange, `craft-mcp-server` stdio-style JSON-RPC (`2025-06-18`, `2025-03-26`, `2024-11-05`).
- `craft-table` `CellGrid` documents spreadsheet chrome: A1-style headings default on, and a fill handle that remains part of the grid even when headings can be hidden. That fails business-list ergonomics for contractor lists (P0-A04).
- A patched-egui 0.37 window did open earlier in this run. After the gate decision, the UI probe was rebuilt on upstream `egui 0.38.1` / `eframe 0.38.1` and opened at the three requested sizes. `cargo tree -d -p egui` showed a single `egui v0.38.1`.

## Decision

**Fallback for the UI stack.** Do not adopt `craft-table` or the `storytold/egui` 0.37 fork for contractor business grids.

Stay on craft-libs for headless document, CAD, print, atomic-file, iCal, IPC, and MCP-inspection crates, behind adapter traits in `doc-engine` and `files`.

UI adapters use upstream egui 0.38.1. `ui-adapters` no longer depends on `craft-ui`, `craft-ui-shell`, or `craft-table`.

## Capability matrix

| Capability | Result |
|---|---|
| PDF write/read/raster | works via `craft-pdf` + vendored krilla/hayro |
| DOCX | works via `craft-docx` |
| XLSX/CSV | works via `craft-xlsx` / `craft-csv` |
| DXF | works via `craft-dxf` |
| DWG | works for generated `AC1032` via `craft-dwg` with in-process decode allowed for the trusted fixture |
| Atomic write | works via `craft-atomic` |
| Print | works: printer `CupsPdf`, job submitted |
| iCal | works via `craft-ical` parse/format of a weekly rule |
| craft-ipc | works on a Unix socket with token auth |
| craft-mcp-server | works, headless, protocol versions 2025-06-18, 2025-03-26, 2024-11-05 |
| craft-ai-core | request constructed; consent model inspected, not wired into agent principals |
| craft-table business grid | **fallback** — spreadsheet chrome |
| craft-automation driving the spike | not verified in this run |
| Second OS window / other monitor | not verified (one display in this environment) |
| Keyboard/IME grid editing | not verified on a craft-table editor |

## Adapter traits

- `doc-engine`: `PdfWriter`, `PdfReader`, `DocxWriter`, `SpreadsheetIo`, `CadLoader`, `PrintSpooler`
- `files`: `AtomicFileWriter`
- `ui-adapters`: `AppShell`, `BusinessGrid`, `GridModel`

## Upgrade policy

Upgrade the craft-libs SHA only in a dedicated change that re-runs headless spikes and the UI probe. Do not reintroduce the egui fork unless `craft-table` gains a business-list mode without spreadsheet chrome and the Kill/Fallback Gate is re-run.
