-- Phase 5 change orders and lines.

CREATE TABLE change_orders (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  co_number TEXT NOT NULL,
  co_kind TEXT NOT NULL CHECK (co_kind IN ('client', 'internal')),
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'pending_approval', 'approved', 'rejected', 'void')),
  title TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  reason TEXT NOT NULL DEFAULT '',
  schedule_impact_days BIGINT NOT NULL DEFAULT 0,
  cost_impact_minor BIGINT NOT NULL DEFAULT 0,
  price_impact_minor BIGINT NOT NULL DEFAULT 0,
  submitted_at TIMESTAMPTZ ,
  approved_at TIMESTAMPTZ ,
  proposal_document_id UUID ,
  signed_document_version_id UUID ,
  shift_schedule BOOLEAN NOT NULL DEFAULT FALSE ,
  original_contract_value_minor BIGINT ,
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
CREATE INDEX change_orders_company_id ON change_orders (company_id);
CREATE INDEX change_orders_job ON change_orders (job_id);
CREATE UNIQUE INDEX change_orders_company_number_live ON change_orders (company_id, co_number) WHERE deleted_at IS NULL;

CREATE TABLE change_order_lines (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  change_order_id UUID NOT NULL REFERENCES change_orders (id),
  cost_code_id UUID ,
  description TEXT NOT NULL,
  quantity TEXT NOT NULL DEFAULT '1',
  unit TEXT NOT NULL DEFAULT 'ea',
  unit_cost_minor BIGINT NOT NULL DEFAULT 0,
  unit_price_minor BIGINT NOT NULL DEFAULT 0,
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
CREATE INDEX change_order_lines_company_id ON change_order_lines (company_id);
CREATE INDEX change_order_lines_co ON change_order_lines (change_order_id);

ALTER TABLE jobs ADD COLUMN original_contract_value_minor BIGINT;
