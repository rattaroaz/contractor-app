-- Phase 5 subcontractors, compliance, work orders, bids, lien waivers, notices, retainage, and pay runs.

ALTER TABLE vendors ADD COLUMN trades TEXT;
ALTER TABLE vendors ADD COLUMN preferred_status TEXT;
ALTER TABLE vendors ADD COLUMN payment_terms TEXT;
ALTER TABLE sites ADD COLUMN jurisdiction_state TEXT;

CREATE TABLE subcontractors (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    vendor_id TEXT REFERENCES vendors (id),
    business_name TEXT NOT NULL,
    contact_name TEXT,
    phone_raw TEXT,
    email_normalized TEXT,
    trades TEXT NOT NULL DEFAULT '',
    preferred_status TEXT NOT NULL DEFAULT 'standard' CHECK (preferred_status IN ('preferred', 'standard', 'do_not_use')),
    performance_rating INTEGER,
    tax_id_last4 TEXT,
    tax_id_envelope TEXT,
    tax_classification TEXT NOT NULL DEFAULT 'individual_sole_prop' CHECK (tax_classification IN ('individual_sole_prop', 'partnership', 'c_corp', 's_corp', 'llc', 'other')),
    tin_verification_status TEXT NOT NULL DEFAULT 'unverified' CHECK (tin_verification_status IN ('unverified', 'matched', 'mismatch', 'pending')),
    backup_withholding INTEGER NOT NULL DEFAULT 0 CHECK (backup_withholding IN (0, 1)),
    is_1099_eligible INTEGER NOT NULL DEFAULT 1 CHECK (is_1099_eligible IN (0, 1)),
    payment_terms TEXT NOT NULL DEFAULT 'Net 30',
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
CREATE INDEX subcontractors_company_id ON subcontractors (company_id);
CREATE UNIQUE INDEX subcontractors_company_name_live ON subcontractors (company_id, business_name) WHERE deleted_at IS NULL;

CREATE TABLE sub_rate_cards (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    subcontractor_id TEXT NOT NULL REFERENCES subcontractors (id),
    trade TEXT NOT NULL,
    unit TEXT NOT NULL,
    rate_minor INTEGER NOT NULL,
    effective_from TEXT NOT NULL,
    effective_to TEXT,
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
CREATE INDEX sub_rate_cards_company_id ON sub_rate_cards (company_id);
CREATE INDEX sub_rate_cards_sub ON sub_rate_cards (subcontractor_id);

CREATE TABLE compliance_documents (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    subcontractor_id TEXT NOT NULL REFERENCES subcontractors (id),
    doc_kind TEXT NOT NULL CHECK (doc_kind IN ('coi_general_liability', 'coi_auto_liability', 'coi_umbrella', 'coi_workers_comp', 'workers_comp_exemption', 'state_contractor_license', 'license', 'w9', 'other')),
    coverage_limit_minor INTEGER,
    endorsement_additional_insured_ongoing INTEGER NOT NULL DEFAULT 0 CHECK (endorsement_additional_insured_ongoing IN (0, 1)),
    endorsement_additional_insured_completed_ops INTEGER NOT NULL DEFAULT 0 CHECK (endorsement_additional_insured_completed_ops IN (0, 1)),
    endorsement_waiver_of_subrogation INTEGER NOT NULL DEFAULT 0 CHECK (endorsement_waiver_of_subrogation IN (0, 1)),
    endorsement_primary_noncontributory INTEGER NOT NULL DEFAULT 0 CHECK (endorsement_primary_noncontributory IN (0, 1)),
    issuer TEXT NOT NULL DEFAULT '',
    policy_or_license_no TEXT NOT NULL DEFAULT '',
    effective_date TEXT,
    expires_on TEXT,
    attachment_id TEXT,
    verified_by TEXT,
    verified_at TEXT,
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
CREATE INDEX compliance_documents_company_id ON compliance_documents (company_id);
CREATE INDEX compliance_documents_sub ON compliance_documents (subcontractor_id);

CREATE TABLE compliance_overrides (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    subcontractor_id TEXT NOT NULL REFERENCES subcontractors (id),
    subject_table TEXT NOT NULL,
    subject_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    authorized_by TEXT NOT NULL,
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
CREATE INDEX compliance_overrides_company_id ON compliance_overrides (company_id);
CREATE INDEX compliance_overrides_sub ON compliance_overrides (subcontractor_id);

CREATE TABLE work_orders (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    subcontractor_id TEXT NOT NULL REFERENCES subcontractors (id),
    wo_number TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'issued', 'accepted', 'in_progress', 'complete', 'closed', 'cancelled')),
    scope_text TEXT NOT NULL DEFAULT '',
    start_date TEXT,
    end_date TEXT,
    amount_minor INTEGER NOT NULL DEFAULT 0,
    retainage_pct INTEGER NOT NULL DEFAULT 1000,
    hide_client_pricing INTEGER NOT NULL DEFAULT 1 CHECK (hide_client_pricing IN (0, 1)),
    source_estimate_id TEXT,
    compliance_override_reason TEXT,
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
CREATE INDEX work_orders_company_id ON work_orders (company_id);
CREATE INDEX work_orders_job ON work_orders (job_id);
CREATE INDEX work_orders_sub ON work_orders (subcontractor_id);
CREATE UNIQUE INDEX work_orders_company_number_live ON work_orders (company_id, wo_number) WHERE deleted_at IS NULL;

CREATE TABLE work_order_lines (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    work_order_id TEXT NOT NULL REFERENCES work_orders (id),
    cost_code_id TEXT,
    description TEXT NOT NULL,
    quantity TEXT NOT NULL DEFAULT '1',
    unit TEXT NOT NULL DEFAULT 'ea',
    unit_cost_minor INTEGER NOT NULL DEFAULT 0,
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
CREATE INDEX work_order_lines_company_id ON work_order_lines (company_id);
CREATE INDEX work_order_lines_wo ON work_order_lines (work_order_id);

CREATE TABLE bid_packages (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    trade TEXT NOT NULL,
    name TEXT NOT NULL,
    due_date TEXT,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('draft', 'open', 'closed', 'awarded')),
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
CREATE INDEX bid_packages_company_id ON bid_packages (company_id);
CREATE INDEX bid_packages_job ON bid_packages (job_id);

CREATE TABLE bid_invitations (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    package_id TEXT NOT NULL REFERENCES bid_packages (id),
    subcontractor_id TEXT NOT NULL REFERENCES subcontractors (id),
    sent_at TEXT,
    status TEXT NOT NULL DEFAULT 'invited' CHECK (status IN ('invited', 'declined', 'submitted')),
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
CREATE INDEX bid_invitations_company_id ON bid_invitations (company_id);
CREATE INDEX bid_invitations_package ON bid_invitations (package_id);

CREATE TABLE sub_bids (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    bid_package_id TEXT NOT NULL REFERENCES bid_packages (id),
    subcontractor_id TEXT NOT NULL REFERENCES subcontractors (id),
    amount_minor INTEGER NOT NULL DEFAULT 0,
    inclusions TEXT NOT NULL DEFAULT '',
    exclusions TEXT NOT NULL DEFAULT '',
    received_at TEXT,
    is_selected INTEGER NOT NULL DEFAULT 0 CHECK (is_selected IN (0, 1)),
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
CREATE INDEX sub_bids_company_id ON sub_bids (company_id);
CREATE INDEX sub_bids_package ON sub_bids (bid_package_id);

CREATE TABLE lien_waivers (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    subcontractor_id TEXT REFERENCES subcontractors (id),
    waiver_kind TEXT NOT NULL CHECK (waiver_kind IN ('conditional_progress', 'unconditional_progress', 'conditional_final', 'unconditional_final')),
    through_date TEXT NOT NULL,
    amount_minor INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'requested' CHECK (status IN ('requested', 'received', 'signed')),
    document_version_id TEXT,
    jurisdiction_state TEXT NOT NULL DEFAULT 'AZ',
    requires_notarization INTEGER NOT NULL DEFAULT 0 CHECK (requires_notarization IN (0, 1)),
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
CREATE INDEX lien_waivers_company_id ON lien_waivers (company_id);
CREATE INDEX lien_waivers_job ON lien_waivers (job_id);

CREATE TABLE preliminary_notices (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    site_id TEXT REFERENCES sites (id),
    notice_kind TEXT NOT NULL CHECK (notice_kind IN ('preliminary_notice', 'notice_to_owner', 'other')),
    jurisdiction_state TEXT NOT NULL,
    recipient TEXT NOT NULL DEFAULT '',
    sent_on TEXT,
    deadline_on TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'sent', 'late', 'not_required')),
    document_version_id TEXT,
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
CREATE INDEX preliminary_notices_company_id ON preliminary_notices (company_id);
CREATE INDEX preliminary_notices_job ON preliminary_notices (job_id);

CREATE TABLE retainage_ledger (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    subcontractor_id TEXT REFERENCES subcontractors (id),
    work_order_id TEXT REFERENCES work_orders (id),
    entry_kind TEXT NOT NULL CHECK (entry_kind IN ('withheld', 'released')),
    party_kind TEXT NOT NULL CHECK (party_kind IN ('sub', 'client')),
    amount_minor INTEGER NOT NULL,
    occurred_on TEXT NOT NULL,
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
CREATE INDEX retainage_ledger_company_id ON retainage_ledger (company_id);
CREATE INDEX retainage_ledger_job ON retainage_ledger (job_id);

CREATE TABLE sub_pay_applications (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    work_order_id TEXT NOT NULL REFERENCES work_orders (id),
    period_end TEXT NOT NULL,
    amount_requested_minor INTEGER NOT NULL DEFAULT 0,
    amount_approved_minor INTEGER NOT NULL DEFAULT 0,
    retainage_withheld_minor INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'submitted', 'approved', 'rejected', 'paid')),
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
CREATE INDEX sub_pay_applications_company_id ON sub_pay_applications (company_id);
CREATE INDEX sub_pay_applications_wo ON sub_pay_applications (work_order_id);

CREATE TABLE sub_pay_runs (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    run_number TEXT NOT NULL,
    pay_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'approved', 'paid', 'void')),
    total_minor INTEGER NOT NULL DEFAULT 0,
    payable_minor INTEGER NOT NULL DEFAULT 0,
    blocked_minor INTEGER NOT NULL DEFAULT 0,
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
CREATE INDEX sub_pay_runs_company_id ON sub_pay_runs (company_id);
CREATE UNIQUE INDEX sub_pay_runs_company_number_live ON sub_pay_runs (company_id, run_number) WHERE deleted_at IS NULL;

CREATE TABLE sub_pay_run_items (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    pay_run_id TEXT NOT NULL REFERENCES sub_pay_runs (id),
    subcontractor_id TEXT NOT NULL REFERENCES subcontractors (id),
    work_order_id TEXT NOT NULL REFERENCES work_orders (id),
    gross_minor INTEGER NOT NULL DEFAULT 0,
    retainage_minor INTEGER NOT NULL DEFAULT 0,
    backup_withholding_minor INTEGER NOT NULL DEFAULT 0,
    net_minor INTEGER NOT NULL DEFAULT 0,
    blocked_reason TEXT,
    lien_waiver_id TEXT,
    payment_method TEXT NOT NULL DEFAULT 'check' CHECK (payment_method IN ('check', 'ach', 'card', 'third_party')),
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
CREATE INDEX sub_pay_run_items_company_id ON sub_pay_run_items (company_id);
CREATE INDEX sub_pay_run_items_run ON sub_pay_run_items (pay_run_id);

CREATE TABLE company_phase5_settings (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    weather_provider TEXT NOT NULL DEFAULT 'off',
    weather_terms TEXT NOT NULL DEFAULT '',
    compliance_required_kinds TEXT NOT NULL DEFAULT 'coi_general_liability,coi_auto_liability,coi_umbrella,coi_workers_comp,state_contractor_license,w9',
    compliance_min_coverage_minor INTEGER NOT NULL DEFAULT 100000000,
    compliance_expiring_days INTEGER NOT NULL DEFAULT 30,
    lien_waiver_required INTEGER NOT NULL DEFAULT 1 CHECK (lien_waiver_required IN (0, 1)),
    form_1099_threshold_minor INTEGER NOT NULL DEFAULT 200000,
    daily_log_cutoff_hour INTEGER NOT NULL DEFAULT 18,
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
CREATE INDEX company_phase5_settings_company_id ON company_phase5_settings (company_id);
CREATE UNIQUE INDEX company_phase5_settings_company_live ON company_phase5_settings (company_id) WHERE deleted_at IS NULL;
