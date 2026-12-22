-- Phase 2 CRM: accounts, sites, contacts, leads, pipelines, tasks, appointments, communications.
-- Standard sync columns (Section 3.1) and actor/approval columns (Section 3.1a) on every synced table.

CREATE TABLE lead_sources (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    name TEXT NOT NULL,
    cost_model TEXT NOT NULL DEFAULT 'none' CHECK (cost_model IN ('none', 'per_lead', 'monthly')),
    monthly_cost_minor INTEGER,
    per_lead_cost_minor INTEGER,
    currency TEXT NOT NULL DEFAULT 'USD',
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

CREATE INDEX lead_sources_company_id ON lead_sources (company_id);
CREATE UNIQUE INDEX lead_sources_company_name_live ON lead_sources (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE accounts (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    parent_account_id TEXT REFERENCES accounts (id),
    account_type TEXT NOT NULL DEFAULT 'other' CHECK (account_type IN ('homeowner', 'commercial_gc', 'property_manager', 'business', 'other')),
    name TEXT NOT NULL,
    legal_name TEXT,
    phone_raw TEXT,
    phone_e164 TEXT,
    email_normalized TEXT,
    billing_address_line1 TEXT,
    billing_address_line2 TEXT,
    billing_city TEXT,
    billing_region TEXT,
    billing_postal_code TEXT,
    billing_country TEXT,
    lead_source_id TEXT REFERENCES lead_sources (id),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'archived')),
    notes TEXT,
    custom_values TEXT NOT NULL DEFAULT '{}',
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

CREATE INDEX accounts_company_id ON accounts (company_id);
CREATE INDEX accounts_parent_account_id ON accounts (parent_account_id);
CREATE INDEX accounts_lead_source_id ON accounts (lead_source_id);
CREATE INDEX accounts_company_phone ON accounts (company_id, phone_e164);
CREATE INDEX accounts_company_email ON accounts (company_id, email_normalized);
CREATE INDEX accounts_company_name ON accounts (company_id, name);

CREATE TABLE sites (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    account_id TEXT NOT NULL REFERENCES accounts (id),
    name TEXT NOT NULL,
    address_line1 TEXT,
    address_line2 TEXT,
    city TEXT,
    region TEXT,
    postal_code TEXT,
    country TEXT,
    address_normalized TEXT,
    latitude TEXT,
    longitude TEXT,
    gate_code TEXT,
    access_notes TEXT,
    access_sensitive INTEGER NOT NULL DEFAULT 1 CHECK (access_sensitive IN (0, 1)),
    custom_values TEXT NOT NULL DEFAULT '{}',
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

CREATE INDEX sites_company_id ON sites (company_id);
CREATE INDEX sites_account_id ON sites (account_id);
CREATE INDEX sites_company_address ON sites (company_id, address_normalized);
CREATE INDEX sites_company_name ON sites (company_id, name);

CREATE TABLE contacts (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    account_id TEXT REFERENCES accounts (id),
    first_name TEXT NOT NULL,
    last_name TEXT NOT NULL,
    title TEXT,
    phone_raw TEXT,
    phone_e164 TEXT,
    mobile_e164 TEXT,
    email_normalized TEXT,
    preferred_channel TEXT CHECK (preferred_channel IS NULL OR preferred_channel IN ('call', 'email', 'sms', 'meeting')),
    custom_values TEXT NOT NULL DEFAULT '{}',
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

CREATE INDEX contacts_company_id ON contacts (company_id);
CREATE INDEX contacts_account_id ON contacts (account_id);
CREATE INDEX contacts_company_phone ON contacts (company_id, phone_e164);
CREATE INDEX contacts_company_email ON contacts (company_id, email_normalized);
CREATE INDEX contacts_company_name ON contacts (company_id, last_name, first_name);

CREATE TABLE site_contacts (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    site_id TEXT NOT NULL REFERENCES sites (id),
    contact_id TEXT NOT NULL REFERENCES contacts (id),
    role TEXT NOT NULL DEFAULT 'contact',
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

CREATE INDEX site_contacts_site_id ON site_contacts (site_id);
CREATE INDEX site_contacts_contact_id ON site_contacts (contact_id);
CREATE UNIQUE INDEX site_contacts_live ON site_contacts (site_id, contact_id, role) WHERE deleted_at IS NULL;

CREATE TABLE pipelines (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    name TEXT NOT NULL,
    entity TEXT NOT NULL DEFAULT 'lead' CHECK (entity IN ('lead')),
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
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

CREATE INDEX pipelines_company_id ON pipelines (company_id);
CREATE UNIQUE INDEX pipelines_company_name_live ON pipelines (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE pipeline_stages (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    pipeline_id TEXT NOT NULL REFERENCES pipelines (id),
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL,
    stage_kind TEXT NOT NULL CHECK (stage_kind IN ('open', 'won', 'lost')),
    probability_pct INTEGER NOT NULL DEFAULT 0,
    stale_after_days INTEGER,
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

CREATE INDEX pipeline_stages_pipeline_id ON pipeline_stages (pipeline_id);
CREATE UNIQUE INDEX pipeline_stages_pipeline_name_live ON pipeline_stages (pipeline_id, name) WHERE deleted_at IS NULL;

CREATE TABLE leads (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    pipeline_id TEXT NOT NULL REFERENCES pipelines (id),
    stage_id TEXT NOT NULL REFERENCES pipeline_stages (id),
    account_id TEXT REFERENCES accounts (id),
    contact_id TEXT REFERENCES contacts (id),
    site_id TEXT REFERENCES sites (id),
    title TEXT NOT NULL,
    lead_source_id TEXT REFERENCES lead_sources (id),
    estimated_value_minor INTEGER,
    currency TEXT NOT NULL DEFAULT 'USD',
    owner_user_id TEXT REFERENCES local_users (id),
    next_action_at TEXT,
    lost_reason TEXT,
    won_job_id TEXT,
    last_activity_at TEXT,
    stale_episode INTEGER NOT NULL DEFAULT 0,
    custom_values TEXT NOT NULL DEFAULT '{}',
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

CREATE INDEX leads_company_id ON leads (company_id);
CREATE INDEX leads_pipeline_id ON leads (pipeline_id);
CREATE INDEX leads_stage_id ON leads (stage_id);
CREATE INDEX leads_account_id ON leads (account_id);
CREATE INDEX leads_contact_id ON leads (contact_id);
CREATE INDEX leads_site_id ON leads (site_id);
CREATE INDEX leads_lead_source_id ON leads (lead_source_id);
CREATE INDEX leads_owner_user_id ON leads (owner_user_id);

CREATE TABLE lead_stage_history (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    lead_id TEXT NOT NULL REFERENCES leads (id),
    from_stage_id TEXT REFERENCES pipeline_stages (id),
    to_stage_id TEXT NOT NULL REFERENCES pipeline_stages (id),
    changed_at TEXT NOT NULL,
    changed_by TEXT NOT NULL,
    actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
    actor_id TEXT NOT NULL,
    hlc_ts TEXT NOT NULL
);

CREATE INDEX lead_stage_history_lead_id ON lead_stage_history (lead_id);

CREATE TRIGGER lead_stage_history_no_update BEFORE UPDATE ON lead_stage_history
BEGIN
    SELECT RAISE(ABORT, 'lead_stage_history is append-only');
END;

CREATE TRIGGER lead_stage_history_no_delete BEFORE DELETE ON lead_stage_history
BEGIN
    SELECT RAISE(ABORT, 'lead_stage_history is append-only');
END;

CREATE TABLE tasks (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    title TEXT NOT NULL,
    description TEXT,
    due_at TEXT,
    assigned_user_id TEXT REFERENCES local_users (id),
    related_table TEXT,
    related_id TEXT,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'done', 'cancelled')),
    priority TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('low', 'normal', 'high')),
    task_kind TEXT NOT NULL DEFAULT 'general' CHECK (task_kind IN ('follow_up', 'site_visit', 'general')),
    stale_lead_id TEXT REFERENCES leads (id),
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

CREATE INDEX tasks_company_id ON tasks (company_id);
CREATE INDEX tasks_assigned_user_id ON tasks (assigned_user_id);
CREATE INDEX tasks_related ON tasks (related_table, related_id);
CREATE UNIQUE INDEX tasks_open_stale_lead ON tasks (company_id, stale_lead_id) WHERE deleted_at IS NULL AND status = 'open' AND stale_lead_id IS NOT NULL;

CREATE TABLE appointments (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    lead_id TEXT REFERENCES leads (id),
    job_id TEXT,
    site_id TEXT NOT NULL REFERENCES sites (id),
    starts_at TEXT NOT NULL,
    ends_at TEXT NOT NULL,
    assigned_user_id TEXT REFERENCES local_users (id),
    notes TEXT,
    status TEXT NOT NULL DEFAULT 'scheduled' CHECK (status IN ('scheduled', 'completed', 'cancelled')),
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

CREATE INDEX appointments_company_id ON appointments (company_id);
CREATE INDEX appointments_lead_id ON appointments (lead_id);
CREATE INDEX appointments_site_id ON appointments (site_id);
CREATE INDEX appointments_assigned_user_id ON appointments (assigned_user_id);

CREATE TABLE communications (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    channel TEXT NOT NULL CHECK (channel IN ('call', 'email', 'sms', 'meeting', 'note')),
    direction TEXT NOT NULL CHECK (direction IN ('in', 'out', 'internal')),
    subject TEXT,
    body TEXT,
    occurred_at TEXT NOT NULL,
    account_id TEXT REFERENCES accounts (id),
    contact_id TEXT REFERENCES contacts (id),
    lead_id TEXT REFERENCES leads (id),
    job_id TEXT,
    external_message_id TEXT,
    draft INTEGER NOT NULL DEFAULT 0 CHECK (draft IN (0, 1)),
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

CREATE INDEX communications_company_id ON communications (company_id);
CREATE INDEX communications_account_id ON communications (account_id);
CREATE INDEX communications_contact_id ON communications (contact_id);
CREATE INDEX communications_lead_id ON communications (lead_id);
CREATE INDEX communications_job_id ON communications (job_id);
