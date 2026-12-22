# Phase 3 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Branch `feat/phase-3-estimating-takeoffs`. Version `0.4.1`. Proof is kept outside git in the Phase 3 proof bundle.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked` ×3 | 118 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |
| `scripts/check-deps.sh` | pass |

UI gate: compiled debug binary at `1024×768`, `1280×800`, and `1400×900`, light and dark, for Estimates, Catalog, Takeoff, plus refreshed Leads and Jobs. Probe `fit_scale` 1, `overflow_count` 0, non-empty widgets. Estimate footer controls `Hide waste`, `Export CSV`, `Import lines`, `Saved`, and `Option totals` stay inside the viewport. Review Queue warning contrast is at least 4.5:1 on light and dark. Review Queue screenshots show an agent `estimate.draft_lines` proposal with formatted totals and a `takeoff.bind_area` proposal.

MCP: stdio transcripts in `mcp/phase-3.jsonl` and `mcp/phase-3-bind.jsonl` report `app_version` `0.4.1` and schema 9. Dry-run `estimate.draft_lines` returned `rollback_confirmed` and computed totals. Staging created Review Queue rows. Human approval applied `takeoff.propose_measurement`. `takeoff.bind_area` dry-run and stage succeeded.

P3-G4 stays unchecked because the Phase 3 pull request is not merged.

| ID | Verification | Result |
|---|---|---|
| P3-01 | `crates/formula` + `docs/formula-language.md` | parser, AST, evaluator |
| P3-02 | `p3_t1_round_trip_and_units` | length × length = area |
| P3-03 | `p3_t1_functions_and_sandbox` | operators and functions |
| P3-04 | `p3_t1_errors_not_panics` | unknown variable is a cell error |
| P3-05 | long expression and depth limits | error, no panic |
| P3-06 | `[qty] * [unit_cost]` and cycle detection | pass |
| P3-07 | `evaluation_order` topological sort | pass |
| P3-08 | catalog create/search screenshot | pass |
| P3-09 | `p3_t5_pricebook_snapshot_holds` | snapshot unchanged |
| P3-10 | labor rate burdened cost | command implemented |
| P3-11 | assembly Interior repaint | expansion test |
| P3-12 | `p3_t4_assembly_expansion_cycle_and_parameter` | cycle rejected |
| P3-13 | vendors table and Catalog Vendors tab | pass |
| P3-14 | migration 0008 estimates columns | pass |
| P3-15 | estimate sections | pass |
| P3-16 | estimate lines expanded | pass |
| P3-17 | Good-Better-Best option groups | pass |
| P3-18 | estimate parameters | pass |
| P3-19 | `p3_t9_immutability_revision_and_idempotent_convert` | revision + supersede |
| P3-20 | `p3_t2_markup_margin_inverses` | pass |
| P3-21 | waste in `p3_t3_worked_example` | pass |
| P3-22 | totals order documented in `docs/schema/estimating.md` | pass |
| P3-63 | tax treatments documented against AZ DOR / A.R.S. § 42-5075 | pass |
| P3-23 | parameter change recalculates components | pass |
| P3-24 | option totals side by side | query `option_totals` |
| P3-25 | estimating grid with row numbers and indent | screenshot |
| P3-26 | keyboard handlers in estimate editor | implemented |
| P3-27 | tab-separated clipboard paste | implemented |
| P3-28 | fill down, insert, reorder hooks | implemented |
| P3-29 | formula cells show `#ERR` with tooltip | implemented |
| P3-30 | item picker and description on one line | screenshot |
| P3-31 | content-sized columns, horizontal scroll | screenshot |
| P3-32 | totals panel Cost through Margin | screenshot |
| P3-33 | undo stack capped at 100 | implemented |
| P3-34 | Saved indicator after edits | implemented |
| P3-35 | CSV import/export of estimate lines | implemented |
| P3-36 | save template / create from template | commands |
| P3-37 | virtualized visible-row window | implemented |
| P3-38 | plan documents and sheets | seed + screenshot |
| P3-39 | calibration and DXF drawing units | pass |
| P3-40 | measurements table | pass |
| P3-41 | PDF/DXF/DWG open buttons, zoom/pan, layers | screenshot |
| P3-42 | calibration tool and uncalibrated warning | implemented |
| P3-43 | linear polyline | implemented |
| P3-44 | area, holes, perimeter | `p3_t6_known_geometry` |
| P3-45 | count markers | pass |
| P3-46 | edit measurement recomputes | `p3_t8` |
| P3-47 | bind measurement to estimate line | `p3_t8` / MCP |
| P3-48 | unit conversion ft/in/m/sqft/sqm/squares | pass |
| P3-49 | unsupported format error with DXF/PDF guidance | implemented |
| P3-50 | takeoff CSV export | implemented |
| P3-51 | approve writes job_budgets | `p3_t9` |
| P3-52 | conversion_drafts material PO / sub work order | implemented |
| P3-53 | conversion idempotent | `p3_t9` |
| P3-54 | MCP query tools | transcript |
| P3-55 | draft_lines dry run totals | transcript + `p3_t12` |
| P3-56 | takeoff propose/bind | transcript |
| P3-57 | agents cannot approve | `p3_t14` |
| P3-58 | dollar limit | `p3_t14` |
| P3-59 | `estimates.propose_convert` staged | command registered |
| P3-60 | domain events emitted | estimate.created / approved / takeoff |
| P3-61 | Review Queue totals diff | screenshot |
| P3-62 | invalid formula structured error | `p3_formula_safety_structured_error` |
| P3-T1 | formula tests including fuzz | pass |
| P3-T2 | markup/margin property | pass |
| P3-T3 | worked example | pass |
| P3-T4 | assembly expansion | pass |
| P3-T5 | pricebook snapshot | pass |
| P3-T6 | geometry | pass |
| P3-T7 | PDF and DXF calibration | pass |
| P3-T8 | linked measurement updates line | pass |
| P3-T9 | immutability, revision, idempotent convert | pass |
| P3-T10 | estimate export shape | pass |
| P3-T11 | UI smoke screenshots | Estimates/Catalog/Takeoff |
| P3-T12 | dry-run totals match UI | pass |
| P3-T13 | bind proposal approval/rejection | pass |
| P3-T14 | agent cannot approve; limit | pass |
| P3-G1 | fmt/clippy/test | pass |
| P3-G2 | real app screenshots and probes | recorded |
| P3-G3 | grid virtualization and frame timing field | recorded in UI state |
| P3-G5 | MCP transcript and Review Queue screenshots | recorded |
