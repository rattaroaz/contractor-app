-- Phase 1: blobs, attachments, backup catalog, and proposal provenance.

CREATE TABLE blobs (
  sha256 TEXT PRIMARY KEY,
  size BIGINT NOT NULL,
  mime TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE attachments (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  owner_table TEXT NOT NULL,
  owner_id TEXT NOT NULL,
  blob_sha256 TEXT NOT NULL REFERENCES blobs (sha256),
  file_name TEXT NOT NULL,
  kind TEXT NOT NULL,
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

CREATE INDEX attachments_company_owner ON attachments (company_id, owner_table, owner_id);
CREATE INDEX attachments_blob ON attachments (blob_sha256);

CREATE TABLE backup_catalog (
  id UUID PRIMARY KEY,
  created_at TIMESTAMPTZ NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('manual', 'scheduled', 'pre_migrate', 'pre_restore', 'safety')),
  db_sha256 TEXT NOT NULL,
  blob_count BIGINT NOT NULL,
  path TEXT NOT NULL,
  manifest_json JSONB NOT NULL
);

ALTER TABLE agent_proposals ADD COLUMN provenance_json JSONB NOT NULL DEFAULT '[]'::jsonb;
ALTER TABLE agent_proposals ADD COLUMN untrusted_content BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE agent_proposals ADD COLUMN reversible BOOLEAN NOT NULL DEFAULT TRUE;
