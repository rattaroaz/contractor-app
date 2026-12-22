-- Phase 7 installed trade packs and object mappings.

CREATE TABLE installed_packs (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  pack_id TEXT NOT NULL,
  version TEXT NOT NULL,
  installed_at TIMESTAMPTZ NOT NULL,
  manifest_hash TEXT NOT NULL,
  user_modified_json JSONB NOT NULL DEFAULT '[]'::jsonb,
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
CREATE UNIQUE INDEX installed_packs_pack ON installed_packs (company_id, pack_id) WHERE deleted_at IS NULL;

CREATE TABLE pack_objects (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  pack_id TEXT NOT NULL,
  object_kind TEXT NOT NULL,
  pack_key TEXT NOT NULL,
  target_table TEXT NOT NULL,
  target_id UUID NOT NULL,
  content_hash TEXT NOT NULL,
  archived BOOLEAN NOT NULL DEFAULT FALSE,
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
CREATE INDEX pack_objects_pack ON pack_objects (company_id, pack_id, object_kind, pack_key);
