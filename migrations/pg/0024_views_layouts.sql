-- Phase 7 form layouts, saved views, workspaces, and navigation.

CREATE TABLE form_layouts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  entity_id UUID NOT NULL REFERENCES meta_entities (id),
  name TEXT NOT NULL,
  role_id UUID ,
  job_type TEXT ,
  layout_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  is_default BOOLEAN NOT NULL DEFAULT FALSE,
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
CREATE INDEX form_layouts_entity ON form_layouts (company_id, entity_id, name);

CREATE TABLE saved_views (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  entity_id UUID NOT NULL REFERENCES meta_entities (id),
  name TEXT NOT NULL,
  view_kind TEXT NOT NULL CHECK (view_kind IN ('table', 'kanban', 'gantt', 'calendar', 'pivot')),
  config_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  owner_user_id UUID ,
  shared_role_ids TEXT NOT NULL DEFAULT '[]',
  is_default BOOLEAN NOT NULL DEFAULT FALSE,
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
CREATE INDEX saved_views_entity ON saved_views (company_id, entity_id, name);

CREATE TABLE workspace_layouts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  user_id UUID NOT NULL,
  name TEXT NOT NULL,
  layout_json JSONB NOT NULL DEFAULT '{}'::jsonb,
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
CREATE UNIQUE INDEX workspace_layouts_name ON workspace_layouts (company_id, user_id, name) WHERE deleted_at IS NULL;

CREATE TABLE nav_preferences (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  user_id UUID NOT NULL,
  items_json JSONB NOT NULL DEFAULT '[]'::jsonb,
  terminology_json JSONB NOT NULL DEFAULT '{}'::jsonb,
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
CREATE UNIQUE INDEX nav_preferences_user ON nav_preferences (company_id, user_id) WHERE deleted_at IS NULL;

CREATE TABLE template_versions (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  template_id UUID NOT NULL,
  version BIGINT NOT NULL DEFAULT 1,
  body_json JSONB NOT NULL,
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
CREATE INDEX template_versions_template ON template_versions (template_id, version, id);
