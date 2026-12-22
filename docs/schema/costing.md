# Costing schema (Phase 6)

Migrations: `0018_time_equipment.sql`, `0019_purchasing.sql`, `0020_job_costing.sql`, `0021_billing.sql`.

Synced tables include `employees`, `time_entries`, `overtime_rules`, `prevailing_wage_rates`, `equipment`, `equipment_usage`, `equipment_maintenance`, `purchase_orders`, `purchase_order_lines`, `receipts_goods`, `receipt_lines`, `vendor_bills`, `vendor_bill_lines`, `expenses`, `job_cost_ledger`, `job_alerts`, `job_cost_snapshots`, `invoice_lines`, `payments_received`, `payment_allocations`, `schedule_of_values`, `sov_lines`, `progress_applications`, `progress_application_lines`, and `invoice_reminders`.

`job_cost_ledger` is append-only. Corrections are reversing postings with `reversal_of_id`.

Sensitive employee pay fields (`base_rate_minor`, `burden_pct`, `labor_cost_minor`, `billable_rate_minor`) are hidden from agents unless the agent has explicit `pay` or `time.pay` permission. Field-level permission UI lands in Phase 8.

Invoice `amount_paid_minor` and `balance_minor`, and job `contract_value_minor`, are derived caches recomputed from payments, allocations, and approved change orders.
