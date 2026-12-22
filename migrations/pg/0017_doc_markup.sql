-- Phase 5 annotations, pin comments, photo pairs, and revision compare.

CREATE TABLE annotations (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  document_version_id UUID NOT NULL REFERENCES document_versions (id),
  page_index BIGINT NOT NULL DEFAULT 0,
  kind TEXT NOT NULL CHECK (kind IN ('arrow', 'rectangle', 'ellipse', 'freehand', 'text', 'callout', 'measurement', 'pin', 'photo_marker')),
  geometry_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  style_json JSONB NOT NULL DEFAULT '{}'::jsonb,
  text TEXT ,
  author_user_id UUID NOT NULL,
  status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved')),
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
CREATE INDEX annotations_company_id ON annotations (company_id);
CREATE INDEX annotations_version ON annotations (document_version_id);

CREATE TABLE annotation_comments (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  annotation_id UUID NOT NULL REFERENCES annotations (id),
  parent_id UUID REFERENCES annotation_comments (id),
  body TEXT NOT NULL,
  author_user_id UUID NOT NULL,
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
CREATE INDEX annotation_comments_company_id ON annotation_comments (company_id);
CREATE INDEX annotation_comments_annotation ON annotation_comments (annotation_id);

CREATE TABLE photo_pairs (
  id UUID PRIMARY KEY,
  company_id UUID NOT NULL REFERENCES companies (id),
  job_id UUID NOT NULL REFERENCES jobs (id),
  before_attachment_id UUID NOT NULL,
  after_attachment_id UUID NOT NULL,
  label TEXT NOT NULL DEFAULT '',
  phase_id UUID ,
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
CREATE INDEX photo_pairs_company_id ON photo_pairs (company_id);
CREATE INDEX photo_pairs_job ON photo_pairs (job_id);
