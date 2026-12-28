# Phase 5 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Branch `feat/phase-5-job-execution-gantt-crew-scheduling-subcontractor-compliance-pay-runs`. Version `0.6.0`. Proof is kept outside git in the Phase 5 proof bundle.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked` ×3 | 142 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |
| `scripts/check-deps.sh` | pass |

UI gate: compiled debug binary at `1024×768`, `1280×800`, and `1400×900`, light and dark, for Execution, Schedule, Subcontractors, Plans, plus refreshed Documents, Templates, Proposals, Print, and Review Queue. Probe `fit_scale` 1, `overflow_count` 0, non-empty widgets. Three deterministic Execution runs at `1280×800` light produced identical widget counts (42). Hover and focus captures were recorded for the new screens. Execution includes a side-by-side Budget / Change orders / Daily logs strip.

MCP: stdio transcript in the Phase 5 proof bundle reports `app_version` `0.6.0` and schema 17. `change_order.dry_run` returned contract impact from `$0.00` to `$250.00`. Dry-run `change_order.propose` persisted nothing. Staged `change_order.propose` and `schedule.propose_reschedule` were approved by a human in the Review Queue; the reschedule moved Prep from 2026-12-21 to 2026-12-22.

Weather: National Weather Service `api.weather.gov`, U.S. government public domain, checked 2026-12-20. Offline or disabled lookup falls back to manual entry.

1099: IRS Instructions for Forms 1099-MISC and 1099-NEC (Rev. December 2026) and Pub. 1099, checked 2026-12-20. Threshold `$2,000`. FIRE retired; IRIS CSV export.

Lien waivers: statutory sources for AZ, CA, FL, GA, MA, MI, MS, MO, NV, TX, UT, and WY checked 2026-12-20 and recorded in `docs/schema/subcontractors.md`.

CalDAV two-way sync is deferred to Phase 10.

P5-G3 stays unchecked because the Phase 5 pull request is not merged. There is no play-test gate in Phase 5.

| ID | Verification | Result |
|---|---|---|
| P5-01 | migration 0013 `job_phases` | pass |
| P5-02 | checklist templates and job items | Execution screen |
| P5-03 | `p5_daily_log_unique_and_weather_manual` | unique live key |
| P5-04 | weather provider query and manual fallback | pass |
| P5-05 | daily log photo attach | Execution screen |
| P5-06 | change order tables | migration 0014 |
| P5-07 | `p5_t3_change_order_approve_and_void` | contract value |
| P5-08 | change order document command | implemented |
| P5-09 | punch list | Execution screen |
| P5-10 | warranty tickets | command |
| P5-11 | RFI log | Execution screen |
| P5-12 | submittal log | Execution screen |
| P5-13 | notes and color schedule | Execution screen |
| P5-14 | closeout packet PDF | command |
| P5-15 | execution UI and side-by-side strip | screenshot |
| P5-16 | overdue labels in company dates | Execution screen |
| P5-17 | resources | Schedule screen |
| P5-18 | crews | migration 0015 |
| P5-19 | schedule tasks | Gantt |
| P5-20 | `p5_t1_cascade_fs_ss_ff_sf_and_cycle` | cycle rejected |
| P5-21 | assignments | Dispatch |
| P5-22 | calendar exceptions | engine holidays |
| P5-23 | working-day cascade and critical path | `schedule.get` |
| P5-24 | `p5_t2_conflict_cases` | pass |
| P5-25 | Gantt bars, zoom, today, milestones | Schedule screen |
| P5-26 | dispatch board | Schedule screen |
| P5-27 | monthly calendar list | Schedule screen |
| P5-28 | capacity heatmap | Schedule screen |
| P5-29 | shift notice drafts | Schedule screen |
| P5-30 | `p5_t8_ical_round_trip` | pass |
| P5-31 | baseline save and variance | Gantt |
| P5-32 | subcontractors, encrypted TIN, last-4 | `p5_t5` |
| P5-33 | rate cards | command |
| P5-34 | compliance documents | command |
| P5-35 | `p5_t4_status_as_of_date` and WO gate | pass |
| P5-36 | dashboard compliance list | Dashboard |
| P5-37 | work orders | command |
| P5-38 | `p5_t7_work_order_pdf_hides_client_price` | pass |
| P5-39 | bid packages and bids | Bids screen |
| P5-40 | bid leveling | Bids screen |
| P5-41 | statutory lien waivers | Liens screen |
| P5-63 | preliminary notices | Liens and Dashboard |
| P5-42 | retainage ledger | `p5_t5` |
| P5-43 | pay applications | command |
| P5-44 | pay runs | command |
| P5-45 | pay run builder totals and block reasons | Pay runs screen |
| P5-46 | `p5_t6` 1099 report | IRIS CSV |
| P5-47 | subcontractor directory | screenshot |
| P5-48 | annotations | `p5_t9` |
| P5-49 | plan viewer | Plans screen |
| P5-50 | pin comments | command |
| P5-51 | overlay opacity | Plans screen |
| P5-52 | photo pairs | command |
| P5-53 | annotation export | `p5_t9` |
| P5-54 | document history immutable versions | query |
| P5-55 | MCP query tools | transcript |
| P5-56 | MCP proposal tools | transcript |
| P5-57 | `p5_t11` dry-run and human approve | pass |
| P5-58 | reschedule stages notice drafts only | command |
| P5-59 | agents cannot override compliance | `p5_t14` |
| P5-60 | agents cannot release pay runs | `p5_t14` |
| P5-61 | `p5_t13` event once per window | pass |
| P5-62 | Review Queue CO and reschedule preview | screenshot |
| M1 | `m1_folders_and_templates_sorted_by_name` | pass |
| M2 | Intro width 420 and 2-column form grids | Proposals/Templates/Print |
| P5-T1 | working days, cascade, cycle | pass |
| P5-T2 | conflicts | pass |
| P5-T3 | CO approve and void | pass |
| P5-T4 | compliance status | pass |
| P5-T5 | pay run totals | pass |
| P5-T6 | 1099 totals | pass |
| P5-T7 | work order PDF | pass |
| P5-T8 | iCalendar round trip | pass |
| P5-T9 | annotations persist and export | pass |
| P5-T10 | UI smoke screenshots | recorded |
| P5-T11 | dry-run equals approval effect | pass |
| P5-T12 | reschedule preview | pass |
| P5-T13 | events | pass |
| P5-T14 | agent denials | pass |
| P5-G1 | fmt/clippy/test | pass |
| P5-G2 | real app screenshots and probes | recorded |
| P5-G4 | agent safety and Review Queue approval | recorded |
| P5-51 | compiled desktop `--screen plans` at 1280×800: Old/New revision pickers, Overlay, Side by side, opacity slider; fit_scale 1, overflow 0 | probe |
