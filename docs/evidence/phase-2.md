# Phase 2 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Cargo 1.100.1 workspace build reported 0 manifest warnings. Branch `feat/phase-2-crm-sites-jobs`. Version `0.3.1`. Proof is kept outside git.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked` ×3 | 96 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |
| `scripts/check-deps.sh` | pass |

Search performance (`p2_t7_search_latency_sample`): 100,000 contacts, 50,000 sites, 20,000 jobs; p95 under 50 ms on this Linux VM.

UI gate: compiled debug binary at `1024×768`, `1280×800`, and `1400×900`, light and dark, for Clients, Sites, Jobs, Leads, Tasks, Duplicates, and Search. Probe `fit_scale` 1, `overflow_count` 0, non-empty widgets. Three deterministic smoke runs for Clients, Jobs, and Search. Seeded Review Queue at `1024×768` shows `company.update` untruncated. Leads Kanban columns follow `sort_order` (`New` through `Lost`), use content-sized widths with identical 8 px gaps, and show `Site Visit Scheduled` untruncated at every gate size. `--screen sites` shows the Sites table with `Camelback House` and highlights `Sites` in the left nav.

MCP: stdio transcript shows dry-run preview with `rollback_confirmed`, staged `crm.propose_account`, CRM search, jobs list, duplicate check, and global search. Human approval applied the staged account; restart kept `Approved Client`. Backup wrote a new snapshot after the Phase 2 schema. The workspace version for this handoff is `0.3.1`.

P2-G4 stays unchecked because the Phase 2 pull request is not merged.

| ID | Verification | Result |
|---|---|---|
| P2-01 | migration 0004 + `crm.propose_account` | accounts table and parent cycle check |
| P2-02 | `crm.propose_site` | sites with normalized address |
| P2-03 | `crm.propose_contact` | contacts and site_contacts |
| P2-04 | `crm.lead_source_create` | lead_sources |
| P2-05 | `p2_t1_phone_email_address_variants_match` | pass |
| P2-06 | 0004 indexes | phone, email, address, name |
| P2-07 | first-run seed | default pipeline and stages |
| P2-08 | `crm.propose_lead` | leads |
| P2-09 | `p2_t5_stage_history_and_convert` | history rows |
| P2-10 | `crm.propose_task` / stale check | tasks |
| P2-11 | `crm.appointment_create` | appointments |
| P2-12 | `crm.propose_log_communication` | communications |
| P2-13 | jobs list screenshot `J-0001` | partial unique job number |
| P2-14 | job_contacts / job_team commands | link tables |
| P2-15 | first-run seed | starter cost codes |
| P2-16 | `p2_t5_stage_history_and_convert` | won lead creates job |
| P2-17 | `p2_t4_company_scoping` + switcher hidden for one company | pass |
| P2-18 | `p2_t2_duplicates_and_merge_repoint` | duplicate matches |
| P2-19 | merge re-points contacts | pass |
| P2-20 | migration 0006 FTS5 | search_index |
| P2-21 | `p2_t6_fts_consistency` | insert/update/delete/restore |
| P2-22 | search hits for leads and jobs | indexed |
| P2-23 | Search screen screenshot | grouped results |
| P2-24 | FTS prefix query + phone fallback | pass |
| P2-25 | `search.rebuild` | maintenance command |
| P2-26 | Clients grid screenshot | content-sized columns |
| P2-27 | client detail tabs | Sites/Contacts/Leads/Jobs/Timeline/Tasks |
| P2-28 | hierarchy view | parent to jobs |
| P2-29 | Leads Kanban and table | pass |
| P2-30 | lead detail convert | pass |
| P2-31 | `crm.roi` | win rate in basis points |
| P2-32 | Tasks queues | mine/overdue/today/visits |
| P2-33 | `p2_t8_stale_check_is_idempotent` | one stale task |
| P2-34 | timeline log note | client/lead/job |
| P2-35 | Jobs list and detail | Overview and Timeline only |
| P2-36 | client form required Name | inline validation |
| P2-37 | delete undo toast | restore commands |
| P2-38 | `p2_t9_csv_import_bad_rows_do_not_corrupt` | pass |
| P2-39 | dashboard widgets query | open leads, follow-ups, jobs |
| P2-48 | `p2_t15_jobs_estimates_history_import` | numbers preserved |
| P2-40 | MCP `crm.search` / `jobs.list` | transcript |
| P2-41 | MCP dry-run and stage | transcript |
| P2-42 | MCP `crm.check_duplicates` | transcript |
| P2-43 | convert staged as `leads.propose_convert_to_job` | command registered |
| P2-44 | stale and stage events | `lead.stale` once |
| P2-45 | `crm.draft_follow_up` | draft communication |
| P2-46 | Review Queue renders proposals | seeded screenshot |
| P2-47 | Agent draft badge | pending rows flagged |
| P2-T1 | domain normalize tests | pass |
| P2-T2 | merge integration | pass |
| P2-T3 | outbox and change_log | pass |
| P2-T4 | company scoping | pass |
| P2-T5 | stage history and convert | pass |
| P2-T6 | FTS consistency | pass |
| P2-T7 | 100k/50k/20k search | pass |
| P2-T8 | stale idempotent | pass |
| P2-T9 | import bad rows | pass |
| P2-T10 | real binary Clients to Jobs to Search | screenshots |
| P2-T11 | MCP scoped queries, hidden gate_code | pass |
| P2-T12 | MCP dry-run persists nothing | transcript |
| P2-T13 | stale follow-up approval | pass |
| P2-T14 | agent merge/stage staged | pass |
| P2-T15 | jobs/estimates/history import | pass |
| P2-G1 | fmt/clippy/test | pass |
| P2-G2 | real app screenshots and search numbers | recorded |
| P2-G3 | restart persistence and backup | pass |
| P2-G5 | MCP transcript plus human approval | pass |
