-- Phase 4 customer proposals, options, allowances, exclusions, milestones, contracts, clauses.

CREATE TABLE client_proposals (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  estimate_id UUID NOT NULL REFERENCES estimates (id),
  estimate_version BIGINT NOT NULL,
  proposal_number TEXT NOT NULL,
  version BIGINT NOT NULL DEFAULT 1,
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'sent', 'viewed', 'accepted', 'declined', 'expired', 'superseded')),
  detail_level TEXT NOT NULL DEFAULT 'itemized' CHECK (detail_level IN ('lump_sum', 'phase', 'itemized')),
  template_id UUID ,
  valid_until TIMESTAMPTZ ,
  subtotal_minor BIGINT NOT NULL DEFAULT 0,
  tax_minor BIGINT NOT NULL DEFAULT 0,
  total_minor BIGINT NOT NULL DEFAULT 0,
  selected_options_total_minor BIGINT NOT NULL DEFAULT 0,
  currency TEXT NOT NULL DEFAULT 'USD',
  intro_text TEXT NOT NULL DEFAULT '',
  terms_text TEXT NOT NULL DEFAULT '',
  sent_at TIMESTAMPTZ ,
  decided_at TIMESTAMPTZ ,
  custom_values JSONB NOT NULL DEFAULT '{}'::jsonb,
  snapshot_json JSONB ,
  snapshot_document_id UUID ,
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

CREATE UNIQUE INDEX client_proposals_company_number_version_live
    ON client_proposals (company_id, proposal_number, version) WHERE deleted_at IS NULL;
CREATE INDEX client_proposals_job ON client_proposals (job_id);
CREATE INDEX client_proposals_estimate ON client_proposals (estimate_id);

CREATE TABLE client_proposal_lines (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  proposal_id UUID NOT NULL REFERENCES client_proposals (id),
  section_name TEXT NOT NULL DEFAULT '',
  description TEXT NOT NULL,
  quantity TEXT NOT NULL DEFAULT '1',
  unit TEXT NOT NULL DEFAULT 'ea',
  unit_price_minor BIGINT NOT NULL DEFAULT 0,
  extended_price_minor BIGINT NOT NULL DEFAULT 0,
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
  proposal_id_agent TEXT 
);

CREATE INDEX client_proposal_lines_proposal ON client_proposal_lines (proposal_id);

CREATE TABLE client_proposal_options (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  proposal_id UUID NOT NULL REFERENCES client_proposals (id),
  estimate_option_id UUID ,
  name TEXT NOT NULL,
  description TEXT ,
  price_minor BIGINT NOT NULL DEFAULT 0,
  is_selected BOOLEAN NOT NULL DEFAULT FALSE,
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
  proposal_id_agent TEXT 
);

CREATE INDEX client_proposal_options_proposal ON client_proposal_options (proposal_id);

CREATE TABLE client_proposal_allowances (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  proposal_id UUID NOT NULL REFERENCES client_proposals (id),
  name TEXT NOT NULL,
  amount_minor BIGINT NOT NULL DEFAULT 0,
  notes TEXT ,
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
  proposal_id_agent TEXT 
);

CREATE TABLE client_proposal_exclusions (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  proposal_id UUID NOT NULL REFERENCES client_proposals (id),
  text TEXT NOT NULL,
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
  proposal_id_agent TEXT 
);

CREATE TABLE payment_schedules (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  proposal_id UUID REFERENCES client_proposals (id),
  contract_id UUID ,
  name TEXT NOT NULL,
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
  proposal_id_agent TEXT 
);

CREATE TABLE payment_milestones (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  schedule_id UUID NOT NULL REFERENCES payment_schedules (id),
  proposal_id UUID ,
  contract_id UUID ,
  name TEXT NOT NULL,
  sequence BIGINT NOT NULL DEFAULT 0,
  amount_kind TEXT NOT NULL CHECK (amount_kind IN ('fixed', 'percent')),
  amount_minor BIGINT ,
  percent TEXT ,
  trigger TEXT NOT NULL CHECK (trigger IN ('on_signing', 'on_start', 'phase_complete', 'on_completion', 'date')),
  due_date TIMESTAMPTZ ,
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
  proposal_id_agent TEXT 
);

CREATE INDEX payment_milestones_schedule ON payment_milestones (schedule_id);

CREATE TABLE contracts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  proposal_id UUID NOT NULL REFERENCES client_proposals (id),
  contract_number TEXT NOT NULL,
  version BIGINT NOT NULL DEFAULT 1,
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'sent', 'signed', 'cancelled')),
  contract_value_minor BIGINT NOT NULL DEFAULT 0,
  currency TEXT NOT NULL DEFAULT 'USD',
  template_id UUID ,
  terms_snapshot TEXT NOT NULL DEFAULT '',
  signed_at TIMESTAMPTZ ,
  signed_document_id UUID ,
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
  proposal_id_agent TEXT 
);

CREATE UNIQUE INDEX contracts_company_number_version_live
    ON contracts (company_id, contract_number, version) WHERE deleted_at IS NULL;

CREATE TABLE contract_clauses (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  body TEXT NOT NULL,
  applies_to TEXT NOT NULL DEFAULT 'general',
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

CREATE TABLE contract_clause_inclusions (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  contract_id UUID NOT NULL REFERENCES contracts (id),
  clause_id UUID NOT NULL REFERENCES contract_clauses (id),
  included BIGINT NOT NULL DEFAULT 1,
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

CREATE TABLE deposit_invoice_drafts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  contract_id UUID NOT NULL REFERENCES contracts (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  invoice_id UUID ,
  milestone_id UUID ,
  amount_minor BIGINT NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'consumed')),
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

CREATE UNIQUE INDEX deposit_invoice_drafts_contract_live
    ON deposit_invoice_drafts (contract_id) WHERE deleted_at IS NULL;
