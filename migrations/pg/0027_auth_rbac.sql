-- Phase 8 authentication, RBAC, field permissions, audit events, and server agents.

CREATE TABLE users (
  id UUID PRIMARY KEY,
  email_normalized TEXT NOT NULL,
  display_name TEXT NOT NULL,
  password_hash TEXT NOT NULL,
  is_active BOOLEAN NOT NULL DEFAULT TRUE,
  mfa_enabled BOOLEAN NOT NULL DEFAULT FALSE,
  created_at TIMESTAMPTZ NOT NULL,
  last_login_at TIMESTAMPTZ ,
  failed_login_count BIGINT NOT NULL DEFAULT 0,
  locked_until TIMESTAMPTZ ,
  password_changed_at TIMESTAMPTZ NOT NULL
);
CREATE UNIQUE INDEX users_email ON users (email_normalized);

CREATE TABLE user_company_memberships (
  user_id UUID NOT NULL REFERENCES users (id),
  company_id UUID NOT NULL REFERENCES companies (id),
  role_id UUID NOT NULL,
  branch_scope TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (user_id, company_id)
);
CREATE INDEX user_company_memberships_company ON user_company_memberships (company_id, user_id);

CREATE TABLE refresh_tokens (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id),
  token_hash TEXT NOT NULL,
  device_id UUID NOT NULL,
  expires_at TIMESTAMPTZ NOT NULL,
  revoked_at TIMESTAMPTZ ,
  replaced_by UUID ,
  created_at TIMESTAMPTZ NOT NULL
);
CREATE UNIQUE INDEX refresh_tokens_hash ON refresh_tokens (token_hash);
CREATE INDEX refresh_tokens_user ON refresh_tokens (user_id, expires_at, id);

CREATE TABLE access_tokens (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id),
  company_id UUID NOT NULL REFERENCES companies (id),
  token_hash TEXT NOT NULL,
  device_id UUID NOT NULL,
  expires_at TIMESTAMPTZ NOT NULL,
  revoked_at TIMESTAMPTZ ,
  created_at TIMESTAMPTZ NOT NULL
);
CREATE UNIQUE INDEX access_tokens_hash ON access_tokens (token_hash);

CREATE TABLE login_attempts (
  id UUID PRIMARY KEY,
  email_normalized TEXT NOT NULL,
  source_ip TEXT NOT NULL,
  succeeded BOOLEAN NOT NULL,
  attempted_at TIMESTAMPTZ NOT NULL,
  request_id TEXT NOT NULL
);
CREATE INDEX login_attempts_email ON login_attempts (email_normalized, attempted_at, id);

CREATE TABLE mfa_secrets (
  user_id UUID PRIMARY KEY REFERENCES users (id),
  totp_secret TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE mfa_recovery_codes (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users (id),
  code_hash TEXT NOT NULL,
  used_at TIMESTAMPTZ 
);
CREATE INDEX mfa_recovery_codes_user ON mfa_recovery_codes (user_id, id);

CREATE TABLE roles (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  is_system BOOLEAN NOT NULL DEFAULT FALSE,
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
CREATE UNIQUE INDEX roles_company_name_live ON roles (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE role_permissions (
  role_id UUID NOT NULL REFERENCES roles (id),
  permission_key TEXT NOT NULL,
    PRIMARY KEY (role_id, permission_key)
);

CREATE TABLE field_permissions (
  role_id UUID NOT NULL REFERENCES roles (id),
  entity_api_name TEXT NOT NULL,
  field_api_name TEXT NOT NULL,
  access TEXT NOT NULL CHECK (access IN ('hidden', 'read', 'edit')),
    PRIMARY KEY (role_id, entity_api_name, field_api_name)
);

CREATE TABLE record_scopes (
  role_id UUID NOT NULL REFERENCES roles (id),
  entity_api_name TEXT NOT NULL,
  scope_kind TEXT NOT NULL CHECK (scope_kind IN ('all', 'assigned_jobs')),
    PRIMARY KEY (role_id, entity_api_name)
);

CREATE TABLE audit_events (
  seq BIGSERIAL PRIMARY KEY,
  company_id UUID ,
  event_kind TEXT NOT NULL,
  actor_type TEXT NOT NULL,
  actor_id UUID ,
  user_id UUID ,
  device_id UUID ,
  source_ip TEXT ,
  request_id TEXT NOT NULL,
  subject_table TEXT ,
  subject_id TEXT ,
  detail_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  prev_hash TEXT ,
  entry_hash TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX audit_events_company ON audit_events (company_id, created_at, seq);
CREATE INDEX audit_events_kind ON audit_events (event_kind, created_at, seq);

CREATE OR REPLACE FUNCTION audit_events_no_update_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'audit_events is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER audit_events_no_update BEFORE UPDATE ON audit_events
FOR EACH ROW EXECUTE FUNCTION audit_events_no_update_fn();

CREATE OR REPLACE FUNCTION audit_events_no_delete_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'audit_events is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER audit_events_no_delete BEFORE DELETE ON audit_events
FOR EACH ROW EXECUTE FUNCTION audit_events_no_delete_fn();


ALTER TABLE change_log ADD COLUMN source_ip TEXT;
ALTER TABLE change_log ADD COLUMN request_id TEXT;
ALTER TABLE change_log ADD COLUMN prev_hash TEXT;
ALTER TABLE change_log ADD COLUMN entry_hash TEXT;

CREATE TABLE server_setup (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE catalog_shares (
  id UUID PRIMARY KEY,
  owner_company_id UUID NOT NULL REFERENCES companies (id),
  shared_company_id UUID NOT NULL REFERENCES companies (id),
  catalog_kind TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL
);
CREATE UNIQUE INDEX catalog_shares_pair ON catalog_shares (owner_company_id, shared_company_id, catalog_kind);

CREATE TABLE company_server_settings (
  company_id UUID PRIMARY KEY REFERENCES companies (id),
  catalog_sharing TEXT NOT NULL DEFAULT 'isolated' CHECK (catalog_sharing IN ('isolated', 'shared')),
  oidc_enabled BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE TABLE agent_server_tokens (
  id UUID PRIMARY KEY,
  agent_id UUID NOT NULL REFERENCES agent_principals (id),
  company_id UUID NOT NULL REFERENCES companies (id),
  token_hash TEXT NOT NULL,
  sponsor_user_id UUID ,
  expires_at TIMESTAMPTZ ,
  revoked_at TIMESTAMPTZ ,
  created_at TIMESTAMPTZ NOT NULL
);
CREATE UNIQUE INDEX agent_server_tokens_hash ON agent_server_tokens (token_hash);

CREATE TABLE agent_hook_deliveries (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  subscription_id UUID NOT NULL REFERENCES agent_event_subscriptions (id),
  event_id TEXT NOT NULL,
  event_type TEXT NOT NULL,
  subject_ref TEXT NOT NULL,
  cursor_seq BIGINT NOT NULL,
  signature TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'queued',
  attempts BIGINT NOT NULL DEFAULT 0,
  last_error TEXT ,
  next_attempt_at TIMESTAMPTZ ,
  created_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX agent_hook_deliveries_status ON agent_hook_deliveries (company_id, status, next_attempt_at, id);

CREATE TABLE oauth_resource_clients (
  client_id TEXT PRIMARY KEY,
  client_name TEXT NOT NULL,
  redirect_uris_json JSONB NOT NULL,
  metadata_json JSONB NOT NULL,
  created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE local_login_settings (
  company_id UUID PRIMARY KEY REFERENCES companies (id),
  local_login_enabled BOOLEAN NOT NULL DEFAULT FALSE
);
