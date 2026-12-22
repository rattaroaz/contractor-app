-- Phase 10 accounting, payments, and integration queue for PostgreSQL.

CREATE TABLE integration_connections (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  provider TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'disconnected',
  realm_or_tenant_id TEXT NOT NULL DEFAULT '',
  connected_at TIMESTAMPTZ,
  last_success_at TIMESTAMPTZ,
  last_error TEXT,
  settings JSONB NOT NULL DEFAULT '{}'::jsonb,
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
CREATE INDEX integration_connections_company ON integration_connections (company_id, provider);

CREATE TABLE integration_secrets (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  connection_id UUID NOT NULL REFERENCES integration_connections (id),
  ciphertext TEXT NOT NULL,
  key_fingerprint TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX integration_secrets_connection ON integration_secrets (connection_id);

CREATE TABLE integration_queue (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  provider TEXT NOT NULL,
  entity_table TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  operation TEXT NOT NULL,
  idempotency_key TEXT NOT NULL,
  payload_hash TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'in_progress', 'succeeded', 'failed', 'conflict', 'skipped')),
  attempts BIGINT NOT NULL DEFAULT 0,
  next_attempt_at TIMESTAMPTZ,
  external_id TEXT,
  last_error TEXT,
  payload_json JSONB NOT NULL DEFAULT '{}'::jsonb,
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
CREATE UNIQUE INDEX integration_queue_idempotency ON integration_queue (idempotency_key);
CREATE INDEX integration_queue_status ON integration_queue (company_id, status, next_attempt_at);

CREATE TABLE external_links (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  provider TEXT NOT NULL,
  entity_table TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  external_id TEXT NOT NULL,
  internal_hash TEXT NOT NULL DEFAULT '',
  external_hash TEXT NOT NULL DEFAULT '',
  internal_version BIGINT NOT NULL DEFAULT 1,
  external_version TEXT NOT NULL DEFAULT '',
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
CREATE UNIQUE INDEX external_links_internal ON external_links (company_id, provider, entity_table, entity_id) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX external_links_external ON external_links (company_id, provider, entity_table, external_id) WHERE deleted_at IS NULL;

CREATE TABLE integration_conflicts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  provider TEXT NOT NULL,
  entity TEXT NOT NULL,
  entity_id TEXT NOT NULL DEFAULT '',
  internal_snapshot JSONB NOT NULL DEFAULT '{}'::jsonb,
  external_snapshot JSONB NOT NULL DEFAULT '{}'::jsonb,
  diff_json JSONB NOT NULL DEFAULT '[]'::jsonb,
  status TEXT NOT NULL DEFAULT 'open',
  resolution TEXT,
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
CREATE INDEX integration_conflicts_status ON integration_conflicts (company_id, status);

CREATE TABLE integration_mappings (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  provider TEXT NOT NULL,
  internal_kind TEXT NOT NULL,
  internal_id TEXT NOT NULL,
  external_id TEXT NOT NULL,
  external_name TEXT NOT NULL DEFAULT '',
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

CREATE TABLE payment_links (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  invoice_id UUID NOT NULL REFERENCES invoices (id),
  provider TEXT NOT NULL DEFAULT 'stripe',
  url TEXT NOT NULL,
  amount_minor BIGINT NOT NULL,
  status TEXT NOT NULL DEFAULT 'open',
  idempotency_key TEXT NOT NULL,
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
CREATE UNIQUE INDEX payment_links_idempotency ON payment_links (idempotency_key);

CREATE TABLE payment_events (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  provider TEXT NOT NULL,
  event_id TEXT NOT NULL,
  event_kind TEXT NOT NULL,
  payload_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  processed_at TIMESTAMPTZ,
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
CREATE UNIQUE INDEX payment_events_event ON payment_events (provider, event_id);

ALTER TABLE integration_connections ENABLE ROW LEVEL SECURITY;
ALTER TABLE integration_connections FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON integration_connections USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE integration_secrets ENABLE ROW LEVEL SECURITY;
ALTER TABLE integration_secrets FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON integration_secrets USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE integration_queue ENABLE ROW LEVEL SECURITY;
ALTER TABLE integration_queue FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON integration_queue USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE external_links ENABLE ROW LEVEL SECURITY;
ALTER TABLE external_links FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON external_links USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE integration_conflicts ENABLE ROW LEVEL SECURITY;
ALTER TABLE integration_conflicts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON integration_conflicts USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE integration_mappings ENABLE ROW LEVEL SECURITY;
ALTER TABLE integration_mappings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON integration_mappings USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE payment_links ENABLE ROW LEVEL SECURITY;
ALTER TABLE payment_links FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON payment_links USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
ALTER TABLE payment_events ENABLE ROW LEVEL SECURITY;
ALTER TABLE payment_events FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON payment_events USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
