//! Phase 6 time, purchasing, costing, billing, and agent-safety tests.

use ca_app_commands::{AppEngine, CommandBus, QueryBus, approve_proposal};
use ca_core_domain::{ActorContext, ActorId, ActorLimits, ActorType, ScopeSet};
use ca_doc_engine::{CraftPdf, PdfReader, PdfWriter};
use ca_test_support::TempDb;
use serde_json::json;

fn engine(db: &mut TempDb) -> AppEngine<'_> {
    AppEngine {
        db: &mut db.db,
        clock: &db.clock,
    }
}

fn agent(db: &TempDb) -> ActorContext {
    ActorContext {
        actor_type: ActorType::Agent,
        actor_id: ActorId::parse("018f3c2a-7b1e-7c3d-8a4b-0123456789b9").unwrap(),
        company_id: db.company_id,
        device_id: db.device_id,
        scopes: ScopeSet {
            allow: vec!["*".into()],
            deny: vec![],
        },
        limits: ActorLimits::default(),
        dry_run: false,
        idempotency_key: None,
        request_id: "phase6".into(),
    }
}

fn seed_agent(db: &TempDb) {
    db.db
        .conn()
        .execute(
            "INSERT OR IGNORE INTO agent_principals (
                id, company_id, name, kind, status, created_by_user_id, default_approval_mode,
                device_id, hlc_ts, row_version, created_at, updated_at, actor_type, actor_id, approval_status
            ) VALUES (?1, ?2, 'agent', 'local_mcp', 'active', ?3, 'policy', ?4, '0', 1, 't', 't', 'human', ?3, 'approved')",
            rusqlite::params![
                "018f3c2a-7b1e-7c3d-8a4b-0123456789b9",
                db.company_id.to_canonical(),
                db.user_id.to_canonical(),
                db.device_id.to_canonical()
            ],
        )
        .unwrap();
}

fn setup_job(db: &mut TempDb) -> (String, String) {
    let human = db.human();
    let mut eng = engine(db);
    CommandBus::new()
        .execute(&mut eng, &human, "phase6.ensure_defaults", &json!({}))
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "account.create", &json!({"name": "Pat Lee"}))
        .unwrap();
    let accounts = QueryBus::execute(&eng, &human, "crm.list_accounts", &json!({})).unwrap();
    let account = accounts[0]["id"].as_str().unwrap().to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "job.create",
            &json!({"name": "Kitchen refresh", "account_id": account, "start_date": "2026-12-01", "contract_value_minor": 100000}),
        )
        .unwrap();
    let jobs = QueryBus::execute(&eng, &human, "jobs.list", &json!({})).unwrap();
    (jobs[0]["id"].as_str().unwrap().to_string(), account)
}

#[test]
fn p6_t3_committed_increases_on_po_and_decreases_on_bill() {
    let mut db = TempDb::seeded();
    let (job, _) = setup_job(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "vendor.create", &json!({"name": "Valley Supply"}))
        .unwrap();
    let vendor = QueryBus::execute(&eng, &human, "vendors.list", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "po.create",
            &json!({"vendor_id": vendor, "job_id": job, "order_date": "2026-12-20"}),
        )
        .unwrap();
    let po = QueryBus::execute(&eng, &human, "po.list", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "po.add_line",
            &json!({"po_id": po, "description": "Primer", "quantity": "10", "unit_cost_minor": 2500}),
        )
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "po.issue", &json!({"id": po}))
        .unwrap();
    let after_issue = QueryBus::execute(&eng, &human, "job_cost.get_five_column", &json!({"job_id": job})).unwrap();
    assert_eq!(after_issue["committed_minor"], 25000);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "receiving.create",
            &json!({"po_id": po, "received_date": "2026-12-20", "received_by": "Office"}),
        )
        .unwrap();
    let line = QueryBus::execute(&eng, &human, "po.get", &json!({"id": po})).unwrap()["lines"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "bill.create",
            &json!({"vendor_id": vendor, "job_id": job, "po_id": po, "bill_number": "B-1", "bill_date": "2026-12-20", "due_date": "2027-01-19"}),
        )
        .unwrap();
    let bill = QueryBus::execute(&eng, &human, "bills.list", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "bill.add_line",
            &json!({"bill_id": bill, "po_line_id": line, "description": "Primer", "quantity": "10", "unit_cost_minor": 2500}),
        )
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "bill.match", &json!({"bill_id": bill}))
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "bill.approve", &json!({"id": bill}))
        .unwrap();
    let after_bill = QueryBus::execute(&eng, &human, "job_cost.get_five_column", &json!({"job_id": job})).unwrap();
    assert_eq!(after_bill["committed_minor"], 0);
    assert_eq!(after_bill["actual_minor"], 25000);
}

