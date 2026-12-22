-- Agent-native foundation. Phase 1 uses 0003_settings_and_backups.sql.

CREATE TABLE agent_principals (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  description TEXT ,
  kind TEXT NOT NULL CHECK (kind IN ('local_mcp', 'server_mcp', 'plugin')),
  status TEXT NOT NULL CHECK (status IN ('active', 'disabled', 'revoked')),
  created_by_user_id UUID NOT NULL,
  default_approval_mode TEXT NOT NULL CHECK (default_approval_mode IN ('always_propose', 'propose_money', 'policy')),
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

CREATE INDEX agent_principals_company_id ON agent_principals (company_id);

CREATE TABLE agent_credentials (
  id UUID PRIMARY KEY,
  agent_id UUID NOT NULL REFERENCES agent_principals (id),
  token_hash TEXT NOT NULL,
  label TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL,
  last_used_at TIMESTAMPTZ ,
  expires_at TIMESTAMPTZ ,
  revoked_at TIMESTAMPTZ 
);

CREATE INDEX agent_credentials_agent_id ON agent_credentials (agent_id);
CREATE UNIQUE INDEX agent_credentials_token_hash ON agent_credentials (token_hash);

CREATE TABLE agent_scopes (
  id UUID PRIMARY KEY,
  agent_id UUID NOT NULL REFERENCES agent_principals (id),
  company_id UUID NOT NULL REFERENCES companies (id),
  scope_key TEXT NOT NULL,
  effect TEXT NOT NULL CHECK (effect IN ('allow', 'deny')),
  branch_id UUID ,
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

CREATE INDEX agent_scopes_agent_id ON agent_scopes (agent_id);

CREATE TABLE agent_limits (
  id UUID PRIMARY KEY,
  agent_id UUID NOT NULL REFERENCES agent_principals (id),
  company_id UUID NOT NULL REFERENCES companies (id),
  max_amount_per_proposal_minor BIGINT ,
  max_amount_per_day_minor BIGINT ,
  currency TEXT NOT NULL DEFAULT 'USD',
  max_calls_per_minute BIGINT NOT NULL,
  max_calls_per_day BIGINT NOT NULL,
  max_proposals_per_day BIGINT NOT NULL,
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

CREATE INDEX agent_limits_agent_id ON agent_limits (agent_id);

CREATE TABLE agent_proposals (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  agent_id UUID NOT NULL REFERENCES agent_principals (id),
  command_name TEXT NOT NULL,
  command_input_json JSONB NOT NULL,
  preview_json JSONB NOT NULL,
  target_table TEXT ,
  target_id UUID ,
  base_row_version BIGINT ,
  base_versions_json JSONB NOT NULL,
  amount_minor BIGINT ,
  currency TEXT ,
  risk_class TEXT NOT NULL CHECK (risk_class IN ('low', 'money', 'outbound_message', 'destructive', 'permission')),
  status TEXT NOT NULL CHECK (status IN ('draft', 'pending_approval', 'approved', 'rejected', 'expired', 'superseded', 'applied', 'failed')),
  submitted_at TIMESTAMPTZ NOT NULL,
  decided_by_user_id UUID ,
  decided_at TIMESTAMPTZ ,
  decision_note TEXT ,
  applied_at TIMESTAMPTZ ,
  applied_result_json JSONB ,
  expires_at TIMESTAMPTZ ,
  idempotency_key TEXT ,
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ ,
  created_by UUID ,
  updated_by UUID ,
  actor_type TEXT NOT NULL DEFAULT 'agent' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'pending_approval' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID 
);

CREATE INDEX agent_proposals_company_status ON agent_proposals (company_id, status);

CREATE TABLE agent_proposal_events (
  id UUID PRIMARY KEY,
  proposal_id UUID NOT NULL REFERENCES agent_proposals (id),
  event TEXT NOT NULL CHECK (event IN ('created', 'submitted', 'approved', 'rejected', 'edited_by_human', 'applied', 'failed', 'expired')),
  actor_type TEXT NOT NULL CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  at TEXT NOT NULL,
  detail_json JSONB NOT NULL
);

CREATE TABLE domain_events (
  seq BIGSERIAL PRIMARY KEY,
  id UUID NOT NULL UNIQUE,
  company_id UUID NOT NULL,
  event_type TEXT NOT NULL,
  subject_table TEXT NOT NULL,
  subject_id TEXT NOT NULL,
  payload_json JSONB NOT NULL,
  actor_type TEXT NOT NULL CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  occurred_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX domain_events_company_seq ON domain_events (company_id, seq);

CREATE TABLE agent_tool_calls (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL,
  agent_id UUID NOT NULL,
  transport TEXT NOT NULL,
  tool_name TEXT NOT NULL,
  args_hash TEXT NOT NULL,
  dry_run BIGINT NOT NULL,
  outcome TEXT NOT NULL CHECK (outcome IN ('ok', 'denied', 'error', 'proposal_staged')),
  error_code TEXT ,
  proposal_id UUID ,
  duration_ms BIGINT NOT NULL,
  request_id TEXT NOT NULL,
  called_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE agent_event_subscriptions (
  id UUID PRIMARY KEY,
  agent_id UUID NOT NULL REFERENCES agent_principals (id),
  company_id UUID NOT NULL REFERENCES companies (id),
  event_types TEXT NOT NULL,
  delivery TEXT NOT NULL CHECK (delivery IN ('poll', 'ipc', 'webhook')),
  endpoint TEXT ,
  secret_ref TEXT ,
  cursor_seq BIGINT NOT NULL DEFAULT 0,
  is_active BOOLEAN NOT NULL DEFAULT TRUE,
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

CREATE TABLE idempotency_keys (
  company_id UUID NOT NULL,
  actor_id UUID NOT NULL,
  key TEXT NOT NULL,
  request_hash TEXT NOT NULL,
  result_json JSONB NOT NULL,
  created_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (company_id, actor_id, key)
);

-- Minimal financial documents used by Phase 0 approval-boundary tests (P0-T22).
-- Full estimating and billing schemas arrive in later phases; these tables carry the
-- Day-1 sync and approval columns so pending agent edits can be proven not to drop
-- approved rows out of financial totals.
CREATE TABLE estimates (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  estimate_number TEXT NOT NULL,
  title TEXT NOT NULL,
  total_minor BIGINT NOT NULL,
  currency TEXT NOT NULL DEFAULT 'USD',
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

CREATE UNIQUE INDEX estimates_company_number_live ON estimates (company_id, estimate_number) WHERE deleted_at IS NULL;

CREATE TABLE invoices (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  invoice_number TEXT NOT NULL,
  title TEXT NOT NULL,
  total_minor BIGINT NOT NULL,
  currency TEXT NOT NULL DEFAULT 'USD',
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

CREATE UNIQUE INDEX invoices_company_number_live ON invoices (company_id, invoice_number) WHERE deleted_at IS NULL;

CREATE OR REPLACE FUNCTION agent_proposal_events_no_update_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'agent_proposal_events is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER agent_proposal_events_no_update BEFORE UPDATE ON agent_proposal_events
FOR EACH ROW EXECUTE FUNCTION agent_proposal_events_no_update_fn();

CREATE OR REPLACE FUNCTION agent_proposal_events_no_delete_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'agent_proposal_events is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER agent_proposal_events_no_delete BEFORE DELETE ON agent_proposal_events
FOR EACH ROW EXECUTE FUNCTION agent_proposal_events_no_delete_fn();


CREATE OR REPLACE FUNCTION domain_events_no_update_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'domain_events is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER domain_events_no_update BEFORE UPDATE ON domain_events
FOR EACH ROW EXECUTE FUNCTION domain_events_no_update_fn();

CREATE OR REPLACE FUNCTION domain_events_no_delete_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'domain_events is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER domain_events_no_delete BEFORE DELETE ON domain_events
FOR EACH ROW EXECUTE FUNCTION domain_events_no_delete_fn();


CREATE OR REPLACE FUNCTION agent_tool_calls_no_update_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'agent_tool_calls is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER agent_tool_calls_no_update BEFORE UPDATE ON agent_tool_calls
FOR EACH ROW EXECUTE FUNCTION agent_tool_calls_no_update_fn();

CREATE OR REPLACE FUNCTION agent_tool_calls_no_delete_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'agent_tool_calls is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER agent_tool_calls_no_delete BEFORE DELETE ON agent_tool_calls
FOR EACH ROW EXECUTE FUNCTION agent_tool_calls_no_delete_fn();
