-- Phase 4 documents foundation: folders, documents, versions, payloads, branding, templates.

CREATE TABLE document_payloads (
  sha256 TEXT PRIMARY KEY,
  mime TEXT NOT NULL,
  size BIGINT NOT NULL,
  bytes BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE company_branding (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  logo_sha256 TEXT ,
  primary_color TEXT NOT NULL DEFAULT '#1F4E79',
  accent_color TEXT NOT NULL DEFAULT '#C45911',
  address_text TEXT NOT NULL DEFAULT '',
  license_numbers TEXT NOT NULL DEFAULT '',
  footer_text TEXT NOT NULL DEFAULT '',
  terms_text TEXT NOT NULL DEFAULT '',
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

CREATE UNIQUE INDEX company_branding_company_live ON company_branding (company_id) WHERE deleted_at IS NULL;

CREATE TABLE document_templates (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  name TEXT NOT NULL,
  template_kind TEXT NOT NULL CHECK (template_kind IN ('proposal', 'contract', 'change_order', 'sub_work_order', 'purchase_order', 'invoice')),
  body TEXT NOT NULL,
  version BIGINT NOT NULL DEFAULT 1,
  is_default BOOLEAN NOT NULL DEFAULT FALSE,
  detail_level TEXT ,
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

CREATE INDEX document_templates_company_kind ON document_templates (company_id, template_kind);

CREATE TABLE document_folders (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID REFERENCES jobs (id),
  parent_id UUID ,
  name TEXT NOT NULL,
  template_key TEXT ,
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

CREATE INDEX document_folders_company_job ON document_folders (company_id, job_id);

CREATE TABLE documents (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID REFERENCES jobs (id),
  folder_id UUID NOT NULL REFERENCES document_folders (id),
  title TEXT NOT NULL,
  doc_kind TEXT NOT NULL CHECK (doc_kind IN ('plan', 'permit', 'contract', 'proposal', 'photo', 'submittal', 'closeout', 'other')),
  current_version_id UUID ,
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

CREATE INDEX documents_company_folder ON documents (company_id, folder_id);
CREATE INDEX documents_company_job ON documents (company_id, job_id);

CREATE TABLE document_versions (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  document_id UUID NOT NULL REFERENCES documents (id),
  version_no BIGINT NOT NULL,
  blob_sha256 TEXT NOT NULL,
  file_name TEXT NOT NULL,
  mime TEXT NOT NULL,
  size BIGINT NOT NULL,
  created_by UUID ,
  note TEXT ,
  is_immutable BOOLEAN NOT NULL DEFAULT FALSE,
  extracted_text TEXT ,
  device_id UUID NOT NULL,
  hlc_ts TEXT NOT NULL,
  row_version BIGINT NOT NULL DEFAULT 1,
  created_at TIMESTAMPTZ NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL,
  deleted_at TIMESTAMPTZ ,
  updated_by UUID ,
  actor_type TEXT NOT NULL DEFAULT 'human' CHECK (actor_type IN ('human', 'agent', 'system')),
  actor_id UUID NOT NULL,
  approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
  proposal_id UUID 
);

CREATE UNIQUE INDEX document_versions_doc_no_live ON document_versions (document_id, version_no) WHERE deleted_at IS NULL;
CREATE INDEX document_versions_document ON document_versions (document_id);

CREATE TABLE print_jobs (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  document_version_id UUID ,
  title TEXT NOT NULL,
  printer_name TEXT ,
  copies BIGINT NOT NULL DEFAULT 1,
  page_range TEXT ,
  status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'printing', 'saved', 'failed', 'done')),
  output_path TEXT ,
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
