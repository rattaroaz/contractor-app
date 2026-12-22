-- Phase 7 workflows, automations, approvals, and notification outbox.

CREATE TABLE workflows (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  entity_id UUID NOT NULL REFERENCES meta_entities (id),
  name TEXT NOT NULL,
  state_field TEXT NOT NULL DEFAULT 'status',
  is_active BOOLEAN NOT NULL DEFAULT TRUE,
  version BIGINT NOT NULL DEFAULT 1,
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
CREATE INDEX workflows_entity ON workflows (company_id, entity_id, name);

CREATE TABLE workflow_states (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  workflow_id UUID NOT NULL REFERENCES workflows (id),
  api_name TEXT NOT NULL,
  label TEXT NOT NULL,
  color TEXT NOT NULL DEFAULT '#1f4e79',
  is_initial BOOLEAN NOT NULL DEFAULT FALSE,
  is_terminal BOOLEAN NOT NULL DEFAULT FALSE,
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
CREATE UNIQUE INDEX workflow_states_api ON workflow_states (workflow_id, api_name) WHERE deleted_at IS NULL;
CREATE INDEX workflow_states_order ON workflow_states (workflow_id, sort_order, id);

CREATE TABLE workflow_transitions (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  workflow_id UUID NOT NULL REFERENCES workflows (id),
  from_state_id UUID NOT NULL REFERENCES workflow_states (id),
  to_state_id UUID NOT NULL REFERENCES workflow_states (id),
  label TEXT NOT NULL,
  guard_expression TEXT ,
  guard_message TEXT ,
  required_permission TEXT ,
  requires_approval BIGINT NOT NULL DEFAULT 0,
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
CREATE INDEX workflow_transitions_from ON workflow_transitions (workflow_id, from_state_id, id);

CREATE TABLE automations (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  is_active BOOLEAN NOT NULL DEFAULT TRUE,
  trigger_kind TEXT NOT NULL,
  trigger_config TEXT NOT NULL DEFAULT '{}',
  condition_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  condition_formula TEXT NOT NULL DEFAULT 'true',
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
CREATE INDEX automations_company ON automations (company_id, name, id);

CREATE TABLE automation_actions (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  automation_id UUID NOT NULL REFERENCES automations (id),
  sort_order BIGINT NOT NULL DEFAULT 0,
  action_kind TEXT NOT NULL,
  action_config TEXT NOT NULL DEFAULT '{}',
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
CREATE INDEX automation_actions_order ON automation_actions (automation_id, sort_order, id);

CREATE TABLE automation_runs (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  automation_id UUID NOT NULL REFERENCES automations (id),
  trigger_event TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'queued',
  attempts BIGINT NOT NULL DEFAULT 0,
  last_error TEXT ,
  scheduled_for TEXT ,
  started_at TIMESTAMPTZ ,
  finished_at TIMESTAMPTZ ,
  input_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  output_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  cascade_depth BIGINT NOT NULL DEFAULT 0,
  dedupe_key TEXT NOT NULL DEFAULT '',
  dry_run BIGINT NOT NULL DEFAULT 0,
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
CREATE INDEX automation_runs_status ON automation_runs (company_id, status, scheduled_for, id);
CREATE INDEX automation_runs_dedupe ON automation_runs (company_id, dedupe_key);

CREATE TABLE approval_requests (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  subject_table TEXT NOT NULL,
  subject_id TEXT NOT NULL,
  requested_by TEXT NOT NULL,
  approver_role TEXT ,
  approver_user TEXT ,
  status TEXT NOT NULL DEFAULT 'pending',
  decided_by TEXT ,
  decided_at TIMESTAMPTZ ,
  comment TEXT NOT NULL DEFAULT '',
  transition_id UUID ,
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
CREATE INDEX approval_requests_status ON approval_requests (company_id, status, id);

CREATE TABLE notification_outbox (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  channel TEXT NOT NULL CHECK (channel IN ('email', 'sms', 'webhook')),
  recipient TEXT NOT NULL DEFAULT '',
  subject TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'draft',
  last_error TEXT ,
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
CREATE INDEX notification_outbox_status ON notification_outbox (company_id, status, id);
