-- Phase 3 estimate expansion. Existing Phase 0/2 estimate rows keep their ids and numbers.

ALTER TABLE estimates ADD COLUMN job_id TEXT;
ALTER TABLE estimates ADD COLUMN version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE estimates ADD COLUMN status TEXT NOT NULL DEFAULT 'draft';
ALTER TABLE estimates ADD COLUMN pricebook_id TEXT;
ALTER TABLE estimates ADD COLUMN pricing_mode TEXT NOT NULL DEFAULT 'markup';
ALTER TABLE estimates ADD COLUMN default_markup_pct TEXT NOT NULL DEFAULT '0.25';
ALTER TABLE estimates ADD COLUMN default_margin_pct TEXT NOT NULL DEFAULT '0.20';
ALTER TABLE estimates ADD COLUMN tax_rate TEXT NOT NULL DEFAULT '0';
ALTER TABLE estimates ADD COLUMN overhead_pct TEXT NOT NULL DEFAULT '0';
ALTER TABLE estimates ADD COLUMN contingency_pct TEXT NOT NULL DEFAULT '0';
ALTER TABLE estimates ADD COLUMN subtotal_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE estimates ADD COLUMN tax_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE estimates ADD COLUMN notes TEXT;
ALTER TABLE estimates ADD COLUMN custom_values TEXT NOT NULL DEFAULT '{}';
ALTER TABLE estimates ADD COLUMN tax_treatment TEXT NOT NULL DEFAULT 'separated_materials_taxed';
ALTER TABLE estimates ADD COLUMN tax_on_gross INTEGER NOT NULL DEFAULT 1;
ALTER TABLE estimates ADD COLUMN retainage_pct TEXT NOT NULL DEFAULT '0';

DROP INDEX IF EXISTS estimates_company_number_live;
CREATE UNIQUE INDEX estimates_company_number_version_live
    ON estimates (company_id, estimate_number, version) WHERE deleted_at IS NULL;

ALTER TABLE estimate_lines ADD COLUMN section_id TEXT;
ALTER TABLE estimate_lines ADD COLUMN line_kind TEXT NOT NULL DEFAULT 'item';
ALTER TABLE estimate_lines ADD COLUMN catalog_item_id TEXT;
ALTER TABLE estimate_lines ADD COLUMN assembly_id TEXT;
ALTER TABLE estimate_lines ADD COLUMN quantity_formula TEXT;
ALTER TABLE estimate_lines ADD COLUMN unit_cost_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE estimate_lines ADD COLUMN waste_pct TEXT NOT NULL DEFAULT '0';
ALTER TABLE estimate_lines ADD COLUMN markup_pct TEXT;
ALTER TABLE estimate_lines ADD COLUMN margin_pct TEXT;
ALTER TABLE estimate_lines ADD COLUMN extended_cost_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE estimate_lines ADD COLUMN extended_price_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE estimate_lines ADD COLUMN cost_code_id TEXT;
ALTER TABLE estimate_lines ADD COLUMN option_group_id TEXT;
ALTER TABLE estimate_lines ADD COLUMN is_optional INTEGER NOT NULL DEFAULT 0;
ALTER TABLE estimate_lines ADD COLUMN taxable INTEGER NOT NULL DEFAULT 1;
ALTER TABLE estimate_lines ADD COLUMN tax_treatment_override TEXT;
ALTER TABLE estimate_lines ADD COLUMN takeoff_measurement_id TEXT;
ALTER TABLE estimate_lines ADD COLUMN price_snapshot_at TEXT;
ALTER TABLE estimate_lines ADD COLUMN indent_level INTEGER NOT NULL DEFAULT 0;
ALTER TABLE estimate_lines ADD COLUMN parent_line_id TEXT;

CREATE TABLE estimate_sections (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    estimate_id TEXT NOT NULL REFERENCES estimates (id),
    parent_id TEXT,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    cost_code_id TEXT,
    collapsed INTEGER NOT NULL DEFAULT 0,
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

CREATE TABLE estimate_option_groups (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    estimate_id TEXT NOT NULL REFERENCES estimates (id),
    name TEXT NOT NULL,
    selection_mode TEXT NOT NULL CHECK (selection_mode IN ('single', 'multi')),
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

CREATE TABLE estimate_options (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    group_id TEXT NOT NULL REFERENCES estimate_option_groups (id),
    name TEXT NOT NULL,
    tier TEXT NOT NULL CHECK (tier IN ('good', 'better', 'best', 'alternate')),
    is_selected INTEGER NOT NULL DEFAULT 0,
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

CREATE TABLE estimate_parameters (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    estimate_id TEXT NOT NULL REFERENCES estimates (id),
    name TEXT NOT NULL,
    value TEXT NOT NULL,
    unit TEXT,
    takeoff_measurement_id TEXT,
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

CREATE TABLE estimate_templates (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    name TEXT NOT NULL,
    body_json TEXT NOT NULL,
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

CREATE TABLE tax_exemption_certificates (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    account_id TEXT NOT NULL,
    certificate_no TEXT NOT NULL,
    jurisdiction TEXT NOT NULL,
    issued_on TEXT NOT NULL,
    expires_on TEXT,
    attachment_id TEXT,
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

CREATE TABLE job_budgets (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL,
    cost_code_id TEXT,
    source_estimate_id TEXT NOT NULL,
    original_budget_cost_minor INTEGER NOT NULL DEFAULT 0,
    original_budget_price_minor INTEGER NOT NULL DEFAULT 0,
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
CREATE UNIQUE INDEX job_budgets_source_code_live
    ON job_budgets (company_id, source_estimate_id, ifnull(cost_code_id, '')) WHERE deleted_at IS NULL;

CREATE TABLE conversion_drafts (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    estimate_id TEXT NOT NULL,
    draft_kind TEXT NOT NULL CHECK (draft_kind IN ('material_po', 'sub_work_order')),
    group_key TEXT NOT NULL,
    body_json TEXT NOT NULL,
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
CREATE UNIQUE INDEX conversion_drafts_unique_live
    ON conversion_drafts (company_id, estimate_id, draft_kind, group_key) WHERE deleted_at IS NULL;
