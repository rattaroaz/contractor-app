-- Phase 4 e-signatures, consent, device hash, and append-only audit.

CREATE TABLE signature_requests (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  document_version_id UUID NOT NULL REFERENCES document_versions (id),
  subject_table TEXT NOT NULL,
  subject_id TEXT NOT NULL,
  signer_name TEXT NOT NULL,
  signer_email TEXT NOT NULL DEFAULT '',
  signer_role TEXT NOT NULL CHECK (signer_role IN ('client', 'contractor', 'sub')),
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'signed', 'declined', 'voided')),
  requested_at TIMESTAMPTZ NOT NULL,
  completed_at TIMESTAMPTZ ,
  signed_document_version_id UUID ,
  signed_sha256 TEXT ,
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

CREATE INDEX signature_requests_subject ON signature_requests (subject_table, subject_id);

CREATE TABLE signatures (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  signature_request_id UUID NOT NULL REFERENCES signature_requests (id),
  method TEXT NOT NULL CHECK (method IN ('drawn', 'typed', 'certificate')),
  signature_image_blob TEXT ,
  typed_name TEXT ,
  signed_at TIMESTAMPTZ NOT NULL,
  device_id_used TEXT NOT NULL,
  device_hash TEXT NOT NULL,
  ip_address TEXT ,
  consent_text_version TEXT NOT NULL,
  document_sha256_before TEXT NOT NULL,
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

CREATE TABLE signature_events (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  signature_request_id UUID NOT NULL REFERENCES signature_requests (id),
  event_kind TEXT NOT NULL CHECK (event_kind IN ('created', 'viewed', 'signed', 'declined', 'voided')),
  actor_label TEXT NOT NULL,
  occurred_at TIMESTAMPTZ NOT NULL,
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

CREATE OR REPLACE FUNCTION signature_events_no_update_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'signature_events is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER signature_events_no_update BEFORE UPDATE ON signature_events
FOR EACH ROW EXECUTE FUNCTION signature_events_no_update_fn();

CREATE OR REPLACE FUNCTION signature_events_no_delete_fn() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'signature_events is append-only';
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER signature_events_no_delete BEFORE DELETE ON signature_events
FOR EACH ROW EXECUTE FUNCTION signature_events_no_delete_fn();


CREATE TABLE install_identity (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
