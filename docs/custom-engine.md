# Custom engine

Metadata lives in `meta_entities` and `meta_fields`. Built-in records keep extra values in `custom_values`. Custom entities store rows in `custom_records`. Schema changes bump `meta_schema_state.version` and emit `schema.changed`. No per-field SQL migration is required.

Workflows replace built-in status tables with defaults that match Phase 2–6 behavior. Guards run in the formula language. Approvals pause a transition.

Automations use a durable `automation_runs` queue, a cascade depth of 5, and dedupe keys. Standalone email, SMS, and webhook actions write `notification_outbox` drafts.
