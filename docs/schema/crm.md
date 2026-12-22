# CRM schema (Phase 2)

Migrations: `0004_crm.sql`.

Synced tables: `lead_sources`, `accounts`, `sites`, `contacts`, `site_contacts`, `pipelines`, `pipeline_stages`, `leads`, `tasks`, `appointments`, `communications`.

Every table carries Section 3.1 sync columns and Section 3.1a actor/approval columns. Unique business keys use partial unique indexes `WHERE deleted_at IS NULL`.

Normalization lives in `ca-core-domain`: phone to E.164, email to trimmed lowercase, address to a collapsed lowercase form with street abbreviations, Unicode NFC.

Duplicate detection uses `(company_id, phone_e164)`, `(company_id, email_normalized)`, and `(company_id, address_normalized)`.

Search index maintenance is done on the UnitOfWork write path, not by triggers. Soft-deleted rows leave `search_index`; restore re-adds them. See `0006_search_fts.sql`.
