-- Phase 9 bidirectional sync storage. Forward-only.

ALTER TABLE change_log ADD COLUMN origin TEXT NOT NULL DEFAULT 'local';

ALTER TABLE sync_conflicts ADD COLUMN local_value TEXT;
ALTER TABLE sync_conflicts ADD COLUMN remote_value TEXT;
ALTER TABLE sync_conflicts ADD COLUMN status TEXT NOT NULL DEFAULT 'open';
ALTER TABLE sync_conflicts ADD COLUMN resolution TEXT;
ALTER TABLE sync_conflicts ADD COLUMN resolved_by TEXT;
ALTER TABLE sync_conflicts ADD COLUMN device_id TEXT;
ALTER TABLE sync_conflicts ADD COLUMN hlc_ts TEXT;
ALTER TABLE sync_conflicts ADD COLUMN row_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE sync_conflicts ADD COLUMN updated_at TEXT;
ALTER TABLE sync_conflicts ADD COLUMN deleted_at TEXT;
ALTER TABLE sync_conflicts ADD COLUMN created_by TEXT;
ALTER TABLE sync_conflicts ADD COLUMN updated_by TEXT;
ALTER TABLE sync_conflicts ADD COLUMN actor_type TEXT NOT NULL DEFAULT 'human';
ALTER TABLE sync_conflicts ADD COLUMN actor_id TEXT;
ALTER TABLE sync_conflicts ADD COLUMN approval_status TEXT NOT NULL DEFAULT 'approved';
ALTER TABLE sync_conflicts ADD COLUMN proposal_id TEXT;

CREATE TABLE server_changes (
    server_seq INTEGER PRIMARY KEY AUTOINCREMENT,
    company_id TEXT NOT NULL,
    change_id TEXT NOT NULL UNIQUE,
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    op TEXT NOT NULL,
    fields_json TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    device_id TEXT NOT NULL,
    actor_user_id TEXT,
    received_at TEXT NOT NULL
);
CREATE INDEX server_changes_company_seq ON server_changes (company_id, server_seq);

CREATE TABLE row_field_versions (
    company_id TEXT NOT NULL,
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    column_name TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    device_id TEXT NOT NULL,
    PRIMARY KEY (company_id, table_name, row_id, column_name)
);

CREATE TABLE parked_deltas (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL,
    change_id TEXT NOT NULL,
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE sync_metrics (
    company_id TEXT NOT NULL,
    device_id TEXT NOT NULL,
    pushes INTEGER NOT NULL DEFAULT 0,
    pulls INTEGER NOT NULL DEFAULT 0,
    conflicts INTEGER NOT NULL DEFAULT 0,
    rejected INTEGER NOT NULL DEFAULT 0,
    last_server_seq INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (company_id, device_id)
);

CREATE TABLE blob_uploads (
    sha256 TEXT PRIMARY KEY,
    company_id TEXT NOT NULL,
    received_bytes INTEGER NOT NULL DEFAULT 0,
    total_bytes INTEGER NOT NULL DEFAULT 0,
    complete INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

CREATE TABLE clock_overrides (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL,
    device_id TEXT NOT NULL,
    change_id TEXT NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('accept', 'rebase')),
    actor_user_id TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE migration_jobs (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL,
    device_id TEXT NOT NULL,
    status TEXT NOT NULL,
    cursor_table TEXT,
    cursor_row TEXT,
    uploaded_rows INTEGER NOT NULL DEFAULT 0,
    checksum_json TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE device_cursors (
    device_id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL,
    acked_server_seq INTEGER NOT NULL DEFAULT 0,
    retired_at TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE purge_watermarks (
    company_id TEXT PRIMARY KEY,
    server_seq INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

CREATE TABLE proposal_decisions (
    proposal_id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL,
    decision TEXT NOT NULL,
    decided_by TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    applied INTEGER NOT NULL DEFAULT 0
);

CREATE TRIGGER server_changes_no_update BEFORE UPDATE ON server_changes
BEGIN
    SELECT RAISE(ABORT, 'server_changes is append-only');
END;

CREATE TRIGGER server_changes_no_delete BEFORE DELETE ON server_changes
BEGIN
    SELECT RAISE(ABORT, 'server_changes is append-only');
END;