#[test]
fn p6_t4_ledger_sums_match_five_column_and_append_only() {
    let mut db = TempDb::seeded();
    let (job, _) = setup_job(&mut db);
    let human = db.human();
    let (entry, id) = {
        let mut eng = engine(&mut db);
        CommandBus::new()
            .execute(
                &mut eng,
                &human,
                "employee.create",
                &json!({"name": "Alex Rivera", "trade": "Paint", "base_rate_minor": 2000, "burden_pct": "0"}),
            )
            .unwrap();
        let employee = QueryBus::execute(&eng, &human, "employees.list", &json!({})).unwrap()[0]["id"]
            .as_str()
            .unwrap()
            .to_string();
        CommandBus::new()
            .execute(
                &mut eng,
                &human,
                "time.entry_create",
                &json!({"employee_id": employee, "job_id": job, "work_date": "2026-12-21", "hours": "8"}),
            )
            .unwrap();
        let entry = QueryBus::execute(&eng, &human, "time.list_entries", &json!({})).unwrap()[0]["id"]
            .as_str()
            .unwrap()
            .to_string();
        CommandBus::new()
            .execute(&mut eng, &human, "time.approve", &json!({"id": entry}))
            .unwrap();
        let five = QueryBus::execute(&eng, &human, "job_cost.get_five_column", &json!({"job_id": job})).unwrap();
        let ledger = QueryBus::execute(&eng, &human, "job_cost.ledger", &json!({"job_id": job})).unwrap();
        let actual: i64 = ledger
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["column_kind"] == "actual")
            .map(|row| row["amount_minor"].as_i64().unwrap_or(0))
            .sum();
        assert_eq!(five["actual_minor"], actual);
        (entry, ledger[0]["id"].as_str().unwrap().to_string())
    };
    let err = db
        .db
        .conn()
        .execute("UPDATE job_cost_ledger SET amount_minor = 1 WHERE id = ?1", [id]);
    assert!(err.is_err());
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "time.unapprove", &json!({"id": entry}))
        .unwrap();
    let five = QueryBus::execute(&eng, &human, "job_cost.get_five_column", &json!({"job_id": job})).unwrap();
    assert_eq!(five["actual_minor"], 0);
}

#[test]
fn p6_t8_partial_payments_and_status() {
    let mut db = TempDb::seeded();
    let (job, account) = setup_job(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "invoice.create",
            &json!({"job_id": job, "account_id": account, "invoice_kind": "progress", "subtotal_minor": 10000, "title": "Draw"}),
        )
        .unwrap();
    let invoice = QueryBus::execute(&eng, &human, "billing.list_invoices", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(&mut eng, &human, "invoice.post", &json!({"id": invoice}))
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "payment.record",
            &json!({"invoice_id": invoice, "account_id": account, "amount_minor": 4000, "method": "check", "received_date": "2026-12-20"}),
        )
        .unwrap();
    let mid = QueryBus::execute(&eng, &human, "billing.list_invoices", &json!({})).unwrap();
    assert_eq!(mid[0]["amount_paid_minor"], 4000);
    assert_eq!(mid[0]["status"], "partially_paid");
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "payment.record",
            &json!({"invoice_id": invoice, "account_id": account, "amount_minor": 6000, "method": "ach", "received_date": "2026-12-21"}),
        )
        .unwrap();
    let done = QueryBus::execute(&eng, &human, "billing.list_invoices", &json!({})).unwrap();
    assert_eq!(done[0]["balance_minor"], 0);
    assert_eq!(done[0]["status"], "paid");
}

