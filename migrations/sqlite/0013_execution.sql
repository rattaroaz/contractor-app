-- Phase 5 job execution: phases, checklists, daily logs, punch, warranty, RFIs, submittals, notes, colors.

CREATE TABLE job_phases (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'not_started' CHECK (status IN ('not_started', 'in_progress', 'blocked', 'done')),
    planned_start TEXT,
    planned_end TEXT,
    actual_start TEXT,
    actual_end TEXT,
    percent_complete INTEGER NOT NULL DEFAULT 0,
    cost_code_id TEXT,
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
CREATE INDEX job_phases_company_id ON job_phases (company_id);
CREATE INDEX job_phases_job_id ON job_phases (job_id);

CREATE TABLE checklist_templates (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    name TEXT NOT NULL,
    trade TEXT,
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
CREATE INDEX checklist_templates_company_id ON checklist_templates (company_id);
CREATE UNIQUE INDEX checklist_templates_company_name_live ON checklist_templates (company_id, name) WHERE deleted_at IS NULL;

CREATE TABLE checklist_template_items (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    template_id TEXT NOT NULL REFERENCES checklist_templates (id),
    text TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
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
CREATE INDEX checklist_template_items_company_id ON checklist_template_items (company_id);
CREATE INDEX checklist_template_items_template ON checklist_template_items (template_id);

CREATE TABLE job_checklist_items (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    phase_id TEXT REFERENCES job_phases (id),
    text TEXT NOT NULL,
    is_done INTEGER NOT NULL DEFAULT 0 CHECK (is_done IN (0, 1)),
    done_by TEXT,
    done_at TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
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
CREATE INDEX job_checklist_items_company_id ON job_checklist_items (company_id);
CREATE INDEX job_checklist_items_job ON job_checklist_items (job_id);

CREATE TABLE daily_logs (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    log_date TEXT NOT NULL,
    weather_summary TEXT,
    temperature_high TEXT,
    temperature_low TEXT,
    precipitation TEXT,
    weather_provider TEXT,
    crew_headcount INTEGER NOT NULL DEFAULT 0,
    work_completed TEXT NOT NULL DEFAULT '',
    delays TEXT NOT NULL DEFAULT '',
    safety_notes TEXT NOT NULL DEFAULT '',
    author_user_id TEXT NOT NULL,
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
CREATE INDEX daily_logs_company_id ON daily_logs (company_id);
CREATE INDEX daily_logs_job ON daily_logs (job_id);
CREATE UNIQUE INDEX daily_logs_job_date_author_live ON daily_logs (job_id, log_date, author_user_id) WHERE deleted_at IS NULL;

CREATE TABLE daily_log_photos (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    daily_log_id TEXT NOT NULL REFERENCES daily_logs (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    blob_sha256 TEXT NOT NULL,
    phase_id TEXT REFERENCES job_phases (id),
    caption TEXT NOT NULL DEFAULT '',
    file_name TEXT NOT NULL DEFAULT 'photo.png',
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
CREATE INDEX daily_log_photos_company_id ON daily_log_photos (company_id);
CREATE INDEX daily_log_photos_log ON daily_log_photos (daily_log_id);

CREATE TABLE punch_items (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    location TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL,
    assigned_to_kind TEXT NOT NULL DEFAULT 'user' CHECK (assigned_to_kind IN ('user', 'sub')),
    assigned_to_id TEXT,
    due_date TEXT,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'ready_for_review', 'closed')),
    photo_sha256 TEXT,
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
CREATE INDEX punch_items_company_id ON punch_items (company_id);
CREATE INDEX punch_items_job ON punch_items (job_id);

CREATE TABLE warranty_tickets (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    reported_by_contact_id TEXT,
    reported_at TEXT NOT NULL,
    description TEXT NOT NULL,
    warranty_expires_on TEXT,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'in_progress', 'resolved', 'closed')),
    resolution TEXT,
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
CREATE INDEX warranty_tickets_company_id ON warranty_tickets (company_id);
CREATE INDEX warranty_tickets_job ON warranty_tickets (job_id);

CREATE TABLE rfis (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    rfi_number TEXT NOT NULL,
    subject TEXT NOT NULL,
    question TEXT NOT NULL,
    asked_to_contact_id TEXT,
    due_date TEXT,
    answer TEXT,
    answered_at TEXT,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('draft', 'open', 'answered', 'closed')),
    cost_impact INTEGER NOT NULL DEFAULT 0 CHECK (cost_impact IN (0, 1)),
    schedule_impact INTEGER NOT NULL DEFAULT 0 CHECK (schedule_impact IN (0, 1)),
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
CREATE INDEX rfis_company_id ON rfis (company_id);
CREATE INDEX rfis_job ON rfis (job_id);
CREATE UNIQUE INDEX rfis_company_number_live ON rfis (company_id, rfi_number) WHERE deleted_at IS NULL;

CREATE TABLE submittals (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    submittal_number TEXT NOT NULL,
    spec_section TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL,
    submitted_by TEXT,
    reviewer_contact_id TEXT,
    due_date TEXT,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'submitted', 'approved', 'approved_as_noted', 'revise_resubmit', 'rejected')),
    revision INTEGER NOT NULL DEFAULT 1,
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
CREATE INDEX submittals_company_id ON submittals (company_id);
CREATE INDEX submittals_job ON submittals (job_id);
CREATE UNIQUE INDEX submittals_company_number_live ON submittals (company_id, submittal_number) WHERE deleted_at IS NULL;

CREATE TABLE job_notes (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    is_pinned INTEGER NOT NULL DEFAULT 0 CHECK (is_pinned IN (0, 1)),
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
CREATE INDEX job_notes_company_id ON job_notes (company_id);
CREATE INDEX job_notes_job ON job_notes (job_id);

CREATE TABLE color_schedules (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    area TEXT NOT NULL,
    surface TEXT NOT NULL DEFAULT '',
    manufacturer TEXT NOT NULL DEFAULT '',
    color_name TEXT NOT NULL,
    color_code TEXT NOT NULL DEFAULT '',
    sheen TEXT NOT NULL DEFAULT '',
    product TEXT NOT NULL DEFAULT '',
    coats INTEGER NOT NULL DEFAULT 1,
    approved_by_contact_id TEXT,
    approved_at TEXT,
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
CREATE INDEX color_schedules_company_id ON color_schedules (company_id);
CREATE INDEX color_schedules_job ON color_schedules (job_id);
