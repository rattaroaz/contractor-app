-- Phase 6 billing: invoices, payments, SOV, AIA applications, reminders.

ALTER TABLE invoices ADD COLUMN job_id TEXT;
ALTER TABLE invoices ADD COLUMN account_id TEXT;
ALTER TABLE invoices ADD COLUMN invoice_kind TEXT NOT NULL DEFAULT 'deposit';
ALTER TABLE invoices ADD COLUMN status TEXT NOT NULL DEFAULT 'draft';
ALTER TABLE invoices ADD COLUMN issue_date TEXT;
ALTER TABLE invoices ADD COLUMN due_date TEXT;
ALTER TABLE invoices ADD COLUMN subtotal_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN retainage_withheld_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN tax_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN amount_paid_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN balance_minor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN billing_period_end TEXT;
ALTER TABLE invoices ADD COLUMN posted INTEGER NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN source_invoice_id TEXT;
ALTER TABLE invoices ADD COLUMN tax_warning TEXT;

CREATE TABLE invoice_lines (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    invoice_id TEXT NOT NULL REFERENCES invoices (id),
    description TEXT NOT NULL,
    sov_line_id TEXT,
    quantity TEXT NOT NULL DEFAULT '1',
    amount_minor INTEGER NOT NULL DEFAULT 0,
    cost_code_id TEXT,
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
CREATE INDEX invoice_lines_invoice ON invoice_lines (invoice_id);

CREATE TABLE payments_received (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    invoice_id TEXT REFERENCES invoices (id),
    account_id TEXT NOT NULL,
    amount_minor INTEGER NOT NULL,
    received_date TEXT NOT NULL,
    method TEXT NOT NULL DEFAULT 'check' CHECK (method IN ('check', 'ach', 'card', 'cash', 'other')),
    reference TEXT NOT NULL DEFAULT '',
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
CREATE INDEX payments_received_account ON payments_received (account_id);

CREATE TABLE payment_allocations (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    payment_id TEXT NOT NULL REFERENCES payments_received (id),
    invoice_id TEXT NOT NULL REFERENCES invoices (id),
    amount_minor INTEGER NOT NULL,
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
CREATE INDEX payment_allocations_invoice ON payment_allocations (invoice_id);

CREATE TABLE schedule_of_values (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    contract_id TEXT,
    retainage_pct TEXT NOT NULL DEFAULT '0.10',
    stored_materials_retainage_pct TEXT,
    retainage_step_bp INTEGER NOT NULL DEFAULT 500,
    retainage_step_trigger_bp INTEGER NOT NULL DEFAULT 5000,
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
CREATE UNIQUE INDEX schedule_of_values_job_live ON schedule_of_values (company_id, job_id) WHERE deleted_at IS NULL;

CREATE TABLE sov_lines (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    sov_id TEXT NOT NULL REFERENCES schedule_of_values (id),
    item_no TEXT NOT NULL,
    description TEXT NOT NULL,
    scheduled_value_minor INTEGER NOT NULL DEFAULT 0,
    change_order_id TEXT,
    cost_code_id TEXT,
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
    proposal_id TEXT
);
CREATE INDEX sov_lines_sov ON sov_lines (sov_id, sort_order);

CREATE TABLE progress_applications (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    sov_id TEXT NOT NULL REFERENCES schedule_of_values (id),
    application_no INTEGER NOT NULL,
    period_to TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'submitted', 'approved', 'invoiced', 'void')),
    current_payment_due_minor INTEGER NOT NULL DEFAULT 0,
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
CREATE UNIQUE INDEX progress_applications_sov_no_live ON progress_applications (sov_id, application_no) WHERE deleted_at IS NULL;

CREATE TABLE progress_application_lines (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    application_id TEXT NOT NULL REFERENCES progress_applications (id),
    sov_line_id TEXT NOT NULL REFERENCES sov_lines (id),
    previous_completed_minor INTEGER NOT NULL DEFAULT 0,
    this_period_minor INTEGER NOT NULL DEFAULT 0,
    stored_materials_minor INTEGER NOT NULL DEFAULT 0,
    stored_installed_minor INTEGER NOT NULL DEFAULT 0,
    percent_complete TEXT NOT NULL DEFAULT '0',
    retainage_minor INTEGER NOT NULL DEFAULT 0,
    backup_attachment_id TEXT,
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
CREATE INDEX progress_application_lines_app ON progress_application_lines (application_id);

CREATE TABLE invoice_reminders (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    invoice_id TEXT NOT NULL REFERENCES invoices (id),
    days_overdue INTEGER NOT NULL DEFAULT 0,
    draft_text TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'queued')),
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
CREATE INDEX invoice_reminders_invoice ON invoice_reminders (invoice_id);
