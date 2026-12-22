# Client proposals, contracts, and signatures (Phase 4)

Migrations: `0010_documents.sql`, `0011_proposals_contracts.sql`, `0012_signatures.sql`.

Customer proposals live in `client_proposals`. Agent Review Queue rows stay in `agent_proposals`. MCP customer tools use the `proposal.` prefix; agent review tools keep `agent_proposal.`.

## Documents

- `document_folders` — job folders Plans, Permits, Contracts, Photos, Submittals, Closeout, created with the job.
- `documents` / `document_versions` — content-addressed versions. Signed or sent snapshots set `is_immutable = 1`. A later upload with the same file name creates a new version.
- `document_payloads` — SHA-256 keyed bytes used by headless commands and verification.
- `document_templates` — JSON template bodies seeded from `crates/doc-templates/templates`.
- `company_branding` — logo, colors, address, license numbers, footer, and terms.

## Proposals

Statuses: `draft|sent|viewed|accepted|declined|expired|superseded`.

Creating a proposal from an estimate copies line prices, options, and default milestones. Later estimate revisions do not change the proposal unless **Refresh from estimate** creates a new proposal version.

Detail levels:

- `lump_sum` — one project total
- `phase` — section totals
- `itemized` — quantity and unit price

Milestone amounts or percents must sum to the contract total (100%). The editor shows the formatted difference.

Sending snapshots rendered PDF bytes as an immutable document version plus `snapshot_json`.

## Contracts and signatures

Contract value = proposal total + selected add-ons. Clauses come from `contract_clauses`.

Signing requires the consent checkbox and consent text version `esign-consent-v1`. Device hash is SHA-256 of `device_id:install_id`. The locked snapshot PDF includes the certificate page. Verification recomputes the stored SHA-256 and reports `valid` or `tampered`.

On contract signature the job status becomes `contracted`, contract value is copied, and one deposit invoice draft is stored in `deposit_invoice_drafts` plus the Phase 0 `invoices` stub.

## Agents

Agents may dry-run and stage `proposal.draft_from_estimate`. They cannot send, accept, or sign. `documents.get_text` marks extracted text as untrusted.
