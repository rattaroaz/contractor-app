# Job execution schema (Phase 5)

Migration: `0013_execution.sql`, `0014_change_orders.sql`.

Synced tables: `job_phases`, `checklist_templates`, `checklist_template_items`, `job_checklist_items`, `daily_logs`, `daily_log_photos`, `punch_items`, `warranty_tickets`, `rfis`, `submittals`, `job_notes`, `color_schedules`, `change_orders`, `change_order_lines`.

`daily_logs (job_id, log_date, author_user_id)` is unique among live rows (G-30).

Weather lookup uses the National Weather Service (`api.weather.gov`). Terms: U.S. government work, public domain, checked 2026-12-20. Offline or disabled providers fall back to manual entry and never block saving a log.

Approving a client change order revises job contract value, budget, optional schedule shift, and payment milestones. Internal change orders change budget only. Voiding an approved change order reverses those effects.