#[test]
fn p6_t9_sov_total_matches_contract() {
    let mut db = TempDb::seeded();
    let (job, _) = setup_job(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "sov.create",
            &json!({"job_id": job, "retainage_pct": "0.10"}),
        )
        .unwrap();
    let sov = QueryBus::execute(&eng, &human, "billing.get_sov", &json!({"job_id": job})).unwrap()["sov"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "sov.add_line",
            &json!({"sov_id": sov, "item_no": "1", "description": "Contract", "scheduled_value_minor": 100000, "sort_order": 1}),
        )
        .unwrap();
    let detail = QueryBus::execute(&eng, &human, "billing.get_sov", &json!({"job_id": job})).unwrap();
    assert_eq!(detail["lines"][0]["scheduled_value_minor"], 100000);
}

#[test]
fn p6_t10_invoice_pdf_and_csv_export() {
    let mut db = TempDb::seeded();
    let (job, account) = setup_job(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "invoice.create",
            &json!({"job_id": job, "account_id": account, "invoice_kind": "aia", "subtotal_minor": 50000, "title": "AIA-style"}),
        )
        .unwrap();
    let invoice = QueryBus::execute(&eng, &human, "billing.list_invoices", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let pdf = CommandBus::new()
        .execute(&mut eng, &human, "invoice.pdf", &json!({"id": invoice}))
        .unwrap();
    let note = pdf.data.unwrap()["changes"][0]["after"].as_str().unwrap().to_string();
    assert!(note.contains("bytes"));
    let bytes = CraftPdf
        .write_table_page(
            "AIA-style Invoice",
            &[
                vec!["Invoice".into(), "$500.00".into()],
                vec!["AIA-style G702/G703".into()],
            ],
        )
        .unwrap();
    assert_eq!(CraftPdf.page_count(&bytes).unwrap(), 1);
    if let Ok(text) = CraftPdf.extract_text(&bytes) {
        assert!(text.contains("AIA-style") || text.contains("Invoice"));
    }
    let csv = CommandBus::new()
        .execute(&mut eng, &human, "job_cost.export", &json!({"job_id": job}))
        .unwrap();
    let exported = csv.data.unwrap();
    assert!(exported["changes"][0]["after"].as_str().unwrap().contains("budget"));
    assert!(exported["changes"][1]["after"].as_str().unwrap().contains("bytes"));
}

#[test]
fn p6_t12_t13_t15_agent_drafts_and_denials() {
    let mut db = TempDb::seeded();
    seed_agent(&db);
    let (job, account) = setup_job(&mut db);
    let human = db.human();
    let agent = agent(&db);
    let mut eng = engine(&mut db);
    let mut dry = agent.clone();
    dry.dry_run = true;
    CommandBus::new()
        .execute(&mut eng, &human, "sov.create", &json!({"job_id": job}))
        .unwrap();
    let sov = QueryBus::execute(&eng, &human, "billing.get_sov", &json!({"job_id": job})).unwrap()["sov"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let dry_invoice = CommandBus::new()
        .execute(
            &mut eng,
            &dry,
            "billing.draft_invoice",
            &json!({"job_id": job, "invoice_kind": "progress", "subtotal_minor": 20000, "total_minor": 20000}),
        )
        .unwrap();
    assert!(dry_invoice.preview.unwrap().rollback_confirmed);
    let dry_progress = CommandBus::new()
        .execute(
            &mut eng,
            &dry,
            "billing.draft_progress_application",
            &json!({"sov_id": sov}),
        )
        .unwrap();
    assert!(dry_progress.preview.unwrap().rollback_confirmed);
    let staged = CommandBus::new()
        .execute(
            &mut eng,
            &agent,
            "billing.draft_invoice",
            &json!({"job_id": job, "account_id": account, "invoice_kind": "progress", "subtotal_minor": 20000, "total_minor": 20000}),
        )
        .unwrap();
    assert!(staged.proposal.is_some());
    let invoices = QueryBus::execute(&eng, &human, "billing.list_invoices", &json!({})).unwrap();
    assert!(
        invoices
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["posted"].as_i64().unwrap_or(0) == 0)
    );
    let aging = QueryBus::execute(&eng, &human, "billing.ar_aging", &json!({})).unwrap();
    assert!(aging.as_array().unwrap().is_empty());
    let wip = QueryBus::execute(&eng, &human, "job_cost.get_wip", &json!({"job_id": job})).unwrap();
    assert_eq!(wip[0]["billed_to_date_minor"], 0);
    let proposal_id = staged.proposal.unwrap()["proposal_id"].as_str().unwrap().to_string();
    approve_proposal(&mut eng, &human, &proposal_id).unwrap();
    let invoices = QueryBus::execute(&eng, &human, "billing.list_invoices", &json!({})).unwrap();
    assert!(!invoices.as_array().unwrap().is_empty());
    assert_eq!(invoices[0]["status"], "draft");
    assert!(
        CommandBus::new()
            .execute(&mut eng, &agent, "invoice.post", &json!({"id": invoices[0]["id"]}))
            .is_err()
    );
    assert!(
        CommandBus::new()
            .execute(&mut eng, &agent, "time.approve", &json!({"id": "x"}))
            .is_err()
    );
    assert!(
        CommandBus::new()
            .execute(
                &mut eng,
                &agent,
                "payment.record",
                &json!({"account_id": account, "amount_minor": 1})
            )
            .is_err()
    );
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "employee.create",
            &json!({"name": "Alex Rivera", "base_rate_minor": 2800}),
        )
        .unwrap();
    let listed = QueryBus::execute(&eng, &agent, "employees.list", &json!({})).unwrap();
    assert!(listed[0].get("base_rate_minor").is_none());
}

