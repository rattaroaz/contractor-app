-- Phase 5 change orders and lines.

CREATE TABLE change_orders (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    co_number TEXT NOT NULL,
    co_kind TEXT NOT NULL CHECK (co_kind IN ('client', 'internal')),
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'pending_approval', 'approved', 'rejected', 'void')),
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    reason TEXT NOT NULL DEFAULT '',
    schedule_impact_days INTEGER NOT NULL DEFAULT 0,
    cost_impact_minor INTEGER NOT NULL DEFAULT 0,
    price_impact_minor INTEGER NOT NULL DEFAULT 0,
    submitted_at TEXT,
    approved_at TEXT,
    proposal_document_id TEXT,
    signed_document_version_id TEXT,
    shift_schedule INTEGER NOT NULL DEFAULT 0 CHECK (shift_schedule IN (0, 1)),
    original_contract_value_minor INTEGER,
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
CREATE INDEX change_orders_company_id ON change_orders (company_id);
CREATE INDEX change_orders_job ON change_orders (job_id);
CREATE UNIQUE INDEX change_orders_company_number_live ON change_orders (company_id, co_number) WHERE deleted_at IS NULL;

CREATE TABLE change_order_lines (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    change_order_id TEXT NOT NULL REFERENCES change_orders (id),
    cost_code_id TEXT,
    description TEXT NOT NULL,
    quantity TEXT NOT NULL DEFAULT '1',
    unit TEXT NOT NULL DEFAULT 'ea',
    unit_cost_minor INTEGER NOT NULL DEFAULT 0,
    unit_price_minor INTEGER NOT NULL DEFAULT 0,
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
CREATE INDEX change_order_lines_company_id ON change_order_lines (company_id);
CREATE INDEX change_order_lines_co ON change_order_lines (change_order_id);

ALTER TABLE jobs ADD COLUMN original_contract_value_minor INTEGER;
