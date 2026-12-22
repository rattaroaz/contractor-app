-- Phase 2 CRM: accounts, sites, contacts, leads, pipelines, tasks, appointments, communications.
-- Standard sync columns (Section 3.1) and actor/approval columns (Section 3.1a) on every synced table.

CREATE TABLE lead_sources (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  cost_model TEXT NOT NULL DEFAULT 'none' CHECK (cost_model IN ('none', 'per_lead', 'monthly')),
  monthly_cost_minor BIGINT ,
  per_lead_cost_minor BIGINT ,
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

CREATE INDEX lead_sources_company_id ON lead_sources (company_id);
CREATE UNIQUE INDEX lead_sources_company_name_live ON lead_sources (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE accounts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  parent_account_id UUID REFERENCES accounts (id),
  account_type TEXT NOT NULL DEFAULT 'other' CHECK (account_type IN ('homeowner', 'commercial_gc', 'property_manager', 'business', 'other')),
  name TEXT NOT NULL,
  legal_name TEXT ,
  phone_raw TEXT ,
  phone_e164 TEXT ,
  email_normalized TEXT ,
  billing_address_line1 TEXT ,
  billing_address_line2 TEXT ,
  billing_city TEXT ,
  billing_region TEXT ,
  billing_postal_code TEXT ,
  billing_country TEXT ,
  lead_source_id UUID REFERENCES lead_sources (id),
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'archived')),
  notes TEXT ,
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

CREATE INDEX accounts_company_id ON accounts (company_id);
CREATE INDEX accounts_parent_account_id ON accounts (parent_account_id);
CREATE INDEX accounts_lead_source_id ON accounts (lead_source_id);
CREATE INDEX accounts_company_phone ON accounts (company_id, phone_e164);
CREATE INDEX accounts_company_email ON accounts (company_id, email_normalized);
CREATE INDEX accounts_company_name ON accounts (company_id, name);

