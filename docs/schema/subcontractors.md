# Subcontractors schema (Phase 5)

Migration: `0016_subcontractors.sql`, `0017_doc_markup.sql`.

Synced tables: `subcontractors`, `sub_rate_cards`, `compliance_documents`, `compliance_overrides`, `work_orders`, `work_order_lines`, `bid_packages`, `bid_invitations`, `sub_bids`, `lien_waivers`, `preliminary_notices`, `retainage_ledger`, `sub_pay_applications`, `sub_pay_runs`, `sub_pay_run_items`, `company_phase5_settings`, `annotations`, `annotation_comments`, `photo_pairs`.

Full TIN values are envelope-encrypted in `tax_id_envelope`. UI, exports, agent payloads, and logs show last-4 only.

Statutory lien waivers cover AZ, CA, FL, GA, MA, MI, MS, MO, NV, TX, UT, and WY. Arizona uses A.R.S. § 33-1008. California uses Civil Code §§ 8132–8138. Mississippi and Wyoming require notarization. Texas does not. Sources were checked 2026-12-20 and are recorded in `ca_core_domain::waiver_statutes`.

1099-NEC reporting uses a configurable threshold defaulting to the 2026 IRS amount of $2,000. C-corps and S-corps are excluded. Card and third-party payments are treated as 1099-K and excluded. Missing or mismatched TINs apply 24% backup withholding. Electronic export uses IRIS CSV; FIRE is retired for tax year 2026 / filing season 2027. Sources: IRS Instructions for Forms 1099-MISC and 1099-NEC (Rev. December 2026) and Pub. 1099, checked 2026-12-20.
