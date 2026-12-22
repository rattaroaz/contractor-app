-- Phase 7 metadata foundation and custom records.

CREATE TABLE meta_schema_state (
    company_id TEXT PRIMARY KEY REFERENCES companies (id),
    version INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
);

CREATE TABLE meta_entities (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    api_name TEXT NOT NULL,
    label_singular TEXT NOT NULL,
    label_plural TEXT NOT NULL,
    is_builtin INTEGER NOT NULL DEFAULT 0,
    base_table TEXT,
    icon TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    agent_guidance TEXT NOT NULL DEFAULT '',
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
CREATE UNIQUE INDEX meta_entities_api ON meta_entities (company_id, api_name) WHERE deleted_at IS NULL;
CREATE INDEX meta_entities_company ON meta_entities (company_id);

CREATE TABLE meta_fields (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    entity_id TEXT NOT NULL REFERENCES meta_entities (id),
    api_name TEXT NOT NULL,
    label TEXT NOT NULL,
    field_type TEXT NOT NULL,
    is_required INTEGER NOT NULL DEFAULT 0,
    is_unique INTEGER NOT NULL DEFAULT 0,
    default_value TEXT NOT NULL DEFAULT 'null',
    options_json TEXT NOT NULL DEFAULT '[]',
    lookup_entity_id TEXT,
    formula_expression TEXT,
    rollup_config TEXT,
    validation_json TEXT NOT NULL DEFAULT '{}',
    is_sensitive INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 0,
    is_archived INTEGER NOT NULL DEFAULT 0,
    delete_behavior TEXT NOT NULL DEFAULT 'restrict' CHECK (delete_behavior IN ('restrict', 'clear', 'cascade')),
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
CREATE UNIQUE INDEX meta_fields_api ON meta_fields (entity_id, api_name) WHERE deleted_at IS NULL;
CREATE INDEX meta_fields_entity ON meta_fields (entity_id, sort_order, id);

CREATE TABLE custom_records (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    entity_id TEXT NOT NULL REFERENCES meta_entities (id),
    display_name TEXT NOT NULL,
    values_json TEXT NOT NULL DEFAULT '{}',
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
CREATE INDEX custom_records_entity ON custom_records (entity_id, display_name, id);
CREATE INDEX custom_records_company ON custom_records (company_id);

CREATE TABLE custom_field_index (
    company_id TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    record_id TEXT NOT NULL,
    field_id TEXT NOT NULL,
    value_text TEXT,
    value_num REAL,
    PRIMARY KEY (company_id, entity_id, record_id, field_id)
);
CREATE INDEX custom_field_index_text ON custom_field_index (company_id, entity_id, field_id, value_text);
CREATE INDEX custom_field_index_num ON custom_field_index (company_id, entity_id, field_id, value_num);

CREATE TABLE formula_lookup_tables (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    name TEXT NOT NULL,
    key_columns TEXT NOT NULL DEFAULT '["key"]',
    value_columns TEXT NOT NULL DEFAULT '["value"]',
    rows_json TEXT NOT NULL DEFAULT '[]',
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
CREATE UNIQUE INDEX formula_lookup_tables_name ON formula_lookup_tables (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE formula_unit_conversions (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    from_unit TEXT NOT NULL,
    to_unit TEXT NOT NULL,
    factor TEXT NOT NULL,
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
CREATE UNIQUE INDEX formula_unit_conversions_pair ON formula_unit_conversions (company_id, from_unit, to_unit) WHERE deleted_at IS NULL;

CREATE TABLE formula_library (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    name TEXT NOT NULL,
    expression TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    trade_pack_source TEXT,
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
CREATE UNIQUE INDEX formula_library_name ON formula_library (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE rate_cards (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    name TEXT NOT NULL,
    scope_kind TEXT NOT NULL DEFAULT 'company' CHECK (scope_kind IN ('company', 'branch', 'client_tier', 'subcontractor')),
    scope_id TEXT,
    version INTEGER NOT NULL DEFAULT 1,
    rates_json TEXT NOT NULL DEFAULT '{}',
    snapshot_of TEXT,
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
CREATE INDEX rate_cards_company ON rate_cards (company_id, name, version);
