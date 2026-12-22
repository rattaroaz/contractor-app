-- Phase 9 bidirectional sync storage for PostgreSQL.

ALTER TABLE change_log ADD COLUMN IF NOT EXISTS origin TEXT NOT NULL DEFAULT 'local';

ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS local_value TEXT;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS remote_value TEXT;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS status TEXT NOT NULL DEFAULT 'open';
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS resolution TEXT;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS resolved_by TEXT;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS device_id TEXT;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS hlc_ts TEXT;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS row_version BIGINT NOT NULL DEFAULT 1;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS deleted_at TIMESTAMPTZ;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS created_by TEXT;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS updated_by TEXT;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS actor_type TEXT NOT NULL DEFAULT 'human';
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS actor_id TEXT;
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS approval_status TEXT NOT NULL DEFAULT 'approved';
ALTER TABLE sync_conflicts ADD COLUMN IF NOT EXISTS proposal_id TEXT;

CREATE TABLE IF NOT EXISTS server_changes (
    server_seq BIGSERIAL PRIMARY KEY,
    company_id UUID NOT NULL,
    change_id UUID NOT NULL UNIQUE,
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    op TEXT NOT NULL,
    fields_json JSONB NOT NULL,
    hlc_ts TEXT NOT NULL,
    device_id TEXT NOT NULL,
    actor_user_id TEXT,
    received_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX IF NOT EXISTS server_changes_company_seq ON server_changes (company_id, server_seq);

CREATE TABLE IF NOT EXISTS row_field_versions (
    company_id UUID NOT NULL,
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    column_name TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    device_id TEXT NOT NULL,
    PRIMARY KEY (company_id, table_name, row_id, column_name)
);

CREATE TABLE IF NOT EXISTS parked_deltas (
    id UUID PRIMARY KEY,
    company_id UUID NOT NULL,
    change_id TEXT NOT NULL,
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    payload_json JSONB NOT NULL,
    reason TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS sync_metrics (
    company_id UUID NOT NULL,
    device_id TEXT NOT NULL,
    pushes BIGINT NOT NULL DEFAULT 0,
    pulls BIGINT NOT NULL DEFAULT 0,
    conflicts BIGINT NOT NULL DEFAULT 0,
    rejected BIGINT NOT NULL DEFAULT 0,
    last_server_seq BIGINT NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (company_id, device_id)
);

CREATE TABLE IF NOT EXISTS blob_uploads (
    sha256 TEXT PRIMARY KEY,
    company_id UUID NOT NULL,
    received_bytes BIGINT NOT NULL DEFAULT 0,
    total_bytes BIGINT NOT NULL DEFAULT 0,
    complete BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS clock_overrides (
    id UUID PRIMARY KEY,
    company_id UUID NOT NULL,
    device_id TEXT NOT NULL,
    change_id TEXT NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('accept', 'rebase')),
    actor_user_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS migration_jobs (
    id UUID PRIMARY KEY,
    company_id UUID NOT NULL,
    device_id TEXT NOT NULL,
    status TEXT NOT NULL,
    cursor_table TEXT,
    cursor_row TEXT,
    uploaded_rows BIGINT NOT NULL DEFAULT 0,
    checksum_json JSONB,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS device_cursors (
    device_id TEXT PRIMARY KEY,
    company_id UUID NOT NULL,
    acked_server_seq BIGINT NOT NULL DEFAULT 0,
    retired_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS purge_watermarks (
    company_id UUID PRIMARY KEY,
    server_seq BIGINT NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE IF NOT EXISTS proposal_decisions (
    proposal_id TEXT PRIMARY KEY,
    company_id UUID NOT NULL,
    decision TEXT NOT NULL,
    decided_by TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    applied BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE OR REPLACE FUNCTION reject_append_only() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION '% is append-only', TG_TABLE_NAME;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS server_changes_no_update ON server_changes;
CREATE TRIGGER server_changes_no_update BEFORE UPDATE OR DELETE ON server_changes
FOR EACH ROW EXECUTE FUNCTION reject_append_only();

ALTER TABLE server_changes ENABLE ROW LEVEL SECURITY;
ALTER TABLE server_changes FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation ON server_changes;
CREATE POLICY tenant_isolation ON server_changes USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);

ALTER TABLE row_field_versions ENABLE ROW LEVEL SECURITY;
ALTER TABLE row_field_versions FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation ON row_field_versions;
CREATE POLICY tenant_isolation ON row_field_versions USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);

ALTER TABLE parked_deltas ENABLE ROW LEVEL SECURITY;
ALTER TABLE parked_deltas FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation ON parked_deltas;
CREATE POLICY tenant_isolation ON parked_deltas USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);

ALTER TABLE sync_metrics ENABLE ROW LEVEL SECURITY;
ALTER TABLE sync_metrics FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation ON sync_metrics;
CREATE POLICY tenant_isolation ON sync_metrics USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);

ALTER TABLE blob_uploads ENABLE ROW LEVEL SECURITY;
ALTER TABLE blob_uploads FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation ON blob_uploads;
CREATE POLICY tenant_isolation ON blob_uploads USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);

ALTER TABLE clock_overrides ENABLE ROW LEVEL SECURITY;
ALTER TABLE clock_overrides FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation ON clock_overrides;
CREATE POLICY tenant_isolation ON clock_overrides USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);

ALTER TABLE migration_jobs ENABLE ROW LEVEL SECURITY;
ALTER TABLE migration_jobs FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation ON migration_jobs;
CREATE POLICY tenant_isolation ON migration_jobs USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);

ALTER TABLE proposal_decisions ENABLE ROW LEVEL SECURITY;
ALTER TABLE proposal_decisions FORCE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS tenant_isolation ON proposal_decisions;
CREATE POLICY tenant_isolation ON proposal_decisions USING (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid) WITH CHECK (company_id = NULLIF(current_setting('app.company_id', true), '')::uuid);
