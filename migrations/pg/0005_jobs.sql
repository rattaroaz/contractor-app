-- Phase 2 jobs backbone, cost codes, import batches, and estimate lines for existing-data import.

CREATE TABLE jobs (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  branch_id UUID REFERENCES branches (id),
  job_number TEXT NOT NULL,
  name TEXT NOT NULL,
  account_id UUID NOT NULL REFERENCES accounts (id),
  site_id UUID REFERENCES sites (id),
  primary_contact_id UUID REFERENCES contacts (id),
  job_type TEXT NOT NULL DEFAULT 'general',
  status TEXT NOT NULL DEFAULT 'lead' CHECK (status IN ('lead', 'estimating', 'proposed', 'contracted', 'scheduled', 'in_progress', 'punch', 'complete', 'closed', 'cancelled')),
  project_manager_user_id UUID REFERENCES local_users (id),
  estimator_user_id UUID REFERENCES local_users (id),
  start_date TEXT ,
  end_date TEXT ,
  contract_value_minor BIGINT NOT NULL DEFAULT 0,
  currency TEXT NOT NULL DEFAULT 'USD',
  description TEXT ,
  custom_values JSONB NOT NULL DEFAULT '{}'::jsonb,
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

CREATE INDEX jobs_company_id ON jobs (company_id);
CREATE INDEX jobs_account_id ON jobs (account_id);
CREATE INDEX jobs_site_id ON jobs (site_id);
CREATE INDEX jobs_primary_contact_id ON jobs (primary_contact_id);
CREATE INDEX jobs_branch_id ON jobs (branch_id);
CREATE INDEX jobs_project_manager_user_id ON jobs (project_manager_user_id);
CREATE INDEX jobs_estimator_user_id ON jobs (estimator_user_id);
CREATE INDEX jobs_company_status ON jobs (company_id, status);
CREATE UNIQUE INDEX jobs_company_number_live ON jobs (company_id, job_number) WHERE deleted_at IS NULL;

CREATE TABLE job_contacts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  contact_id UUID NOT NULL REFERENCES contacts (id),
  role TEXT NOT NULL DEFAULT 'contact',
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

CREATE INDEX job_contacts_job_id ON job_contacts (job_id);
CREATE INDEX job_contacts_contact_id ON job_contacts (contact_id);
CREATE UNIQUE INDEX job_contacts_live ON job_contacts (job_id, contact_id, role) WHERE deleted_at IS NULL;

CREATE TABLE job_team (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  user_id UUID NOT NULL REFERENCES local_users (id),
  role TEXT NOT NULL DEFAULT 'member',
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

CREATE INDEX job_team_job_id ON job_team (job_id);
CREATE INDEX job_team_user_id ON job_team (user_id);
CREATE UNIQUE INDEX job_team_live ON job_team (job_id, user_id, role) WHERE deleted_at IS NULL;

CREATE TABLE cost_codes (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  code TEXT NOT NULL,
  name TEXT NOT NULL,
  parent_id UUID REFERENCES cost_codes (id),
  csi_division TEXT ,
  cost_type TEXT NOT NULL CHECK (cost_type IN ('labor', 'material', 'subcontract', 'equipment', 'other')),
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

CREATE INDEX cost_codes_company_id ON cost_codes (company_id);
CREATE INDEX cost_codes_parent_id ON cost_codes (parent_id);
CREATE UNIQUE INDEX cost_codes_company_code_live ON cost_codes (company_id, code) WHERE deleted_at IS NULL;

CREATE TABLE job_status_history (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  from_status TEXT ,
  to_status TEXT NOT NULL,
  changed_at TIMESTAMPTZ NOT NULL,
  changed_by TEXT NOT NULL,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL
);

CREATE INDEX job_status_history_job_id ON job_status_history (job_id);

CREATE OR REPLACE FUNCTION job_status_history_no_update_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'job_status_history is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER job_status_history_no_update BEFORE UPDATE ON job_status_history
FOR EACH ROW EXECUTE FUNCTION job_status_history_no_update_fn();


CREATE OR REPLACE FUNCTION job_status_history_no_delete_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'job_status_history is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER job_status_history_no_delete BEFORE DELETE ON job_status_history
FOR EACH ROW EXECUTE FUNCTION job_status_history_no_delete_fn();


CREATE TABLE estimate_lines (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  estimate_id UUID NOT NULL REFERENCES estimates (id),
  description TEXT NOT NULL,
  quantity TEXT NOT NULL DEFAULT '1',
  unit TEXT NOT NULL DEFAULT 'ea',
  unit_price_minor BIGINT NOT NULL DEFAULT 0,
  line_total_minor BIGINT NOT NULL DEFAULT 0,
  sort_order BIGINT NOT NULL DEFAULT 0,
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

CREATE INDEX estimate_lines_estimate_id ON estimate_lines (estimate_id);
CREATE INDEX estimate_lines_company_id ON estimate_lines (company_id);

CREATE TABLE import_batches (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  kind TEXT NOT NULL CHECK (kind IN ('clients', 'contacts', 'jobs', 'estimates', 'history')),
  source_name TEXT ,
  status TEXT NOT NULL CHECK (status IN ('preview', 'committed', 'rolled_back')),
  row_count BIGINT NOT NULL DEFAULT 0,
  error_count BIGINT NOT NULL DEFAULT 0,
  report_json JSONB NOT NULL DEFAULT '{}'::jsonb,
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

CREATE INDEX import_batches_company_id ON import_batches (company_id);

CREATE TABLE import_batch_rows (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  batch_id UUID NOT NULL REFERENCES import_batches (id),
  table_name TEXT NOT NULL,
  row_id TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX import_batch_rows_batch_id ON import_batch_rows (batch_id);

-- jobs.won_job_id is added after jobs exists.
-- SQLite cannot ALTER ADD CONSTRAINT easily; the column is already on leads without FK.
CREATE INDEX leads_won_job_id ON leads (won_job_id);
