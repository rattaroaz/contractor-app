-- Phase 6 append-only job cost ledger, alerts, and period snapshots.

ALTER TABLE job_budgets ADD COLUMN revised_budget_cost_minor BIGINT NOT NULL DEFAULT 0;
ALTER TABLE job_budgets ADD COLUMN pm_etc_override_minor BIGINT;
ALTER TABLE job_budgets ADD COLUMN etc_method TEXT NOT NULL DEFAULT 'remaining_budget';

CREATE TABLE job_cost_ledger (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  cost_code_id UUID ,
  column_kind TEXT NOT NULL CHECK (column_kind IN ('budget', 'approved_co', 'committed', 'actual', 'forecast_adjustment')),
  source_table TEXT NOT NULL,
  source_id UUID NOT NULL,
  amount_minor BIGINT NOT NULL,
  quantity TEXT ,
  posted_at TIMESTAMPTZ NOT NULL,
  reversal_of_id UUID ,
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ ,
  created_by UUID ,
  updated_by UUID ,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID 
);
CREATE INDEX job_cost_ledger_job ON job_cost_ledger (job_id, cost_code_id, column_kind);
CREATE INDEX job_cost_ledger_source ON job_cost_ledger (source_table, source_id);

CREATE OR REPLACE FUNCTION job_cost_ledger_no_update_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'job_cost_ledger is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER job_cost_ledger_no_update BEFORE UPDATE ON job_cost_ledger
FOR EACH ROW EXECUTE FUNCTION job_cost_ledger_no_update_fn();

CREATE OR REPLACE FUNCTION job_cost_ledger_no_delete_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'job_cost_ledger is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER job_cost_ledger_no_delete BEFORE DELETE ON job_cost_ledger
FOR EACH ROW EXECUTE FUNCTION job_cost_ledger_no_delete_fn();


CREATE TABLE job_alerts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  alert_kind TEXT NOT NULL,
  message TEXT NOT NULL,
  threshold_key TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'cleared')),
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ ,
  created_by UUID ,
  updated_by UUID ,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID 
);
CREATE UNIQUE INDEX job_alerts_idempotent_live ON job_alerts (company_id, job_id, alert_kind, threshold_key) WHERE deleted_at IS NULL;

CREATE TABLE job_cost_snapshots (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  period_month TEXT NOT NULL,
  payload_json JSONB NOT NULL,
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ ,
  created_by UUID ,
  updated_by UUID ,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID 
);
CREATE UNIQUE INDEX job_cost_snapshots_period_live ON job_cost_snapshots (company_id, job_id, period_month) WHERE deleted_at IS NULL;
