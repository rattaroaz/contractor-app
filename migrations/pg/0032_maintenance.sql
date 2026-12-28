-- Tombstone purge, standalone outbox archive, and resumable blob uploads.

CREATE TABLE IF NOT EXISTS sync_outbox_archive (
    seq BIGINT PRIMARY KEY,
    company_id UUID NOT NULL,
    table_name TEXT NOT NULL,
    row_id TEXT NOT NULL,
    op TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    device_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    archived_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS blob_upload_sessions (
    sha256 TEXT PRIMARY KEY,
    received_bytes BIGINT NOT NULL DEFAULT 0,
    total_bytes BIGINT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS maintenance_log (
    id UUID PRIMARY KEY,
    company_id UUID NOT NULL,
    action TEXT NOT NULL,
    detail_json TEXT NOT NULL,
    actor_id TEXT NOT NULL,
    created_at TEXT NOT NULL
);
