# MCP tools (Phase 7)

Local transports: stdio (`ca-desktop --mcp-stdio` / `contractor-app --mcp-stdio`) and a Unix socket. Every call goes through `call_with_token`. Protocol version is the `rmcp` latest version.

| Tool | Kind | readOnly | destructive | idempotent |
|---|---|---|---|---|
| `system.describe` | query | yes | no | yes |
| `schema.list_entities` | query | yes | no | yes |
| `schema.describe_entity` | query | yes | no | yes |
| `events.list` | query | yes | no | yes |
| `company.get` | query | yes | no | yes |
| `finance.totals` | query | yes | no | yes |
| `agent_proposal.list_mine` | query | yes | no | yes |
| `agent_proposal.get` | query | yes | no | yes |
| `changes.preview` | dry-run | yes | no | yes |
| `company.update` | command | no | no | no |
| `company.delete` | command | no | yes | no |
| `estimate.propose_price` | command | no | no | no |
| `invoice.propose_price` | command | no | no | no |
| `agent_proposal.approve` | command | no | no | no |
| `agent_proposal.reject` | command | no | no | no |
| `crm.search` | query | yes | no | yes |
| `crm.get_account` | query | yes | no | yes |
| `crm.get_contact` | query | yes | no | yes |
| `crm.list_leads` | query | yes | no | yes |
| `jobs.get` | query | yes | no | yes |
| `jobs.list` | query | yes | no | yes |
| `crm.timeline` | query | yes | no | yes |
| `crm.check_duplicates` | query | yes | no | yes |
| `search.global` | query | yes | no | yes |
| `crm.propose_account` | command | no | no | no |
| `crm.propose_contact` | command | no | no | no |
| `crm.propose_site` | command | no | no | no |
| `crm.propose_lead` | command | no | no | no |
| `crm.propose_stage_change` | command | no | no | no |
| `crm.propose_task` | command | no | no | no |
| `crm.propose_log_communication` | command | no | no | no |
| `jobs.propose_create` | command | no | no | no |
| `jobs.propose_status_change` | command | no | no | no |
| `crm.propose_merge` | command | no | yes | no |
| `leads.propose_convert_to_job` | command | no | no | no |
| `crm.draft_follow_up` | command | no | no | no |
| `estimates.list` | query | yes | no | yes |
| `estimates.get` | query | yes | no | yes |
| `catalog.search` | query | yes | no | yes |
| `pricebooks.get_prices` | query | yes | no | yes |
| `assemblies.get` | query | yes | no | yes |
| `takeoff.list_sheets` | query | yes | no | yes |
| `takeoff.list_measurements` | query | yes | no | yes |
| `estimate.draft_lines` | command | no | no | no |
| `estimate.propose_markup` | command | no | no | no |
| `estimate.propose_option_group` | command | no | no | no |
| `estimate.propose_revision` | command | no | no | no |
| `takeoff.propose_measurement` | command | no | no | no |
| `takeoff.bind_area` | command | no | no | no |
| `estimates.propose_convert` | command | no | no | no |
| `proposal.get` | query | yes | no | yes |
| `proposal.list` | query | yes | no | yes |
| `proposal.diff_versions` | query | yes | no | yes |
| `contracts.get` | query | yes | no | yes |
| `documents.list` | query | yes | no | yes |
| `documents.get_text` | query | yes | no | yes |
| `templates.list` | query | yes | no | yes |
| `proposal.draft_from_estimate` | command | no | no | no |
| `proposal.draft_revision` | command | no | no | no |
| `proposal.draft_text` | command | no | no | no |
| `contract.draft_from_proposal` | command | no | no | no |
| `proposal.render_preview` | command | no | no | no |
| `proposal.propose_send` | command | no | no | no |
| `proposal.propose_mark_accepted` | command | no | no | no |

Customer proposals use the `proposal.` prefix. Agent Review Queue tools keep `agent_proposal.`. Query results that carry free text set `untrusted_content: true` (G-25). `documents.get_text` always marks extracted text untrusted. Agents cannot sign, send, or mark a proposal accepted. `proposal.propose_send` and `proposal.propose_mark_accepted` only stage requests for human approval.

## Phase 5 tools

| Tool | Kind | readOnly | destructive | idempotent |
|---|---|---|---|---|
| `jobs.get_execution_status` | query | yes | no | yes |
| `daily_logs.list` | query | yes | no | yes |
| `change_orders.list` | query | yes | no | yes |
| `schedule.get` | query | yes | no | yes |
| `schedule.list_conflicts` | query | yes | no | yes |
| `subs.list` | query | yes | no | yes |
| `subs.get_compliance` | query | yes | no | yes |
| `work_orders.list` | query | yes | no | yes |
| `bids.compare` | query | yes | no | yes |
| `pay_runs.get` | query | yes | no | yes |
| `change_order.dry_run` | query | yes | no | yes |
| `daily_log.draft` | command | no | no | no |
| `punch_item.propose` | command | no | no | no |
| `rfi.draft` | command | no | no | no |
| `change_order.propose` | command | no | no | no |
| `schedule.propose_reschedule` | command | no | no | no |
| `schedule.propose_assignment` | command | no | no | no |
| `work_order.draft` | command | no | no | no |
| `sub.propose_compliance_update` | command | no | no | no |
| `pay_run.draft` | command | no | no | no |

Agents cannot approve change orders, override compliance gates, release pay runs, or send shift notices. `change_order.dry_run` is preview-only. TIN values are masked to last-4.

Phase 6 query tools: `time.list_entries`, `time.summary_by_job`, `po.list`, `po.get`, `receiving.list`, `bills.list`, `job_cost.get_five_column`, `job_cost.get_wip`, `billing.list_invoices`, `billing.get_sov`, `billing.ar_aging`, `billing.cash_flow_forecast`. Pay-rate fields stay hidden unless the agent has explicit `pay` permission.

Phase 6 proposal tools with `dry_run`: `time.propose_entries`, `po.draft`, `po.match_receipt`, `bill.draft`, `job_cost.propose_forecast_adjustment`, `billing.draft_invoice`, `billing.draft_progress_application`, `billing.draft_credit_memo`. Agents cannot approve timesheets, bills, matches, forecast overrides, invoices, or payments. Agent-drafted invoices stay draft and are excluded from AR and WIP billed totals until a human posts them.

Phase 7 schema and custom-record tools: `schema.list_entities`, `schema.describe_entity`, `schema.describe_workflow`, `schema.list_formulas`, `schema.describe_formula`, `schema.version`, `schema.validate_record`, `custom.query_records`, `custom.get_record`, `custom.propose_record`, `custom.propose_update`, `custom.propose_transition`. Metadata changes, pack install, and plugin management are denied to agents. Sensitive fields are omitted from published schemas.

Phase 10 tools: `accounting.list_conflicts`, `accounting.propose_conflict_resolution`, `comms.draft_email`, `comms.draft_sms`, `comms.list_unfiled`, `comms.propose_file_to_job`, `billing.propose_payment_reminder`. Agents cannot send email or SMS, post accounting entries, or create payment links. Inbound message bodies are untrusted.
