# Billing rules (Phase 6)

## AIA-style applications

Each G703 line computes total completed and stored as previous + this period + stored materials. Stored materials installed this period are deducted from Column F so Column G is not double-counted. Retainage is retainage percent × completed work, plus stored-materials retainage when configured. Retainage steps down from 10% to 5% at 50% completion unless the SOV stores different basis points.

Application totals: original contract sum, net change by change orders, contract sum to date, total completed and stored, retainage, total earned less retainage, less previous certificates, current payment due, and balance to finish including retainage.

Invoice and application PDFs are labeled **AIA-style**. Official AIA G702/G703 forms are licensed documents and are not reproduced.

## Progress draws

Non-AIA draws equal revised contract × percent complete − prior billed − retainage, floored at zero, with a warning when the raw draw is negative.

## Tax

Invoice tax follows the job `tax_treatment`, the company `tax_on_gross_vs_net_retainage` setting, and valid exemption certificates. Expired certificates warn. Treatments include lump-sum consumer, separated materials taxed, Arizona prime contracting on 65% of gross receipts, Arizona MRRA, and tax-exempt resale.

## Immutability and derived totals

Posted invoices are immutable except status and payment fields. Corrections use void + reissue or a credit memo. Credit memos cannot exceed the invoice balance unless company policy allows it. `amount_paid_minor`, `balance_minor`, and `contract_value_minor` are recomputed from source events and are never merged by field-level last-write-wins.

## Reminders

Overdue posted invoices generate reminder drafts. Sending those reminders is Phase 10.
