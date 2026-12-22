-- Phase 0 foundation schema. Forward-only.
-- Standard sync columns (Section 3.1) and actor/approval columns (Section 3.1a) are present
-- on every synced business table from this first migration (G-14).

CREATE TABLE companies (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL,
  name TEXT NOT NULL,
  legal_name TEXT ,
  default_currency TEXT NOT NULL DEFAULT 'USD',
  time_zone TEXT NOT NULL,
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
  proposal_id UUID ,
    CHECK (id = company_id)
);

CREATE UNIQUE INDEX companies_name_live ON companies (name) WHERE deleted_at IS NULL;

CREATE TABLE branches (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  address_line1 TEXT ,
  address_line2 TEXT ,
  city TEXT ,
  region TEXT ,
  postal_code TEXT ,
  country TEXT ,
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

CREATE INDEX branches_company_id ON branches (company_id);
CREATE UNIQUE INDEX branches_company_name_live ON branches (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE devices (
  id UUID PRIMARY KEY,
  label TEXT NOT NULL,
  platform TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL,
  last_seen_at TIMESTAMPTZ NOT NULL,
  retired_at TIMESTAMPTZ 
);

CREATE TABLE local_users (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  display_name TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('admin', 'office', 'field', 'viewer')),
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

CREATE INDEX local_users_company_id ON local_users (company_id);
CREATE UNIQUE INDEX local_users_company_name_live ON local_users (company_id, display_name) WHERE deleted_at IS NULL;

CREATE TABLE app_meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE number_sequences (
  company_id UUID NOT NULL REFERENCES companies (id),
  sequence_name TEXT NOT NULL,
  prefix TEXT NOT NULL DEFAULT '',
  next_value BIGINT NOT NULL,
  padding BIGINT NOT NULL DEFAULT 4,
    PRIMARY KEY (company_id, sequence_name)
);

-- audit_log reuses change_log: change_log is the permanent field-level history and audit backbone.
CREATE TABLE change_log (
  seq BIGSERIAL PRIMARY KEY,
  company_id UUID NOT NULL,
  table_name TEXT NOT NULL,
  row_id TEXT NOT NULL,
  column_name TEXT NOT NULL,
  old_value TEXT ,
  new_value TEXT ,
  hlc_ts TEXT NOT NULL,
  device_id UUID NOT NULL,
  user_id UUID ,
  changed_at TIMESTAMPTZ NOT NULL,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  proposal_id UUID ,
  approved_by UUID ,
  approved_at TIMESTAMPTZ 
);

CREATE INDEX change_log_company_row ON change_log (company_id, table_name, row_id);

CREATE TABLE sync_outbox (
  seq BIGSERIAL PRIMARY KEY,
  company_id UUID NOT NULL,
  table_name TEXT NOT NULL,
  row_id TEXT NOT NULL,
  op TEXT NOT NULL CHECK (op IN ('insert', 'update', 'soft_delete', 'restore')),
  payload_json JSONB NOT NULL,
  hlc_ts TEXT NOT NULL,
  device_id UUID NOT NULL,
  created_at TIMESTAMPTZ NOT NULL,
  pushed_at TIMESTAMPTZ ,
  attempts BIGINT NOT NULL DEFAULT 0
);

CREATE INDEX sync_outbox_unpushed ON sync_outbox (pushed_at, seq);

CREATE TABLE sync_state (
  remote_id UUID PRIMARY KEY,
  protocol_version BIGINT NOT NULL,
  last_pulled_cursor TEXT ,
  last_pushed_outbox_seq BIGINT NOT NULL DEFAULT 0,
  last_sync_at TIMESTAMPTZ 
);

CREATE TABLE sync_conflicts (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL,
  table_name TEXT NOT NULL,
  row_id TEXT NOT NULL,
  column_name TEXT NOT NULL,
  local_hlc TEXT NOT NULL,
  remote_hlc TEXT NOT NULL,
  reason TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL,
  resolved_at TIMESTAMPTZ 
);

CREATE TABLE tombstones (
  table_name TEXT NOT NULL,
  row_id TEXT NOT NULL,
  company_id UUID NOT NULL,
  deleted_at TIMESTAMPTZ NOT NULL,
  hlc_ts TEXT NOT NULL,
  device_id UUID NOT NULL,
    PRIMARY KEY (table_name, row_id)
);

CREATE TABLE sync_devices (
  device_id UUID PRIMARY KEY REFERENCES devices (id),
  acked_server_seq BIGINT NOT NULL DEFAULT 0,
  acked_tombstone_cursor TEXT ,
  updated_at TIMESTAMPTZ NOT NULL
);

-- Append-only: change_log rejects UPDATE and DELETE.
CREATE OR REPLACE FUNCTION change_log_no_update_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'change_log is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER change_log_no_update BEFORE UPDATE ON change_log
FOR EACH ROW EXECUTE FUNCTION change_log_no_update_fn();


CREATE OR REPLACE FUNCTION change_log_no_delete_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'change_log is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER change_log_no_delete BEFORE DELETE ON change_log
FOR EACH ROW EXECUTE FUNCTION change_log_no_delete_fn();


-- sync_outbox payload columns are immutable; only pushed_at and attempts may change.
CREATE OR REPLACE FUNCTION sync_outbox_no_delete_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'sync_outbox is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER sync_outbox_no_delete BEFORE DELETE ON sync_outbox
FOR EACH ROW EXECUTE FUNCTION sync_outbox_no_delete_fn();


CREATE OR REPLACE FUNCTION sync_outbox_bookkeeping_only_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'sync_outbox payload columns are append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER sync_outbox_bookkeeping_only BEFORE UPDATE ON sync_outbox
FOR EACH ROW WHEN (NEW.seq IS DISTINCT FROM OLD.seq
  OR NEW.company_id IS DISTINCT FROM OLD.company_id
  OR NEW.table_name IS DISTINCT FROM OLD.table_name
  OR NEW.row_id IS DISTINCT FROM OLD.row_id
  OR NEW.op IS DISTINCT FROM OLD.op
  OR NEW.payload_json IS DISTINCT FROM OLD.payload_json
  OR NEW.hlc_ts IS DISTINCT FROM OLD.hlc_ts
  OR NEW.device_id IS DISTINCT FROM OLD.device_id
  OR NEW.created_at IS DISTINCT FROM OLD.created_at) EXECUTE FUNCTION sync_outbox_bookkeeping_only_fn();
