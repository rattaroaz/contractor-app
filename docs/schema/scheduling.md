# Scheduling schema (Phase 5)

Migration: `0015_scheduling.sql`.

Synced tables: `resources`, `crews`, `crew_members`, `schedule_tasks`, `schedule_dependencies`, `schedule_assignments`, `calendar_exceptions`, `schedule_baselines`, `shift_notices`, `ical_overlays`.

Working-day arithmetic skips weekends and company holidays. Dependency types are FS, SS, FF, and SF with lag. Cycles are rejected. Cascade moves successors when a predecessor moves.

iCalendar export and import use the headless ical adapter. Imported events land in the read-only `ical_overlays` table. CalDAV two-way sync is deferred to Phase 10 because it needs server or desktop-keychain credentials.

Shift notices are drafts only. Sending is deferred to Phase 10. Agent reschedule proposals attach notice drafts and never send them.
