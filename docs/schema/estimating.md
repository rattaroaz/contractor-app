# Estimating, pricebooks, and takeoff schema (Phase 3)

Migrations: `0007_catalog_pricebooks.sql`, `0008_estimates.sql`, `0009_takeoff.sql`.

## Catalog

- `vendors` — sourcing contacts. Extended in Phases 5–6.
- `catalog_items` — SKU, kind (`material|labor|equipment|subcontract|other`), unit, optional vendor and cost code.
- `pricebooks` / `pricebook_entries` — versioned rate cards. Editing a price writes a new entry and bumps `pricebooks.version`. Estimate lines store `unit_cost_minor` and `price_snapshot_at` at the time of use.
- `labor_rates` — burdened cost = base × (1 + burden).
- `assemblies` / `assembly_components` — quantity formulas. Nested assemblies max depth 5; cycles are rejected.

## Estimates

Existing Phase 0 `estimates` and Phase 2 `estimate_lines` rows are expanded in place. Uniqueness is `(company_id, estimate_number, version)` among live rows.

Statuses: `draft|sent|approved|rejected|superseded`. Approved versions are immutable; edits require `estimate.revise`.

Pricing:

- Markup: `price = cost × (1 + markup)`
- Margin: `price = cost / (1 − margin)`; margin ≥ 100% is rejected
- Waste: `qty_with_waste = quantity × (1 + waste)`
- Extended cost rounds half-away-from-zero at the line total

Totals order: line extended prices → estimate subtotal → overhead → contingency → tax → total.

## Construction tax (P3-63)

Official sources used for the rules:

- Arizona Department of Revenue, Transaction Privilege Tax, Prime Contracting (A.R.S. § 42-5075): tax applies to 65% of gross receipts. Implemented as `az_prime_contracting_65pct`.
- Arizona DOR MRRA guidance: maintenance, repair, replacement, and alteration contractors are consumers of materials and pay tax at purchase. Implemented as `az_mrra` (no additional tax on the estimate).
- Lump-sum consumer: contractor is the consumer; tax is in cost (`lump_sum_consumer`).
- Separated materials: materials stated separately are taxed (`separated_materials_taxed`).
- Resale exemption requires a `tax_exemption_certificates` row; expired certificates warn (`tax_exempt_resale`).

`tax_on_gross` selects tax on gross versus net of retainage. Line-level `taxable` is an override within the treatment.

## Takeoff

`plan_documents`, `plan_sheets`, `takeoff_calibrations`, `takeoff_measurements`. DXF/DWG may derive scale from drawing units; manual calibration overrides. Measurements store geometry in drawing coordinates and a computed real-world value.

## Conversion drafts

Until Phases 5–6 create purchase-order and sub work-order tables, approved estimates write `job_budgets` skeleton rows and `conversion_drafts` (`material_po`, `sub_work_order`). Re-running conversion on the same approved version is idempotent. Migration path: copy `conversion_drafts.body_json` into the Phase 5/6 tables and keep `source_estimate_id`.