CREATE TABLE sites (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  account_id UUID NOT NULL REFERENCES accounts (id),
  name TEXT NOT NULL,
  address_line1 TEXT ,
  address_line2 TEXT ,
  city TEXT ,
  region TEXT ,
  postal_code TEXT ,
  country TEXT ,
  address_normalized TEXT ,
  latitude TEXT ,
  longitude TEXT ,
  gate_code TEXT ,
  access_notes TEXT ,
  access_sensitive BOOLEAN NOT NULL DEFAULT TRUE ,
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

CREATE INDEX sites_company_id ON sites (company_id);
CREATE INDEX sites_account_id ON sites (account_id);
CREATE INDEX sites_company_address ON sites (company_id, address_normalized);
CREATE INDEX sites_company_name ON sites (company_id, name);

CREATE TABLE contacts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  account_id UUID REFERENCES accounts (id),
  first_name TEXT NOT NULL,
  last_name TEXT NOT NULL,
  title TEXT ,
  phone_raw TEXT ,
  phone_e164 TEXT ,
  mobile_e164 TEXT ,
  email_normalized TEXT ,
  preferred_channel TEXT CHECK (preferred_channel IS NULL OR preferred_channel IN ('call', 'email', 'sms', 'meeting')),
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

CREATE INDEX contacts_company_id ON contacts (company_id);
CREATE INDEX contacts_account_id ON contacts (account_id);
CREATE INDEX contacts_company_phone ON contacts (company_id, phone_e164);
CREATE INDEX contacts_company_email ON contacts (company_id, email_normalized);
CREATE INDEX contacts_company_name ON contacts (company_id, last_name, first_name);

CREATE TABLE site_contacts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  site_id UUID NOT NULL REFERENCES sites (id),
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

CREATE INDEX site_contacts_site_id ON site_contacts (site_id);
CREATE INDEX site_contacts_contact_id ON site_contacts (contact_id);
CREATE UNIQUE INDEX site_contacts_live ON site_contacts (site_id, contact_id, role) WHERE deleted_at IS NULL;

CREATE TABLE pipelines (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  entity TEXT NOT NULL DEFAULT 'lead' CHECK (entity IN ('lead')),
  is_default BOOLEAN NOT NULL DEFAULT FALSE ,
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

CREATE INDEX pipelines_company_id ON pipelines (company_id);
CREATE UNIQUE INDEX pipelines_company_name_live ON pipelines (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE pipeline_stages (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  pipeline_id UUID NOT NULL REFERENCES pipelines (id),
  name TEXT NOT NULL,
  sort_order BIGINT NOT NULL,
  stage_kind TEXT NOT NULL CHECK (stage_kind IN ('open', 'won', 'lost')),
  probability_pct BIGINT NOT NULL DEFAULT 0,
  stale_after_days BIGINT ,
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

CREATE INDEX pipeline_stages_pipeline_id ON pipeline_stages (pipeline_id);
CREATE UNIQUE INDEX pipeline_stages_pipeline_name_live ON pipeline_stages (pipeline_id, name) WHERE deleted_at IS NULL;

CREATE TABLE leads (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  pipeline_id UUID NOT NULL REFERENCES pipelines (id),
  stage_id UUID NOT NULL REFERENCES pipeline_stages (id),
  account_id UUID REFERENCES accounts (id),
  contact_id UUID REFERENCES contacts (id),
  site_id UUID REFERENCES sites (id),
  title TEXT NOT NULL,
  lead_source_id UUID REFERENCES lead_sources (id),
  estimated_value_minor BIGINT ,
  currency TEXT NOT NULL DEFAULT 'USD',
  owner_user_id UUID REFERENCES local_users (id),
  next_action_at TIMESTAMPTZ ,
  lost_reason TEXT ,
  won_job_id UUID ,
  last_activity_at TIMESTAMPTZ ,
  stale_episode BIGINT NOT NULL DEFAULT 0,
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

CREATE INDEX leads_company_id ON leads (company_id);
CREATE INDEX leads_pipeline_id ON leads (pipeline_id);
CREATE INDEX leads_stage_id ON leads (stage_id);
CREATE INDEX leads_account_id ON leads (account_id);
CREATE INDEX leads_contact_id ON leads (contact_id);
CREATE INDEX leads_site_id ON leads (site_id);
CREATE INDEX leads_lead_source_id ON leads (lead_source_id);
CREATE INDEX leads_owner_user_id ON leads (owner_user_id);

CREATE TABLE lead_stage_history (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  lead_id UUID NOT NULL REFERENCES leads (id),
  from_stage_id UUID REFERENCES pipeline_stages (id),
  to_stage_id UUID NOT NULL REFERENCES pipeline_stages (id),
  changed_at TIMESTAMPTZ NOT NULL,
  changed_by TEXT NOT NULL,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL
);

CREATE INDEX lead_stage_history_lead_id ON lead_stage_history (lead_id);

CREATE OR REPLACE FUNCTION lead_stage_history_no_update_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'lead_stage_history is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER lead_stage_history_no_update BEFORE UPDATE ON lead_stage_history
FOR EACH ROW EXECUTE FUNCTION lead_stage_history_no_update_fn();


CREATE OR REPLACE FUNCTION lead_stage_history_no_delete_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'lead_stage_history is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER lead_stage_history_no_delete BEFORE DELETE ON lead_stage_history
FOR EACH ROW EXECUTE FUNCTION lead_stage_history_no_delete_fn();


CREATE TABLE tasks (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  title TEXT NOT NULL,
  description TEXT ,
  due_at TIMESTAMPTZ ,
  assigned_user_id UUID REFERENCES local_users (id),
  related_table TEXT ,
  related_id UUID ,
  status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'done', 'cancelled')),
  priority TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('low', 'normal', 'high')),
  task_kind TEXT NOT NULL DEFAULT 'general' CHECK (task_kind IN ('follow_up', 'site_visit', 'general')),
  stale_lead_id UUID REFERENCES leads (id),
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

CREATE INDEX tasks_company_id ON tasks (company_id);
CREATE INDEX tasks_assigned_user_id ON tasks (assigned_user_id);
CREATE INDEX tasks_related ON tasks (related_table, related_id);
CREATE UNIQUE INDEX tasks_open_stale_lead ON tasks (company_id, stale_lead_id) WHERE deleted_at IS NULL AND status = 'open' AND stale_lead_id IS NOT NULL;

CREATE TABLE appointments (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  lead_id UUID REFERENCES leads (id),
  job_id UUID ,
  site_id UUID NOT NULL REFERENCES sites (id),
  starts_at TIMESTAMPTZ NOT NULL,
  ends_at TIMESTAMPTZ NOT NULL,
  assigned_user_id UUID REFERENCES local_users (id),
  notes TEXT ,
  status TEXT NOT NULL DEFAULT 'scheduled' CHECK (status IN ('scheduled', 'completed', 'cancelled')),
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

CREATE INDEX appointments_company_id ON appointments (company_id);
CREATE INDEX appointments_lead_id ON appointments (lead_id);
CREATE INDEX appointments_site_id ON appointments (site_id);
CREATE INDEX appointments_assigned_user_id ON appointments (assigned_user_id);

CREATE TABLE communications (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  channel TEXT NOT NULL CHECK (channel IN ('call', 'email', 'sms', 'meeting', 'note')),
  direction TEXT NOT NULL CHECK (direction IN ('in', 'out', 'internal')),
  subject TEXT ,
  body TEXT ,
  occurred_at TIMESTAMPTZ NOT NULL,
  account_id UUID REFERENCES accounts (id),
  contact_id UUID REFERENCES contacts (id),
  lead_id UUID REFERENCES leads (id),
  job_id UUID ,
  external_message_id UUID ,
  draft BOOLEAN NOT NULL DEFAULT FALSE ,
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

CREATE INDEX communications_company_id ON communications (company_id);
CREATE INDEX communications_account_id ON communications (account_id);
CREATE INDEX communications_contact_id ON communications (contact_id);
CREATE INDEX communications_lead_id ON communications (lead_id);
CREATE INDEX communications_job_id ON communications (job_id);
