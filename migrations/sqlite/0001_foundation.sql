-- Phase 0 foundation schema. Forward-only.
-- Standard sync columns (Section 3.1) and actor/approval columns (Section 3.1a) are present
-- on every synced business table from this first migration (G-14).

PRAGMA foreign_keys = ON;

CREATE TABLE companies (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL,
    name TEXT NOT NULL,
    legal_name TEXT,
    default_currency TEXT NOT NULL DEFAULT 'USD',
    time_zone TEXT NOT NULL,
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
    proposal_id TEXT,
    CHECK (id = company_id)
);

CREATE UNIQUE INDEX companies_name_live ON companies (name) WHERE deleted_at IS NULL;

CREATE TABLE branches (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    name TEXT NOT NULL,
    address_line1 TEXT,
    address_line2 TEXT,
    city TEXT,
    region TEXT,
    postal_code TEXT,
    country TEXT,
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

CREATE INDEX branches_company_id ON branches (company_id);
CREATE UNIQUE INDEX branches_company_name_live ON branches (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE devices (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    platform TEXT NOT NULL,
    created_at TEXT NOT NULL,
    last_seen_at TEXT NOT NULL,
    retired_at TEXT
);

CREATE TABLE local_users (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    display_name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('admin', 'office', 'field', 'viewer')),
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

CREATE INDEX local_users_company_id ON local_users (company_id);
CREATE UNIQUE INDEX local_users_company_name_live ON local_users (company_id, display_name) WHERE deleted_at IS NULL;

CREATE TABLE app_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE number_sequences (
    company_id TEXT NOT NULL REFERENCES companies (id),
    sequence_name TEXT NOT NULL,
    prefix TEXT NOT NULL DEFAULT '',
    next_value INTEGER NOT NULL,
    padding INTEGER NOT NULL DEFAULT 4,
    PRIMARY KEY (company_id, sequence_name)
);

-- audit_log reuses change_log: change_log is the permanent field-level history and audit backbone.
CREATE TABLE change_log (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id TEXT NOT NULL,
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    column_name TEXT NOT NULL,
    old_value TEXT,
    new_value TEXT,
    hlc_ts TEXT NOT NULL,
    device_id TEXT NOT NULL,
    user_id TEXT,
    changed_at TEXT NOT NULL,
    actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
    actor_id TEXT NOT NULL,
    proposal_id TEXT,
    approved_by TEXT,
    approved_at TEXT
);

CREATE INDEX change_log_company_row ON change_log (company_id, table_name, row_id);

CREATE TABLE sync_outbox (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id TEXT NOT NULL,
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    op TEXT NOT NULL CHECK (op IN ('insert', 'update', 'soft_delete', 'restore')),
    payload_json TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    device_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    pushed_at TEXT,
    attempts INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX sync_outbox_unpushed ON sync_outbox (pushed_at, seq);

CREATE TABLE sync_state (
    remote_id TEXT PRIMARY KEY,
    protocol_version INTEGER NOT NULL,
    last_pulled_cursor TEXT,
    last_pushed_outbox_seq INTEGER NOT NULL DEFAULT 0,
    last_sync_at TEXT
);

CREATE TABLE sync_conflicts (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL,
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    column_name TEXT NOT NULL,
    local_hlc TEXT NOT NULL,
    remote_hlc TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_at TEXT NOT NULL,
    resolved_at TEXT
);

CREATE TABLE tombstones (
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    company_id TEXT NOT NULL,
    deleted_at TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    device_id TEXT NOT NULL,
    PRIMARY KEY (table_name, row_id)
);

CREATE TABLE sync_devices (
    device_id TEXT PRIMARY KEY REFERENCES devices (id),
    acked_server_seq INTEGER NOT NULL DEFAULT 0,
    acked_tombstone_cursor TEXT,
    updated_at TEXT NOT NULL
);

-- Append-only: change_log rejects UPDATE and DELETE.
CREATE TRIGGER change_log_no_update BEFORE UPDATE ON change_log
BEGIN
    SELECT RAISE(ABORT, 'change_log is append-only');
END;

CREATE TRIGGER change_log_no_delete BEFORE DELETE ON change_log
BEGIN
    SELECT RAISE(ABORT, 'change_log is append-only');
END;

-- sync_outbox payload columns are immutable; only pushed_at and attempts may change.
CREATE TRIGGER sync_outbox_no_delete BEFORE DELETE ON sync_outbox
BEGIN
    SELECT RAISE(ABORT, 'sync_outbox is append-only');
END;

CREATE TRIGGER sync_outbox_bookkeeping_only BEFORE UPDATE ON sync_outbox
WHEN NEW.seq IS NOT OLD.seq
  OR NEW.company_id IS NOT OLD.company_id
  OR NEW.table_name IS NOT OLD.table_name
  OR NEW.row_id IS NOT OLD.row_id
  OR NEW.op IS NOT OLD.op
  OR NEW.payload_json IS NOT OLD.payload_json
  OR NEW.hlc_ts IS NOT OLD.hlc_ts
  OR NEW.device_id IS NOT OLD.device_id
  OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'sync_outbox payload columns are append-only');
END;
