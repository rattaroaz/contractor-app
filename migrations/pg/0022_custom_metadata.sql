-- Phase 7 metadata foundation and custom records.

CREATE TABLE meta_schema_state (
  company_id UUID PRIMARY KEY REFERENCES companies (id),
  version BIGINT NOT NULL DEFAULT 1,
  updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE meta_entities (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  api_name TEXT NOT NULL,
  label_singular TEXT NOT NULL,
  label_plural TEXT NOT NULL,
  is_builtin BOOLEAN NOT NULL DEFAULT FALSE,
  base_table TEXT ,
  icon TEXT NOT NULL DEFAULT '',
  description TEXT NOT NULL DEFAULT '',
  agent_guidance TEXT NOT NULL DEFAULT '',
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
CREATE UNIQUE INDEX meta_entities_api ON meta_entities (company_id, api_name) WHERE deleted_at IS NULL;
CREATE INDEX meta_entities_company ON meta_entities (company_id);

CREATE TABLE meta_fields (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  entity_id UUID NOT NULL REFERENCES meta_entities (id),
  api_name TEXT NOT NULL,
  label TEXT NOT NULL,
  field_type TEXT NOT NULL,
  is_required BOOLEAN NOT NULL DEFAULT FALSE,
  is_unique BOOLEAN NOT NULL DEFAULT FALSE,
  default_value TEXT NOT NULL DEFAULT 'null',
  options_json JSONB NOT NULL DEFAULT '[]'::jsonb,
  lookup_entity_id UUID ,
  formula_expression TEXT ,
  rollup_config TEXT ,
  validation_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  is_sensitive BOOLEAN NOT NULL DEFAULT FALSE,
  sort_order BIGINT NOT NULL DEFAULT 0,
  is_archived BOOLEAN NOT NULL DEFAULT FALSE,
  delete_behavior TEXT NOT NULL DEFAULT 'restrict' CHECK (delete_behavior IN ('restrict', 'clear', 'cascade')),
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
CREATE UNIQUE INDEX meta_fields_api ON meta_fields (entity_id, api_name) WHERE deleted_at IS NULL;
CREATE INDEX meta_fields_entity ON meta_fields (entity_id, sort_order, id);

CREATE TABLE custom_records (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  entity_id UUID NOT NULL REFERENCES meta_entities (id),
  display_name TEXT NOT NULL,
  values_json JSONB NOT NULL DEFAULT '{}'::jsonb,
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
CREATE INDEX custom_records_entity ON custom_records (entity_id, display_name, id);
CREATE INDEX custom_records_company ON custom_records (company_id);

CREATE TABLE custom_field_index (
  company_id UUID NOT NULL,
  entity_id UUID NOT NULL,
  record_id UUID NOT NULL,
  field_id UUID NOT NULL,
  value_text TEXT ,
  value_num DOUBLE PRECISION ,
    PRIMARY KEY (company_id, entity_id, record_id, field_id)
);
CREATE INDEX custom_field_index_text ON custom_field_index (company_id, entity_id, field_id, value_text);
CREATE INDEX custom_field_index_num ON custom_field_index (company_id, entity_id, field_id, value_num);

CREATE TABLE formula_lookup_tables (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  key_columns JSONB NOT NULL DEFAULT '["key"]'::jsonb,
  value_columns TEXT NOT NULL DEFAULT '["value"]',
  rows_json JSONB NOT NULL DEFAULT '[]'::jsonb,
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
CREATE UNIQUE INDEX formula_lookup_tables_name ON formula_lookup_tables (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE formula_unit_conversions (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  from_unit TEXT NOT NULL,
  to_unit TEXT NOT NULL,
  factor TEXT NOT NULL,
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
CREATE UNIQUE INDEX formula_unit_conversions_pair ON formula_unit_conversions (company_id, from_unit, to_unit) WHERE deleted_at IS NULL;

CREATE TABLE formula_library (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  expression TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  trade_pack_source TEXT ,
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
CREATE UNIQUE INDEX formula_library_name ON formula_library (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE rate_cards (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  scope_kind TEXT NOT NULL DEFAULT 'company' CHECK (scope_kind IN ('company', 'branch', 'client_tier', 'subcontractor')),
  scope_id UUID ,
  version BIGINT NOT NULL DEFAULT 1,
  rates_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  snapshot_of TEXT ,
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
CREATE INDEX rate_cards_company ON rate_cards (company_id, name, version);
