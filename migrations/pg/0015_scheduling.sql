-- Phase 5 scheduling, crews, calendars, baselines, notices, and iCal overlays.

CREATE TABLE resources (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  resource_kind TEXT NOT NULL CHECK (resource_kind IN ('crew', 'employee', 'subcontractor', 'equipment')),
  name TEXT NOT NULL,
  trade TEXT ,
  capacity_hours_per_day TEXT NOT NULL DEFAULT '8',
  color TEXT NOT NULL DEFAULT '#1F4E79',
  is_active BOOLEAN NOT NULL DEFAULT TRUE ,
  linked_id UUID ,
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
CREATE INDEX resources_company_id ON resources (company_id);
CREATE UNIQUE INDEX resources_company_name_live ON resources (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE crews (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  lead_user_id UUID ,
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
CREATE INDEX crews_company_id ON crews (company_id);
CREATE UNIQUE INDEX crews_company_name_live ON crews (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE crew_members (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  crew_id UUID NOT NULL REFERENCES crews (id),
  resource_id UUID NOT NULL REFERENCES resources (id),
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
CREATE INDEX crew_members_company_id ON crew_members (company_id);
CREATE INDEX crew_members_crew ON crew_members (crew_id);
CREATE UNIQUE INDEX crew_members_live ON crew_members (crew_id, resource_id) WHERE deleted_at IS NULL;

CREATE TABLE schedule_tasks (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  phase_id UUID REFERENCES job_phases (id),
  name TEXT NOT NULL,
  start_date TEXT NOT NULL,
  end_date TEXT NOT NULL,
  duration_days BIGINT NOT NULL DEFAULT 1,
  percent_complete BIGINT NOT NULL DEFAULT 0,
  is_milestone BOOLEAN NOT NULL DEFAULT FALSE ,
  status TEXT NOT NULL DEFAULT 'not_started' CHECK (status IN ('not_started', 'in_progress', 'blocked', 'done')),
  notes TEXT NOT NULL DEFAULT '',
  baseline_start TEXT ,
  baseline_end TEXT ,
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
CREATE INDEX schedule_tasks_company_id ON schedule_tasks (company_id);
CREATE INDEX schedule_tasks_job ON schedule_tasks (job_id);

CREATE TABLE schedule_dependencies (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  predecessor_task_id UUID NOT NULL REFERENCES schedule_tasks (id),
  successor_task_id UUID NOT NULL REFERENCES schedule_tasks (id),
  dep_type TEXT NOT NULL CHECK (dep_type IN ('FS', 'SS', 'FF', 'SF')),
  lag_days BIGINT NOT NULL DEFAULT 0,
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
CREATE INDEX schedule_dependencies_company_id ON schedule_dependencies (company_id);
CREATE INDEX schedule_dependencies_pred ON schedule_dependencies (predecessor_task_id);
CREATE INDEX schedule_dependencies_succ ON schedule_dependencies (successor_task_id);

CREATE TABLE schedule_assignments (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  task_id UUID NOT NULL REFERENCES schedule_tasks (id),
  resource_id UUID NOT NULL REFERENCES resources (id),
  planned_hours TEXT ,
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
CREATE INDEX schedule_assignments_company_id ON schedule_assignments (company_id);
CREATE INDEX schedule_assignments_task ON schedule_assignments (task_id);
CREATE INDEX schedule_assignments_resource ON schedule_assignments (resource_id);

CREATE TABLE calendar_exceptions (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  resource_id UUID REFERENCES resources (id),
  exception_date TEXT NOT NULL,
  exception_kind TEXT NOT NULL CHECK (exception_kind IN ('non_working', 'holiday', 'time_off')),
  name TEXT NOT NULL DEFAULT '',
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
CREATE INDEX calendar_exceptions_company_id ON calendar_exceptions (company_id);
CREATE INDEX calendar_exceptions_date ON calendar_exceptions (exception_date);

CREATE TABLE schedule_baselines (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID REFERENCES jobs (id),
  name TEXT NOT NULL,
  saved_at TIMESTAMPTZ NOT NULL,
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
CREATE INDEX schedule_baselines_company_id ON schedule_baselines (company_id);
CREATE UNIQUE INDEX schedule_baselines_company_name_live ON schedule_baselines (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE shift_notices (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  task_id UUID REFERENCES schedule_tasks (id),
  resource_id UUID REFERENCES resources (id),
  channel TEXT NOT NULL CHECK (channel IN ('email', 'sms')),
  draft_text TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'reviewed', 'cancelled')),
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
CREATE INDEX shift_notices_company_id ON shift_notices (company_id);
CREATE INDEX shift_notices_task ON shift_notices (task_id);

CREATE TABLE ical_overlays (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  source_name TEXT NOT NULL,
  uid TEXT NOT NULL,
  summary TEXT NOT NULL,
  start_date TEXT NOT NULL,
  end_date TEXT NOT NULL,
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
CREATE INDEX ical_overlays_company_id ON ical_overlays (company_id);
CREATE INDEX ical_overlays_uid ON ical_overlays (uid);
