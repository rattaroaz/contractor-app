-- Phase 6 append-only job cost ledger, alerts, and period snapshots.

ALTER TABLE job_budgets ADD COLUMN revised_budget_cost_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE job_budgets ADD COLUMN pm_etc_override_minor INTEGER;
ALTER TABLE job_budgets ADD COLUMN etc_method TEXT NOT NULL DEFAULT 'remaining_budget';

CREATE TABLE job_cost_ledger (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    cost_code_id TEXT,
    column_kind TEXT NOT NULL CHECK (column_kind IN ('budget', 'approved_co', 'committed', 'actual', 'forecast_adjustment')),
    source_table TEXT NOT NULL,
    source_id TEXT NOT NULL,
    amount_minor INTEGER NOT NULL,
    quantity TEXT,
    posted_at TEXT NOT NULL,
    reversal_of_id TEXT,
    device_id TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    row_version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    created_by TEXT,
    updated_by TEXT,
    actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
    actor_id TEXT NOT NULL,
    approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
    proposal_id TEXT
);
CREATE INDEX job_cost_ledger_job ON job_cost_ledger (job_id, cost_code_id, column_kind);
CREATE INDEX job_cost_ledger_source ON job_cost_ledger (source_table, source_id);

CREATE TRIGGER job_cost_ledger_no_update BEFORE UPDATE ON job_cost_ledger
BEGIN
    SELECT RAISE(ABORT, 'job_cost_ledger is append-only');
END;
CREATE TRIGGER job_cost_ledger_no_delete BEFORE DELETE ON job_cost_ledger
BEGIN
    SELECT RAISE(ABORT, 'job_cost_ledger is append-only');
END;

CREATE TABLE job_alerts (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    alert_kind TEXT NOT NULL,
    message TEXT NOT NULL,
    threshold_key TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'cleared')),
    device_id TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    row_version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    created_by TEXT,
    updated_by TEXT,
    actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
    actor_id TEXT NOT NULL,
    approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
    proposal_id TEXT
);
CREATE UNIQUE INDEX job_alerts_idempotent_live ON job_alerts (company_id, job_id, alert_kind, threshold_key) WHERE deleted_at IS NULL;

CREATE TABLE job_cost_snapshots (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    period_month TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    device_id TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    row_version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    created_by TEXT,
    updated_by TEXT,
    actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
    actor_id TEXT NOT NULL,
    approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
    proposal_id TEXT
);
CREATE UNIQUE INDEX job_cost_snapshots_period_live ON job_cost_snapshots (company_id, job_id, period_month) WHERE deleted_at IS NULL;
