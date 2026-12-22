-- Phase 6 billing: invoices, payments, SOV, AIA applications, reminders.

ALTER TABLE invoices ADD COLUMN job_id UUID;
ALTER TABLE invoices ADD COLUMN account_id UUID;
ALTER TABLE invoices ADD COLUMN invoice_kind TEXT NOT NULL DEFAULT 'deposit';
ALTER TABLE invoices ADD COLUMN status TEXT NOT NULL DEFAULT 'draft';
ALTER TABLE invoices ADD COLUMN issue_date TIMESTAMPTZ;
ALTER TABLE invoices ADD COLUMN due_date TIMESTAMPTZ;
ALTER TABLE invoices ADD COLUMN subtotal_minor BIGINT NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN retainage_withheld_minor BIGINT NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN tax_minor BIGINT NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN amount_paid_minor BIGINT NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN balance_minor BIGINT NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN billing_period_end TIMESTAMPTZ;
ALTER TABLE invoices ADD COLUMN posted BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE invoices ADD COLUMN source_invoice_id UUID;
ALTER TABLE invoices ADD COLUMN tax_warning TEXT;

CREATE TABLE invoice_lines (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  invoice_id UUID NOT NULL REFERENCES invoices (id),
  description TEXT NOT NULL,
  sov_line_id UUID ,
  quantity TEXT NOT NULL DEFAULT '1',
  amount_minor BIGINT NOT NULL DEFAULT 0,
  cost_code_id UUID ,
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
CREATE INDEX invoice_lines_invoice ON invoice_lines (invoice_id);

CREATE TABLE payments_received (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  invoice_id UUID REFERENCES invoices (id),
  account_id UUID NOT NULL,
  amount_minor BIGINT NOT NULL,
  received_date TEXT NOT NULL,
  method TEXT NOT NULL DEFAULT 'check' CHECK (method IN ('check', 'ach', 'card', 'cash', 'other')),
  reference TEXT NOT NULL DEFAULT '',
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
CREATE INDEX payments_received_account ON payments_received (account_id);

CREATE TABLE payment_allocations (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  payment_id UUID NOT NULL REFERENCES payments_received (id),
  invoice_id UUID NOT NULL REFERENCES invoices (id),
  amount_minor BIGINT NOT NULL,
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
CREATE INDEX payment_allocations_invoice ON payment_allocations (invoice_id);

CREATE TABLE schedule_of_values (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  contract_id UUID ,
  retainage_pct TEXT NOT NULL DEFAULT '0.10',
  stored_materials_retainage_pct TEXT ,
  retainage_step_bp BIGINT NOT NULL DEFAULT 500,
  retainage_step_trigger_bp BIGINT NOT NULL DEFAULT 5000,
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
CREATE UNIQUE INDEX schedule_of_values_job_live ON schedule_of_values (company_id, job_id) WHERE deleted_at IS NULL;

CREATE TABLE sov_lines (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  sov_id UUID NOT NULL REFERENCES schedule_of_values (id),
  item_no TEXT NOT NULL,
  description TEXT NOT NULL,
  scheduled_value_minor BIGINT NOT NULL DEFAULT 0,
  change_order_id UUID ,
  cost_code_id UUID ,
  sort_order BIGINT NOT NULL DEFAULT 0,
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
CREATE INDEX sov_lines_sov ON sov_lines (sov_id, sort_order);

CREATE TABLE progress_applications (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  sov_id UUID NOT NULL REFERENCES schedule_of_values (id),
  application_no BIGINT NOT NULL,
  period_to TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'submitted', 'approved', 'invoiced', 'void')),
  current_payment_due_minor BIGINT NOT NULL DEFAULT 0,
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
CREATE UNIQUE INDEX progress_applications_sov_no_live ON progress_applications (sov_id, application_no) WHERE deleted_at IS NULL;

CREATE TABLE progress_application_lines (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  application_id UUID NOT NULL REFERENCES progress_applications (id),
  sov_line_id UUID NOT NULL REFERENCES sov_lines (id),
  previous_completed_minor BIGINT NOT NULL DEFAULT 0,
  this_period_minor BIGINT NOT NULL DEFAULT 0,
  stored_materials_minor BIGINT NOT NULL DEFAULT 0,
  stored_installed_minor BIGINT NOT NULL DEFAULT 0,
  percent_complete TEXT NOT NULL DEFAULT '0',
  retainage_minor BIGINT NOT NULL DEFAULT 0,
  backup_attachment_id UUID ,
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
CREATE INDEX progress_application_lines_app ON progress_application_lines (application_id);

CREATE TABLE invoice_reminders (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  invoice_id UUID NOT NULL REFERENCES invoices (id),
  days_overdue BIGINT NOT NULL DEFAULT 0,
  draft_text TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'queued')),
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
CREATE INDEX invoice_reminders_invoice ON invoice_reminders (invoice_id);
