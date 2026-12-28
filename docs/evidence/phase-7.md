# Phase 7 evidence

Toolchain: `rustc 1.95.0`, `cargo 1.95.0`. Branch `cursor/phase-7-maximum-customizability-engine-f148`. Version `0.8.0`. Proof is kept outside git in the Phase 7 proof bundle.

| Check | Result |
|---|---|
| `cargo fmt --all --check` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked` ×3 | 180 passed, 0 failed, identical counts |
| `cargo build --release --locked` | 0 warnings |
| Release flags | `--automation`, `--data-dir`, `--measure`, `--state`, `--scroll-x`, `--exercise-keys` exit 2 |
| `scripts/check-deps.sh` | pass |

UI gate: compiled debug binary at `1024×768`, `1280×800`, and `1400×900`, light and dark, for Custom entities, Records, Workflows, Automations, Forms, Views, Formulas, Designer, Plugins, Trade packs, Workspace, plus refreshed Time, Job Cost, and Billing. Probe `fit_scale` 1, `overflow_count` 0, non-empty widgets. Three deterministic Custom entities runs at `1280×800` light produced identical widget counts (80). Hover and focus captures were recorded for Custom entities and Trade packs. One screenshot pair was recorded for each installed trade pack navigation and workflow.

MCP: stdio transcript in the Phase 7 proof bundle reports `app_version` `0.8.0` and schema 26. After the Painting pack was installed, `schema.describe_entity` returned a JSON Schema for `paint_rooms`. Dry-run `custom.propose_record` returned `rollback_confirmed`. Staging created a Review Queue row.

Plugin runtime: sandboxed Rhai-subset host recorded in `docs/adr/ADR-0003-plugin-runtime.md`. Trade pack format is in `docs/trade-pack-format.md`.

P7-G4 stays unchecked because the Phase 7 pull request is not merged. There is no play-test gate in Phase 7.

| ID | Verification | Result |
|---|---|---|
| P7-01 | migration 0022 `meta_entities` and builtin registration | pass |
| P7-02 | `meta_fields` | pass |
| P7-03 | `p7_t1_metadata_validation_every_field_type_and_api_name` | pass |
| P7-04 | api_name rules and immutable updates | pass |
| P7-05 | `meta_schema_state` bump and `schema.changed` | pass |
| P7-06 | `custom.builtin_values` validates `custom_values` | command |
| P7-07 | `custom_records` | Records screen |
| P7-08 | `p7_t2_custom_entity_crud_lookups_and_delete_behaviors` | restrict |
| P7-09 | `p7_t4_formula_fields_and_cycles` | pass |
| P7-10 | `p7_t3_rollups_match_recompute` | pass |
| P7-11 | `custom_field_index` upsert on write | command |
| P7-12 | `meta.scan_invalid` and confirm on destructive field change | command |
| P7-13 | Custom entities designer | screenshot |
| P7-14 | Records list and form | screenshot |
| P7-15 | metadata queries on each draw | live schema |
| P7-16 | workflows, states, transitions | Workflows screen |
| P7-17 | `p7_t7_builtin_job_workflow_matches_legacy_table` | pass |
| P7-18 | `p7_t5_workflow_guards_and_approvals` | pass |
| P7-19 | automations and actions | Automations screen |
| P7-20 | AND/OR condition compiler | `condition_builder_compiles` |
| P7-21 | `automation_runs` history | History tab |
| P7-22 | cascade depth 5 and dedupe keys | `p7_t6` |
| P7-23 | `automation.tick` idempotent per day | command |
| P7-24 | approval requests pause transitions | command |
| P7-25 | `notification_outbox` drafts | command |
| P7-26 | run history and dry-run test | Automations screen |
| P7-27 | `form_layouts` | Forms screen |
| P7-28 | form editor with move up/down | Forms screen |
| P7-29 | `saved_views` | Views screen |
| P7-30 | table, kanban, gantt, calendar, pivot renderers | Views screen |
| P7-31 | role and job type on form layouts | command |
| P7-32 | named workspace layouts | Workspace screen |
| P7-33 | navigation preferences and custom entities | Workspace screen |
| P7-34 | lookup tables, `tier`, unit conversions | formula crate |
| P7-35 | parametric assembly preview | Formulas screen |
| P7-36 | versioned rate cards and snapshots | Formulas screen |
| P7-37 | formula editor with live eval and error text | Formulas screen |
| P7-38 | `formula_library` | Formulas screen |
| P7-39 | designer canvas, snap, page preview | Designer screen |
| P7-40 | block text and property controls | Designer screen |
| P7-41 | merge-field picker labels | Designer screen |
| P7-42 | conditional `show_if` on template blocks | Phase 4 model |
| P7-43 | client vs sub preview | Designer screen |
| P7-44 | template versions, duplicate, import/export, undo | command |
| P7-45 | PDF and DOCX output | `template.render_roles` |
| P7-46 | ADR-0003 Rhai-subset runtime | recorded |
| P7-47 | plugin manifest capabilities | Plugins screen |
| P7-48 | plugin host API stages writes | plugin-host |
| P7-49 | `p7_t10_plugin_sandbox_fuel_memory_and_capabilities` | pass |
| P7-50 | plugin manager UI | screenshot |
| P7-51 | plugin entry points in manifest | command |
| P7-52 | `p7_t11_webhook_signs_and_retries` | pass |
| P7-53 | `docs/schema/custom.md` REST shapes | recorded |
| P7-54 | `api_tokens` hashed model | command |
| P7-55 | `docs/trade-pack-format.md` | recorded |
| P7-56 | `installed_packs` and `pack_objects` | migration 0026 |
| P7-57 | pack install dry-run and apply | command |
| P7-58 | upgrade confirm and uninstall confirm | `p7_t12` |
| P7-59 | `pack.export` | command |
| P7-60 | Painting pack | screenshot and formulas |
| P7-61 | GC pack | screenshot and formulas |
| P7-62 | Remodel pack | screenshot and formulas |
| P7-63 | MEP pack | screenshot and formulas |
| P7-64 | Roofing pack | screenshot and formulas |
| P7-65 | pack manager UI | screenshot |
| P7-66 | first-run wizard pack choice | wizard |
| P7-67 | metadata-driven JSON Schemas | `p7_t14` |
| P7-68 | `schema.describe_workflow` | `p7_t15` |
| P7-69 | `schema.list_formulas` | query |
| P7-70 | schema tools and `contractor://schema/entities` | MCP |
| P7-71 | `p7_t17` sensitive fields omitted | pass |
| P7-72 | custom query/propose tools | transcript |
| P7-73 | `schema.version` bump and `schema.changed` | command |
| P7-74 | agent metadata commands denied | `p7_t17` |
| P7-75 | `ask_agent` emits `agent.draft_requested` | command |
| P7-76 | pack `agent_guidance` on entities | pack install |
| P7-77 | plugin writes staged through app-commands | plugin-host |
| M1 | empty AR aging shows `No open receivables` | Billing |
| M2 | `1 margin alert` and five-column ` \| ` separators | Job Cost |
| M3 | profitability `PM` label | Job Cost |
| M4 | Timesheet Employee/Hours 2-column grid | Time |
| M5 | Payments action buttons in one horizontal row | Billing |
| P7-T1 | field types, api_name, required/unique | pass |
| P7-T2 | custom CRUD, lookups, delete behaviors | pass |
| P7-T3 | rollup recompute | pass |
| P7-T4 | formula recompute and cycles | pass |
| P7-T5 | guards and approvals | pass |
| P7-T6 | automation triggers and cascade | pass |
| P7-T7 | built-in job workflow regression | pass |
| P7-T8 | saved views and pivot | pass |
| P7-T9 | designer template text matches JSON | pass |
| P7-T10 | plugin sandbox | pass |
| P7-T11 | webhook HMAC and retry | pass |
| P7-T12 | five packs install, formulas, upgrade, uninstall | pass |
| P7-T13 | UI smoke screenshots | recorded |
| P7-T14 | schema JSON Schema validator | pass |
| P7-T15 | workflow transitions labeled | pass |
| P7-T16 | pack entities discoverable then removed | pass |
| P7-T17 | hidden fields and denied metadata writes | pass |
| P7-G1 | fmt/clippy/test | pass |
| P7-G2 | real app screenshots and probes | recorded |
| P7-G3 | Phase 1–6 tests still pass | 180 passed |
| P7-G5 | agent schema discovery and staged proposal | transcript |
| P7-46 | Rhai 1.27.0 sandboxed in `ca-plugin-host`; ADR-0003; `p7_46_rhai_scripts_are_sandboxed` | pass |
