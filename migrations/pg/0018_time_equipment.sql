-- Phase 6 time tracking, overtime, prevailing wage, and equipment.

ALTER TABLE jobs ADD COLUMN is_prevailing_wage BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE jobs ADD COLUMN tax_treatment TEXT NOT NULL DEFAULT 'separated_materials_taxed';
ALTER TABLE jobs ADD COLUMN tax_on_gross BOOLEAN NOT NULL DEFAULT TRUE;
ALTER TABLE jobs ADD COLUMN retainage_pct TEXT NOT NULL DEFAULT '0.10';
ALTER TABLE jobs ADD COLUMN pm_percent_complete_bp BIGINT;

CREATE TABLE employees (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  local_user_id UUID ,
  name TEXT NOT NULL,
  trade TEXT NOT NULL DEFAULT '',
  pay_type TEXT NOT NULL DEFAULT 'hourly' CHECK (pay_type IN ('hourly', 'salary')),
  base_rate_minor BIGINT NOT NULL DEFAULT 0,
  burden_pct TEXT NOT NULL DEFAULT '0.25',
  is_active BOOLEAN NOT NULL DEFAULT TRUE ,
  billable_rate_minor BIGINT NOT NULL DEFAULT 0,
  worker_class TEXT NOT NULL DEFAULT 'J' CHECK (worker_class IN ('J', 'RA')),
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
CREATE INDEX employees_company_id ON employees (company_id);
CREATE UNIQUE INDEX employees_company_name_live ON employees (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE overtime_rules (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  daily_ot_after_hours TEXT ,
  weekly_ot_after_hours TEXT ,
  ot_multiplier TEXT NOT NULL DEFAULT '1.5',
  double_time_after_hours TEXT ,
  dt_multiplier TEXT ,
  seventh_day_rule BOOLEAN NOT NULL DEFAULT FALSE ,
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
CREATE UNIQUE INDEX overtime_rules_company_live ON overtime_rules (company_id) WHERE deleted_at IS NULL;

CREATE TABLE prevailing_wage_rates (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  jurisdiction TEXT NOT NULL,
  trade_classification TEXT NOT NULL,
  base_rate_minor BIGINT NOT NULL,
  fringe_rate_minor BIGINT NOT NULL DEFAULT 0,
  effective_from TEXT NOT NULL,
  effective_to TEXT ,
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
CREATE INDEX prevailing_wage_rates_company_id ON prevailing_wage_rates (company_id);

CREATE TABLE time_entries (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  employee_id UUID NOT NULL REFERENCES employees (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  cost_code_id UUID ,
  phase_id UUID ,
  work_date TEXT NOT NULL,
  clock_in_at TIMESTAMPTZ ,
  clock_out_at TIMESTAMPTZ ,
  break_minutes BIGINT NOT NULL DEFAULT 0,
  hours TEXT NOT NULL DEFAULT '0',
  entry_source TEXT NOT NULL DEFAULT 'office_batch' CHECK (entry_source IN ('office_batch', 'timer', 'portal')),
  gps_lat TEXT ,
  gps_lon TEXT ,
  geofence_status TEXT NOT NULL DEFAULT 'unknown' CHECK (geofence_status IN ('inside', 'outside', 'unknown')),
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'submitted', 'approved', 'rejected', 'exported')),
  approved_by UUID ,
  approved_at TIMESTAMPTZ ,
  notes TEXT ,
  labor_cost_minor BIGINT ,
  trade_classification_id UUID ,
  fringe_credit_minor BIGINT NOT NULL DEFAULT 0,
  cash_in_lieu_minor BIGINT NOT NULL DEFAULT 0,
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
CREATE INDEX time_entries_company_id ON time_entries (company_id);
CREATE INDEX time_entries_employee_date ON time_entries (employee_id, work_date);
CREATE INDEX time_entries_job ON time_entries (job_id);

CREATE TABLE equipment (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  asset_tag TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'tool',
  internal_rate_minor BIGINT NOT NULL DEFAULT 0,
  rate_unit TEXT NOT NULL DEFAULT 'hour' CHECK (rate_unit IN ('hour', 'day')),
  status TEXT NOT NULL DEFAULT 'available' CHECK (status IN ('available', 'checked_out', 'maintenance', 'retired')),
  usage_hours TEXT NOT NULL DEFAULT '0',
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
CREATE UNIQUE INDEX equipment_company_tag_live ON equipment (company_id, asset_tag) WHERE deleted_at IS NULL;

CREATE TABLE equipment_usage (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  equipment_id UUID NOT NULL REFERENCES equipment (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  cost_code_id UUID ,
  checked_out_at TIMESTAMPTZ NOT NULL,
  checked_in_at TIMESTAMPTZ ,
  quantity TEXT NOT NULL DEFAULT '0',
  charged_minor BIGINT NOT NULL DEFAULT 0,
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
CREATE INDEX equipment_usage_company_id ON equipment_usage (company_id);

CREATE TABLE equipment_maintenance (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  equipment_id UUID NOT NULL REFERENCES equipment (id),
  schedule_kind TEXT NOT NULL CHECK (schedule_kind IN ('date', 'usage')),
  due_on TEXT ,
  due_usage TEXT ,
  status TEXT NOT NULL DEFAULT 'scheduled' CHECK (status IN ('scheduled', 'due', 'complete')),
  notes TEXT ,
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
CREATE INDEX equipment_maintenance_company_id ON equipment_maintenance (company_id);
