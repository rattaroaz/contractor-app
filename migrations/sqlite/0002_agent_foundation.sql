-- Agent-native foundation. Phase 1 uses 0003_settings_and_backups.sql.

CREATE TABLE agent_principals (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    name TEXT NOT NULL,
    description TEXT,
    kind TEXT NOT NULL CHECK (kind IN ('local_mcp', 'server_mcp', 'plugin')),
    status TEXT NOT NULL CHECK (status IN ('active', 'disabled', 'revoked')),
    created_by_user_id TEXT NOT NULL,
    default_approval_mode TEXT NOT NULL CHECK (default_approval_mode IN ('always_propose', 'propose_money', 'policy')),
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

CREATE INDEX agent_principals_company_id ON agent_principals (company_id);

CREATE TABLE agent_credentials (
    id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agent_principals (id),
    token_hash TEXT NOT NULL,
    label TEXT NOT NULL,
    created_at TEXT NOT NULL,
    last_used_at TEXT,
    expires_at TEXT,
    revoked_at TEXT
);

CREATE INDEX agent_credentials_agent_id ON agent_credentials (agent_id);
CREATE UNIQUE INDEX agent_credentials_token_hash ON agent_credentials (token_hash);

CREATE TABLE agent_scopes (
    id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agent_principals (id),
    company_id TEXT NOT NULL REFERENCES companies (id),
    scope_key TEXT NOT NULL,
    effect TEXT NOT NULL CHECK (effect IN ('allow', 'deny')),
    branch_id TEXT,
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

CREATE INDEX agent_scopes_agent_id ON agent_scopes (agent_id);

CREATE TABLE agent_limits (
    id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agent_principals (id),
    company_id TEXT NOT NULL REFERENCES companies (id),
    max_amount_per_proposal_minor INTEGER,
    max_amount_per_day_minor INTEGER,
    currency TEXT NOT NULL DEFAULT 'USD',
    max_calls_per_minute INTEGER NOT NULL,
    max_calls_per_day INTEGER NOT NULL,
    max_proposals_per_day INTEGER NOT NULL,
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

CREATE INDEX agent_limits_agent_id ON agent_limits (agent_id);

CREATE TABLE agent_proposals (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    agent_id TEXT NOT NULL REFERENCES agent_principals (id),
    command_name TEXT NOT NULL,
    command_input_json TEXT NOT NULL,
    preview_json TEXT NOT NULL,
    target_table TEXT,
    target_id TEXT,
    base_row_version INTEGER,
    base_versions_json TEXT NOT NULL,
    amount_minor INTEGER,
    currency TEXT,
    risk_class TEXT NOT NULL CHECK (risk_class IN ('low', 'money', 'outbound_message', 'destructive', 'permission')),
    status TEXT NOT NULL CHECK (status IN ('draft', 'pending_approval', 'approved', 'rejected', 'expired', 'superseded', 'applied', 'failed')),
    submitted_at TEXT NOT NULL,
    decided_by_user_id TEXT,
    decided_at TEXT,
    decision_note TEXT,
    applied_at TEXT,
    applied_result_json TEXT,
    expires_at TEXT,
    idempotency_key TEXT,
    device_id TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    row_version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT,
    created_by TEXT,
    updated_by TEXT,
    actor_type TEXT NOT NULL DEFAULT 'agent' CHECK (actor_type IN ('human', 'agent', 'system')),
    actor_id TEXT NOT NULL,
    approval_status TEXT NOT NULL DEFAULT 'pending_approval' CHECK (approval_status IN ('draft', 'pending_approval', 'approved', 'rejected')),
    proposal_id TEXT
);

CREATE INDEX agent_proposals_company_status ON agent_proposals (company_id, status);

CREATE TABLE agent_proposal_events (
    id TEXT PRIMARY KEY,
    proposal_id TEXT NOT NULL REFERENCES agent_proposals (id),
    event TEXT NOT NULL CHECK (event IN ('created', 'submitted', 'approved', 'rejected', 'edited_by_human', 'applied', 'failed', 'expired')),
    actor_type TEXT NOT NULL CHECK (actor_type IN ('human', 'agent', 'system')),
    actor_id TEXT NOT NULL,
    at TEXT NOT NULL,
    detail_json TEXT NOT NULL
);

CREATE TABLE domain_events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    company_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    subject_table TEXT NOT NULL,
    subject_id TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    actor_type TEXT NOT NULL CHECK (actor_type IN ('human', 'agent', 'system')),
    actor_id TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    occurred_at TEXT NOT NULL
);

CREATE INDEX domain_events_company_seq ON domain_events (company_id, seq);

CREATE TABLE agent_tool_calls (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL,
    agent_id TEXT NOT NULL,
    transport TEXT NOT NULL,
    tool_name TEXT NOT NULL,
    args_hash TEXT NOT NULL,
    dry_run INTEGER NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('ok', 'denied', 'error', 'proposal_staged')),
    error_code TEXT,
    proposal_id TEXT,
    duration_ms INTEGER NOT NULL,
    request_id TEXT NOT NULL,
    called_at TEXT NOT NULL
);

CREATE TABLE agent_event_subscriptions (
    id TEXT PRIMARY KEY,
    agent_id TEXT NOT NULL REFERENCES agent_principals (id),
    company_id TEXT NOT NULL REFERENCES companies (id),
    event_types TEXT NOT NULL,
    delivery TEXT NOT NULL CHECK (delivery IN ('poll', 'ipc', 'webhook')),
    endpoint TEXT,
    secret_ref TEXT,
    cursor_seq INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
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

CREATE TABLE idempotency_keys (
    company_id TEXT NOT NULL,
    actor_id TEXT NOT NULL,
    key TEXT NOT NULL,
    request_hash TEXT NOT NULL,
    result_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (company_id, actor_id, key)
);

-- Minimal financial documents used by Phase 0 approval-boundary tests (P0-T22).
-- Full estimating and billing schemas arrive in later phases; these tables carry the
-- Day-1 sync and approval columns so pending agent edits can be proven not to drop
-- approved rows out of financial totals.
CREATE TABLE estimates (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    estimate_number TEXT NOT NULL,
    title TEXT NOT NULL,
    total_minor INTEGER NOT NULL,
    currency TEXT NOT NULL DEFAULT 'USD',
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

CREATE UNIQUE INDEX estimates_company_number_live ON estimates (company_id, estimate_number) WHERE deleted_at IS NULL;

CREATE TABLE invoices (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies (id),
    invoice_number TEXT NOT NULL,
    title TEXT NOT NULL,
    total_minor INTEGER NOT NULL,
    currency TEXT NOT NULL DEFAULT 'USD',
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

CREATE UNIQUE INDEX invoices_company_number_live ON invoices (company_id, invoice_number) WHERE deleted_at IS NULL;

CREATE TRIGGER agent_proposal_events_no_update BEFORE UPDATE ON agent_proposal_events
BEGIN
    SELECT RAISE(ABORT, 'agent_proposal_events is append-only');
END;
CREATE TRIGGER agent_proposal_events_no_delete BEFORE DELETE ON agent_proposal_events
BEGIN
    SELECT RAISE(ABORT, 'agent_proposal_events is append-only');
END;

CREATE TRIGGER domain_events_no_update BEFORE UPDATE ON domain_events
BEGIN
    SELECT RAISE(ABORT, 'domain_events is append-only');
END;
CREATE TRIGGER domain_events_no_delete BEFORE DELETE ON domain_events
BEGIN
    SELECT RAISE(ABORT, 'domain_events is append-only');
END;

CREATE TRIGGER agent_tool_calls_no_update BEFORE UPDATE ON agent_tool_calls
BEGIN
    SELECT RAISE(ABORT, 'agent_tool_calls is append-only');
END;
CREATE TRIGGER agent_tool_calls_no_delete BEFORE DELETE ON agent_tool_calls
BEGIN
    SELECT RAISE(ABORT, 'agent_tool_calls is append-only');
END;