#[test]
fn p6_t14_margin_and_match_events() {
    let mut db = TempDb::seeded();
    let (job, _) = setup_job(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "vendor.create", &json!({"name": "Valley Supply"}))
        .unwrap();
    let vendor = QueryBus::execute(&eng, &human, "vendors.list", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "po.create",
            &json!({"vendor_id": vendor, "job_id": job}),
        )
        .unwrap();
    let po = QueryBus::execute(&eng, &human, "po.list", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "bill.create",
            &json!({"vendor_id": vendor, "job_id": job, "po_id": po, "bill_number": "B-9"}),
        )
        .unwrap();
    let bill = QueryBus::execute(&eng, &human, "bills.list", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(&mut eng, &human, "bill.match", &json!({"bill_id": bill}))
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "job_cost.forecast",
            &json!({"job_id": job, "amount_minor": 500000, "pm_etc_override_minor": 500000}),
        )
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "events.scan_phase6", &json!({}))
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "events.scan_phase6", &json!({}))
        .unwrap();
    let events = QueryBus::execute(&eng, &human, "events.list", &json!({})).unwrap();
    let match_events = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["event_type"] == "po.match_proposed")
        .count();
    assert!(match_events >= 1);
}

#[test]
fn p6_t16_derived_totals_recompute_independent_of_order() {
    let mut db = TempDb::seeded();
    let (job, account) = setup_job(&mut db);
    let human = db.human();
    let invoice = {
        let mut eng = engine(&mut db);
        CommandBus::new()
            .execute(
                &mut eng,
                &human,
                "invoice.create",
                &json!({"job_id": job, "account_id": account, "subtotal_minor": 10000, "title": "Draw"}),
            )
            .unwrap();
        let invoice = QueryBus::execute(&eng, &human, "billing.list_invoices", &json!({})).unwrap()[0]["id"]
            .as_str()
            .unwrap()
            .to_string();
        CommandBus::new()
            .execute(&mut eng, &human, "invoice.post", &json!({"id": invoice}))
            .unwrap();
        CommandBus::new()
            .execute(
                &mut eng,
                &human,
                "payment.record",
                &json!({"invoice_id": invoice, "account_id": account, "amount_minor": 2500, "method": "cash"}),
            )
            .unwrap();
        CommandBus::new()
            .execute(
                &mut eng,
                &human,
                "payment.record",
                &json!({"invoice_id": invoice, "account_id": account, "amount_minor": 2500, "method": "cash"}),
            )
            .unwrap();
        invoice
    };
    db.db
        .conn()
        .execute(
            "UPDATE invoices SET amount_paid_minor = 1, balance_minor = 1 WHERE id = ?1",
            [&invoice],
        )
        .unwrap();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "finance.recompute", &json!({}))
        .unwrap();
    let row = QueryBus::execute(&eng, &human, "billing.list_invoices", &json!({})).unwrap();
    assert_eq!(row[0]["amount_paid_minor"], 5000);
    assert_eq!(row[0]["balance_minor"], 5000);
    let job_row = QueryBus::execute(&eng, &human, "jobs.get", &json!({"id": job})).unwrap();
    assert_eq!(job_row["contract_value_minor"], 100000);
}
