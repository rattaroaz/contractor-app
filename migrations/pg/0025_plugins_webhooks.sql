-- Phase 7 plugins, webhooks, and API tokens.

CREATE TABLE plugins (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  version TEXT NOT NULL,
  manifest_json JSONB NOT NULL,
  source_text TEXT NOT NULL DEFAULT '',
  is_enabled BOOLEAN NOT NULL DEFAULT FALSE,
  capabilities_json JSONB NOT NULL DEFAULT '[]'::jsonb,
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
CREATE INDEX plugins_company ON plugins (company_id, name, id);

CREATE TABLE plugin_logs (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  plugin_id UUID NOT NULL REFERENCES plugins (id),
  level TEXT NOT NULL DEFAULT 'info',
  message TEXT NOT NULL,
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
CREATE INDEX plugin_logs_plugin ON plugin_logs (plugin_id, created_at, id);

CREATE TABLE webhook_subscriptions (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  url TEXT NOT NULL,
  events_json JSONB NOT NULL DEFAULT '[]'::jsonb,
  secret_ref TEXT NOT NULL DEFAULT '',
  secret_hash TEXT NOT NULL DEFAULT '',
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
CREATE INDEX webhook_subscriptions_company ON webhook_subscriptions (company_id, url, id);

CREATE TABLE webhook_deliveries (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  subscription_id UUID NOT NULL REFERENCES webhook_subscriptions (id),
  event_name TEXT NOT NULL,
  payload_json JSONB NOT NULL,
  signature TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'queued',
  attempts BIGINT NOT NULL DEFAULT 0,
  last_error TEXT ,
  next_attempt_at TIMESTAMPTZ ,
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
CREATE INDEX webhook_deliveries_status ON webhook_deliveries (company_id, status, next_attempt_at, id);

CREATE TABLE api_tokens (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  token_hash TEXT NOT NULL,
  scopes_json JSONB NOT NULL DEFAULT '[]'::jsonb,
  expires_at TIMESTAMPTZ ,
  last_used_at TIMESTAMPTZ ,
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
CREATE INDEX api_tokens_company ON api_tokens (company_id, name, id);

CREATE TABLE local_api_settings (
  company_id UUID PRIMARY KEY REFERENCES companies (id),
  loopback_enabled BOOLEAN NOT NULL DEFAULT FALSE,
  bind_addr TEXT NOT NULL DEFAULT '127.0.0.1:8741'
);
