-- Phase 10 portals and job communications for PostgreSQL.

CREATE TABLE comms_messages (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  channel TEXT NOT NULL CHECK (channel IN ('email', 'sms', 'call', 'note')),
  direction TEXT NOT NULL DEFAULT 'inbound' CHECK (direction IN ('inbound', 'outbound')),
  sender TEXT NOT NULL DEFAULT '',
  recipient TEXT NOT NULL DEFAULT '',
  subject TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  thread_id TEXT NOT NULL DEFAULT '',
  job_id UUID,
  account_id UUID,
  filed BOOLEAN NOT NULL DEFAULT FALSE,
  untrusted BOOLEAN NOT NULL DEFAULT TRUE,
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ,
  created_by UUID,
  updated_by UUID,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID
);
CREATE INDEX comms_messages_job ON comms_messages (company_id, job_id, created_at);
CREATE INDEX comms_messages_unfiled ON comms_messages (company_id, filed, created_at);

CREATE TABLE comms_opt_outs (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  recipient TEXT NOT NULL,
  channel TEXT NOT NULL DEFAULT 'email',
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ,
  created_by UUID,
  updated_by UUID,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID
);
CREATE UNIQUE INDEX comms_opt_outs_recipient ON comms_opt_outs (company_id, channel, recipient) WHERE deleted_at IS NULL;

CREATE TABLE notification_templates (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  event_kind TEXT NOT NULL,
  channel TEXT NOT NULL DEFAULT 'email',
  subject TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ,
  created_by UUID,
  updated_by UUID,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID
);

CREATE TABLE calendar_links (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  local_table TEXT NOT NULL,
  local_id TEXT NOT NULL,
  remote_uid TEXT NOT NULL,
  etag TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'synced',
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ,
  created_by UUID,
  updated_by UUID,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID
);

CREATE TABLE portal_users (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  kind TEXT NOT NULL CHECK (kind IN ('client', 'sub', 'crew')),
  linked_contact_id UUID,
  subcontractor_id UUID,
  employee_id UUID,
  email TEXT NOT NULL DEFAULT '',
  phone TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'invited',
  password_hash TEXT,
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ,
  created_by UUID,
  updated_by UUID,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID
);
CREATE INDEX portal_users_email ON portal_users (company_id, email);

CREATE TABLE portal_magic_links (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  portal_user_id UUID,
  purpose TEXT NOT NULL,
  token_hash TEXT NOT NULL,
  expires_at TIMESTAMPTZ NOT NULL,
  used_at TIMESTAMPTZ,
  used_ip TEXT,
  used_user_agent TEXT,
  subject_table TEXT,
  subject_id TEXT,
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ,
  created_by UUID,
  updated_by UUID,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID
);
CREATE UNIQUE INDEX portal_magic_links_hash ON portal_magic_links (token_hash);

CREATE TABLE portal_sessions (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  portal_user_id UUID NOT NULL REFERENCES portal_users (id),
  token_hash TEXT NOT NULL,
  csrf_token TEXT NOT NULL,
  expires_at TIMESTAMPTZ NOT NULL,
  created_at TIMESTAMPTZ NOT NULL
);
CREATE UNIQUE INDEX portal_sessions_hash ON portal_sessions (token_hash);

CREATE TABLE portal_activity (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  portal_user_id UUID,
  action TEXT NOT NULL,
  subject_table TEXT,
  subject_id TEXT,
  ip TEXT NOT NULL DEFAULT '',
  user_agent TEXT NOT NULL DEFAULT '',
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ,
  created_by UUID,
  updated_by UUID,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID
);

CREATE TABLE portal_visibility (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  subject_table TEXT NOT NULL,
  subject_id TEXT NOT NULL,
  client_visible BOOLEAN NOT NULL DEFAULT FALSE,
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ,
  created_by UUID,
  updated_by UUID,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID
);
CREATE UNIQUE INDEX portal_visibility_subject ON portal_visibility (company_id, subject_table, subject_id) WHERE deleted_at IS NULL;

CREATE TABLE portal_offline_queue (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  portal_user_id UUID NOT NULL,
  payload_json JSONB NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending',
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ,
  created_by UUID,
  updated_by UUID,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID
);

ALTER TABLE comms_messages ENABLE ROW LEVEL SECURITY;
ALTER TABLE comms_messages FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON comms_messages USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE comms_opt_outs ENABLE ROW LEVEL SECURITY;
ALTER TABLE comms_opt_outs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON comms_opt_outs USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE notification_templates ENABLE ROW LEVEL SECURITY;
ALTER TABLE notification_templates FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON notification_templates USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE calendar_links ENABLE ROW LEVEL SECURITY;
ALTER TABLE calendar_links FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON calendar_links USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE portal_users ENABLE ROW LEVEL SECURITY;
ALTER TABLE portal_users FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON portal_users USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE portal_magic_links ENABLE ROW LEVEL SECURITY;
ALTER TABLE portal_magic_links FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON portal_magic_links USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE portal_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE portal_sessions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON portal_sessions USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE portal_activity ENABLE ROW LEVEL SECURITY;
ALTER TABLE portal_activity FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON portal_activity USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE portal_visibility ENABLE ROW LEVEL SECURITY;
ALTER TABLE portal_visibility FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON portal_visibility USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE portal_offline_queue ENABLE ROW LEVEL SECURITY;
ALTER TABLE portal_offline_queue FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON portal_offline_queue USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
