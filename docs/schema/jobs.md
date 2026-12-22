# Jobs schema (Phase 2)

Migration: `0005_jobs.sql`.

Synced tables: `jobs`, `job_contacts`, `job_team`, `cost_codes`, `estimate_lines`, `import_batches`.

`jobs.job_number` is unique per company among live rows (`jobs_company_number_live WHERE deleted_at IS NULL`).

Status transitions use the built-in table in `ca-core-domain::job_transition_allowed` until Phase 7 state machines.

`job_status_history` and `lead_stage_history` are append-only.

Import batches record created row ids so a batch can be rolled back by soft-delete.
