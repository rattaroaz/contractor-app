# Phase 4 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Branch `feat/phase-4-proposals-contracts-esignatures`. Version `0.5.0`. Proof is kept outside git in the Phase 4 proof bundle.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked` ×3 | 127 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |
| `scripts/check-deps.sh` | pass |

UI gate: compiled debug binary at `1024×768`, `1280×800`, and `1400×900`, light and dark, for Documents, Templates, Proposals, Contracts, Signatures, Print, plus refreshed Estimates and Review Queue. Probe `fit_scale` 1, `overflow_count` 0, non-empty widgets. Three deterministic Proposals runs at `1280×800` light produced identical widget counts. Estimate Option totals render `Base`, `Good`, `Better`, `Best`. Review Queue shows a staged `proposal.draft_from_estimate` row with formatted totals and preview text.

PDF: itemized proposal PDF opened with `pdftotext` and contains client name, job number, line amounts, tax, and total.

MCP: stdio transcript in the Phase 4 proof bundle reports `app_version` `0.5.0` and schema 12. Dry-run `proposal.draft_from_estimate` returned `rollback_confirmed` and computed totals. Staging created a Review Queue row. `proposal.list` returned the human draft `P-0001`.

P4-G3 stays unchecked because the Phase 4 pull request is not merged. P4-G5 stays unchecked because the play-test checkpoint has not been run.

| ID | Verification | Result |
|---|---|---|
| P4-01 | migration 0010 documents tables | pass |
| P4-02 | `p4_t7_t8_t9_sign_contract_and_immutability` job folders | Plans present |
| P4-03 | Documents Add file, drop, same-name version | pass |
| P4-04 | Documents viewer text, versions, DPI | screenshot |
| P4-05 | immutable replace rejected | `p4_t7` |
| P4-06 | `crates/doc-templates` JSON model | pass |
| P4-07 | `p4_t1_merge_fields_filters_and_required` | pass |
| P4-08 | `p4_t2_conditionals_hide_unit_prices_and_internal_cost` | pass |
| P4-09 | detail level renderer and proposal screen | screenshot |
| P4-10 | PDF writer with Liberation Sans OFL | pdftotext |
| P4-11 | DOCX export path | `p4_t3` |
| P4-12 | branding settings and merge fields | Templates screen |
| P4-13 | eight seeded templates | `templates.list` |
| P4-14 | template JSON editor, branding form, print-parity check | screenshot |
| P4-15 | `client_proposals` migration 0011 | pass |
| P4-16 | proposal options copied from estimate | create path |
| P4-17 | allowances and exclusions tables | migration |
| P4-18 | `p4_t4_milestone_sum_validation` | pass |
| P4-19 | `p4_t5_proposal_snapshot_holds_after_estimate_revision` | pass |
| P4-20 | proposal editor live preview | screenshot |
| P4-21 | send snapshots immutable PDF | `p4_t7` |
| P4-22 | `p4_t6_proposal_diff_detects_line_and_price_changes` | pass |
| P4-23 | Export PDF/DOCX and Print Save as PDF | implemented |
| P4-24 | `contracts` table | migration |
| P4-25 | contract from accepted proposal | `p4_t7` |
| P4-26 | clause library and inclusions | Contracts screen |
| P4-27 | `signature_requests` | migration 0012 |
| P4-28 | `signatures` | migration 0012 |
| P4-29 | draw pad, typed name, clear/redo | screenshot |
| P4-30 | consent checkbox and version | Signatures screen |
| P4-31 | device hash of device id + install id | capture path |
| P4-32 | locked signed snapshot PDF | `p4_t7` |
| P4-33 | append-only `signature_events` | migration |
| P4-34 | in-office signing copy | Signatures screen |
| P4-35 | verify valid then tampered | `p4_t7` |
| P4-36 | job contracted and one deposit draft | `p4_t8` |
| P4-37 | print dialog, copies, page range, Save as PDF | Print screen |
| P4-38 | print queue | Print screen |
| P4-39 | MCP query tools | transcript |
| P4-40 | dry-run draft totals and rollback | transcript |
| P4-41 | render preview does not change status | command |
| P4-42 | agent send/sign denied | `p4_t12` |
| P4-43 | domain events emitted | send/sign/document |
| P4-44 | Review Queue proposal preview | screenshot |
| P4-45 | immutable writes refused | `p4_t7` |
| N1 | `p3_n1_option_totals_sorted_by_tier` | Base Good Better Best |
| P4-T1 | merge fields | pass |
| P4-T2 | conditionals | pass |
| P4-T3 | PDF/DOCX golden text | pass |
| P4-T4 | milestones | pass |
| P4-T5 | snapshot holds | pass |
| P4-T6 | diff | pass |
| P4-T7 | sign and tamper | pass |
| P4-T8 | deposit draft once | pass |
| P4-T9 | document versions | pass |
| P4-T10 | UI smoke screenshots | recorded |
| P4-T11 | MCP dry-run and stage | transcript |
| P4-T12 | agent denials | pass |
| P4-T13 | untrusted document text | pass |
| P4-G1 | fmt/clippy/test | pass |
| P4-G2 | real app screenshots and probes | recorded |
| P4-G4 | agent safety | pass |
