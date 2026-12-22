-- Phase 1: blobs, attachments, backup catalog, and proposal provenance.

CREATE TABLE blobs (
    sha256 TEXT PRIMARY KEY,
    size INTEGER NOT NULL,
    mime TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE attachments (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    owner_table TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    blob_sha256 TEXT NOT NULL REFERENCES blobs (sha256),
    file_name TEXT NOT NULL,
    kind TEXT NOT NULL,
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

CREATE INDEX attachments_company_owner ON attachments (company_id, owner_table, owner_id);
CREATE INDEX attachments_blob ON attachments (blob_sha256);

CREATE TABLE backup_catalog (
    id TEXT PRIMARY KEY,
    created_at TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('manual', 'scheduled', 'pre_migrate', 'pre_restore', 'safety')),
    db_sha256 TEXT NOT NULL,
    blob_count INTEGER NOT NULL,
    path TEXT NOT NULL,
    manifest_json TEXT NOT NULL
);

ALTER TABLE agent_proposals ADD COLUMN provenance_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE agent_proposals ADD COLUMN untrusted_content INTEGER NOT NULL DEFAULT 0;
ALTER TABLE agent_proposals ADD COLUMN reversible INTEGER NOT NULL DEFAULT 1;
