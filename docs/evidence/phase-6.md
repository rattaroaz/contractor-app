# Phase 6 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Branch `cursor/phase-6-time-tracking-pos-job-costing-billing-18c2`. Version `0.7.0`. Proof is kept outside git in the Phase 6 proof bundle.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked` ×3 | 159 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |
| `scripts/check-deps.sh` | pass |

UI gate: compiled debug binary at `1024×768`, `1280×800`, and `1400×900`, light and dark, for Time, Equipment, Purchasing, Job Cost, Billing, plus refreshed Schedule and Subcontractors. Probe `fit_scale` 1, `overflow_count` 0, non-empty widgets. Three deterministic Job Cost runs at `1280×800` light produced identical widget counts (52). Hover and focus captures were recorded for Time and Billing.

Hand check: default ETC/EAC remaining-budget example revised `$110.00`, actual `$30.00`, committed `$20.00` → ETC `$60.00`, EAC `$110.00`. WIP worked example contract `$100,000` + COs `$10,000`, EAC `$80,000`, cost to date `$40,000` → 50% complete, earned `$55,000`, billed `$60,000`, overbilling `$5,000`.

MCP: stdio transcript in the Phase 6 proof bundle reports `app_version` `0.7.0` and schema 21. Dry-run `billing.draft_invoice` returned `rollback_confirmed`. Staging created a Review Queue row. AR aging stayed empty while the agent invoice remained unposted. Pay-rate fields were hidden from the agent.

Hours rounding: nearest 0.25 hour, documented in `docs/costing-rules.md`. Committed-cost policy and AIA-style labeling are documented in `docs/costing-rules.md` and `docs/billing-rules.md`. Official AIA G702/G703 forms are licensed and are not reproduced.

Certified payroll CSV includes WH-347 columns 6B fringe credit, 6C cash in lieu, and journeyworker/apprentice class. CA DIR eCPR XML and LCPtracker remain the optional public-works pack.

P6-G3 stays unchecked because the Phase 6 pull request is not merged. P6-G5 stays unchecked because the play-test checkpoint has not been run.

| ID | Verification | Result |
|---|---|---|
| P6-01 | migration 0018 `employees` | pass |
| P6-02 | `time_entries` | Time screen |
| P6-03 | clock order, overlap, quarter-hour rounding | command validation |
| P6-04 | `p6_t1_overtime_split_and_prevailing_wage` | pass |
| P6-05 | prevailing rates and certified CSV | Time screen |
| P6-06 | labor cost snapshot on approve | `p6_t4` |
| P6-07 | timesheet and approval tabs | screenshot |
| P6-08 | approve posts actuals; unapprove reverses | `p6_t4` |
| P6-09 | `equipment` | Equipment screen |
| P6-10 | check-in posts actuals | command |
| P6-11 | maintenance reminders | Equipment screen |
| P6-12 | purchase orders and lines | Purchasing screen |
| P6-13 | receiving logs | Purchasing screen |
| P6-14 | vendor bills | Purchasing screen |
| P6-15 | `p6_t2_three_way_match_tolerances_and_backorders` | pass |
| P6-16 | backorder list | Purchasing screen |
| P6-17 | bill attach and OCR hook fallback | Purchasing screen |
| P6-18 | expenses | Purchasing screen |
| P6-19 | `p6_t3_committed_increases_on_po_and_decreases_on_bill` | pass |
| P6-20 | POs from estimate drafts | command |
| P6-21 | append-only `job_cost_ledger` | `p6_t4` |
| P6-22 | revised budget column | migration 0020 |
| P6-23 | posting rules | commands |
| P6-24 | five-column figures | Job Cost screen |
| P6-25 | `p6_t5_etc_eac_override_and_alert_idempotent_inputs` | pass |
| P6-26 | projected margin | Job Cost screen |
| P6-27 | margin alerts | dashboard and Job Cost |
| P6-28 | five-column grid and actual postings | screenshot |
| P6-29 | cost views query on each draw | Job Cost screen |
| P6-30 | `p6_t6_wip_worked_example` | pass |
| P6-31 | profitability rollups | Job Cost screen |
| P6-32 | grouped profitability grid, CSV and XLSX export | `p6_t10` |
| P6-33 | period snapshot | Job Cost screen |
| P6-34 | invoices and lines | Billing screen |
| P6-35 | `p6_t8_partial_payments_and_status` | pass |
| P6-36 | deposit realize and milestone drafts | commands |
| P6-37 | `p6_t9_sov_total_matches_contract` | pass |
| P6-38 | progress applications | Billing screen |
| P6-39 | `p6_t7_aia_three_periods_cos_stored_and_release` | pass |
| P6-40 | percent-complete draw | Billing screen |
| P6-41 | T&M invoice | Billing screen |
| P6-42 | retainage release | Billing screen |
| P6-43 | credit memo balance guard | command |
| P6-44 | `p6_t10_invoice_pdf_and_csv_export` | AIA-style label |
| P6-45 | reminder drafts | Billing screen |
| P6-46 | cash-flow chart and table | Billing screen |
| P6-47 | AR aging columns and arrow keys | Billing screen |
| P6-48 | posted invoice immutability | command |
| P6-56 | `p6_t16_derived_totals_recompute_independent_of_order` | pass |
| P6-57 | `p6_t17_tax_treatments_retainage_exemption_and_roll_forward` | pass |
| P6-49 | MCP query tools | transcript |
| P6-50 | MCP proposal tools | transcript |
| P6-51 | agent invoice stays draft and out of AR | transcript and `p6_t12` |
| P6-52 | OCR stages bill draft | command |
| P6-53 | `p6_t14_margin_and_match_events` | pass |
| P6-54 | Review Queue preview text | Review Queue |
| P6-55 | dollar limits on `total_minor` | policy |
| M1 | `m1_gantt_bars_share_timeline_origin` | Schedule screenshot |
| M2 | payable/blocked on own line | Pay runs |
| M3 | `m3_currency_groups_thousands` | `$2,000.00` |
| P6-T1 | overtime and prevailing wage | pass |
| P6-T2 | 3-way match | pass |
| P6-T3 | committed cost | pass |
| P6-T4 | ledger sums and append-only | pass |
| P6-T5 | ETC/EAC and alerts | pass |
| P6-T6 | WIP worked example | pass |
| P6-T7 | AIA three periods | pass |
| P6-T8 | partial payments | pass |
| P6-T9 | SOV total | pass |
| P6-T10 | invoice PDF and XLSX/CSV | pass |
| P6-T11 | UI smoke screenshots | recorded |
| P6-T12 | MCP dry-run figures | transcript and tests |
| P6-T13 | agent invoice excluded from AR/WIP | pass |
| P6-T14 | match and margin events | pass |
| P6-T15 | agent denials and hidden pay rates | pass |
| P6-T16 | derived totals recompute | pass |
| P6-T17 | tax, retainage step-down, roll-forward | pass |
| P6-G1 | fmt/clippy/test | pass |
| P6-G2 | real app screenshots and probes | recorded |
| P6-G4 | agent safety and Review Queue staging | recorded |
