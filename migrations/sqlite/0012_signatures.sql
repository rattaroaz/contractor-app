-- Phase 4 e-signatures, consent, device hash, and append-only audit.

CREATE TABLE signature_requests (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    document_version_id TEXT NOT NULL REFERENCES document_versions (id),
    subject_table TEXT NOT NULL,
    subject_id TEXT NOT NULL,
    signer_name TEXT NOT NULL,
    signer_email TEXT NOT NULL DEFAULT '',
    signer_role TEXT NOT NULL CHECK (signer_role IN ('client', 'contractor', 'sub')),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'signed', 'declined', 'voided')),
    requested_at TEXT NOT NULL,
    completed_at TEXT,
    signed_document_version_id TEXT,
    signed_sha256 TEXT,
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

CREATE INDEX signature_requests_subject ON signature_requests (subject_table, subject_id);

CREATE TABLE signatures (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    signature_request_id TEXT NOT NULL REFERENCES signature_requests (id),
    method TEXT NOT NULL CHECK (method IN ('drawn', 'typed', 'certificate')),
    signature_image_blob TEXT,
    typed_name TEXT,
    signed_at TEXT NOT NULL,
    device_id_used TEXT NOT NULL,
    device_hash TEXT NOT NULL,
    ip_address TEXT,
    consent_text_version TEXT NOT NULL,
    document_sha256_before TEXT NOT NULL,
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

CREATE TABLE signature_events (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    signature_request_id TEXT NOT NULL REFERENCES signature_requests (id),
    event_kind TEXT NOT NULL CHECK (event_kind IN ('created', 'viewed', 'signed', 'declined', 'voided')),
    actor_label TEXT NOT NULL,
    occurred_at TEXT NOT NULL,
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

CREATE TRIGGER signature_events_no_update BEFORE UPDATE ON signature_events
BEGIN
    SELECT RAISE(ABORT, 'signature_events is append-only');
END;
CREATE TRIGGER signature_events_no_delete BEFORE DELETE ON signature_events
BEGIN
    SELECT RAISE(ABORT, 'signature_events is append-only');
END;

CREATE TABLE install_identity (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
