-- Phase 4 customer proposals, options, allowances, exclusions, milestones, contracts, clauses.

CREATE TABLE client_proposals (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    estimate_id TEXT NOT NULL REFERENCES estimates (id),
    estimate_version INTEGER NOT NULL,
    proposal_number TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'sent', 'viewed', 'accepted', 'declined', 'expired', 'superseded')),
    detail_level TEXT NOT NULL DEFAULT 'itemized' CHECK (detail_level IN ('lump_sum', 'phase', 'itemized')),
    template_id TEXT,
    valid_until TEXT,
    subtotal_minor INTEGER NOT NULL DEFAULT 0,
    tax_minor INTEGER NOT NULL DEFAULT 0,
    total_minor INTEGER NOT NULL DEFAULT 0,
    selected_options_total_minor INTEGER NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'USD',
    intro_text TEXT NOT NULL DEFAULT '',
    terms_text TEXT NOT NULL DEFAULT '',
    sent_at TEXT,
    decided_at TEXT,
    custom_values TEXT NOT NULL DEFAULT '{}',
    snapshot_json TEXT,
    snapshot_document_id TEXT,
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

CREATE UNIQUE INDEX client_proposals_company_number_version_live
    ON client_proposals (company_id, proposal_number, version) WHERE deleted_at IS NULL;
CREATE INDEX client_proposals_job ON client_proposals (job_id);
CREATE INDEX client_proposals_estimate ON client_proposals (estimate_id);

CREATE TABLE client_proposal_lines (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    proposal_id TEXT NOT NULL REFERENCES client_proposals (id),
    section_name TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL,
    quantity TEXT NOT NULL DEFAULT '1',
    unit TEXT NOT NULL DEFAULT 'ea',
    unit_price_minor INTEGER NOT NULL DEFAULT 0,
    extended_price_minor INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 0,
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
    proposal_id_agent TEXT
);

CREATE INDEX client_proposal_lines_proposal ON client_proposal_lines (proposal_id);

CREATE TABLE client_proposal_options (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    proposal_id TEXT NOT NULL REFERENCES client_proposals (id),
    estimate_option_id TEXT,
    name TEXT NOT NULL,
    description TEXT,
    price_minor INTEGER NOT NULL DEFAULT 0,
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
    proposal_id_agent TEXT
);

CREATE INDEX client_proposal_options_proposal ON client_proposal_options (proposal_id);

CREATE TABLE client_proposal_allowances (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    proposal_id TEXT NOT NULL REFERENCES client_proposals (id),
    name TEXT NOT NULL,
    amount_minor INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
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
    proposal_id_agent TEXT
);

CREATE TABLE client_proposal_exclusions (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    proposal_id TEXT NOT NULL REFERENCES client_proposals (id),
    text TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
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
    proposal_id_agent TEXT
);

CREATE TABLE payment_schedules (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    proposal_id TEXT REFERENCES client_proposals (id),
    contract_id TEXT,
    name TEXT NOT NULL,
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
    proposal_id_agent TEXT
);

CREATE TABLE payment_milestones (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    schedule_id TEXT NOT NULL REFERENCES payment_schedules (id),
    proposal_id TEXT,
    contract_id TEXT,
    name TEXT NOT NULL,
    sequence INTEGER NOT NULL DEFAULT 0,
    amount_kind TEXT NOT NULL CHECK (amount_kind IN ('fixed', 'percent')),
    amount_minor INTEGER,
    percent TEXT,
    trigger TEXT NOT NULL CHECK (trigger IN ('on_signing', 'on_start', 'phase_complete', 'on_completion', 'date')),
    due_date TEXT,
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
    proposal_id_agent TEXT
);

CREATE INDEX payment_milestones_schedule ON payment_milestones (schedule_id);

CREATE TABLE contracts (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    proposal_id TEXT NOT NULL REFERENCES client_proposals (id),
    contract_number TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'sent', 'signed', 'cancelled')),
    contract_value_minor INTEGER NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'USD',
    template_id TEXT,
    terms_snapshot TEXT NOT NULL DEFAULT '',
    signed_at TEXT,
    signed_document_id TEXT,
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
    proposal_id_agent TEXT
);

CREATE UNIQUE INDEX contracts_company_number_version_live
    ON contracts (company_id, contract_number, version) WHERE deleted_at IS NULL;

CREATE TABLE contract_clauses (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    name TEXT NOT NULL,
    body TEXT NOT NULL,
    applies_to TEXT NOT NULL DEFAULT 'general',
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

CREATE TABLE contract_clause_inclusions (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    contract_id TEXT NOT NULL REFERENCES contracts (id),
    clause_id TEXT NOT NULL REFERENCES contract_clauses (id),
    included INTEGER NOT NULL DEFAULT 1,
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

CREATE TABLE deposit_invoice_drafts (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    contract_id TEXT NOT NULL REFERENCES contracts (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    invoice_id TEXT,
    milestone_id TEXT,
    amount_minor INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'consumed')),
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

CREATE UNIQUE INDEX deposit_invoice_drafts_contract_live
    ON deposit_invoice_drafts (contract_id) WHERE deleted_at IS NULL;
