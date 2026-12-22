//! Phase 5 execution, scheduling, subcontractors, and agent-safety tests.

use ca_app_commands::{AppEngine, CommandBus, QueryBus, approve_proposal};
use ca_core_domain::{ActorContext, ActorId, ActorLimits, ActorType, ScopeSet};
use ca_doc_engine::{CalEvent, export_ics, import_ics};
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
        request_id: "phase5".into(),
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

fn setup_job(db: &mut TempDb) -> String {
    let human = db.human();
    let mut eng = engine(db);
    CommandBus::new()
        .execute(&mut eng, &human, "documents.ensure_defaults", &json!({}))
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "execution.ensure_defaults", &json!({}))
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
            &json!({"name": "Kitchen refresh", "account_id": account, "start_date": "2026-12-01"}),
        )
        .unwrap();
    let jobs = QueryBus::execute(&eng, &human, "jobs.list", &json!({})).unwrap();
    jobs[0]["id"].as_str().unwrap().to_string()
}

fn compliant_docs(eng: &mut AppEngine<'_>, human: &ActorContext, sub: &str) {
    for kind in [
        "coi_general_liability",
        "coi_auto_liability",
        "coi_umbrella",
        "coi_workers_comp",
        "state_contractor_license",
        "w9",
    ] {
        CommandBus::new()
            .execute(
                eng,
                human,
                "compliance.upsert",
                &json!({
                    "subcontractor_id": sub,
                    "doc_kind": kind,
                    "expires_on": "2027-12-01",
                    "coverage_limit_minor": 100000000,
                    "endorsement_additional_insured_ongoing": 1,
                    "endorsement_additional_insured_completed_ops": 1,
                    "endorsement_waiver_of_subrogation": 1,
                    "endorsement_primary_noncontributory": 1
                }),
            )
            .unwrap();
    }
}

#[test]
fn m1_folders_and_templates_sorted_by_name() {
    let mut db = TempDb::seeded();
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(&mut eng, &human, "documents.ensure_defaults", &json!({}))
        .unwrap();
    let folders = QueryBus::execute(&eng, &human, "documents.folders", &json!({})).unwrap();
    let names: Vec<_> = folders
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap().to_string())
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    let templates = QueryBus::execute(&eng, &human, "templates.list", &json!({})).unwrap();
    let tnames: Vec<_> = templates
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap().to_string())
        .collect();
    let mut tsorted = tnames.clone();
    tsorted.sort();
    assert_eq!(tnames, tsorted);
}

#[test]
fn p5_t3_change_order_approve_and_void() {
    let mut db = TempDb::seeded();
    let job = setup_job(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    eng.db
        .conn()
        .execute("UPDATE jobs SET contract_value_minor = 100000 WHERE id = ?1", [&job])
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "change_order.create",
            &json!({
                "job_id": job,
                "title": "Added outlets",
                "co_kind": "client",
                "price_impact_minor": 25000,
                "cost_impact_minor": 15000,
                "schedule_impact_days": 2,
                "shift_schedule": 1
            }),
        )
        .unwrap();
    let orders = QueryBus::execute(&eng, &human, "change_orders.list", &json!({"job_id": job})).unwrap();
    let id = orders[0]["id"].as_str().unwrap().to_string();
    CommandBus::new()
        .execute(&mut eng, &human, "change_order.approve", &json!({"id": id}))
        .unwrap();
    let job_row = QueryBus::execute(&eng, &human, "jobs.get", &json!({"id": job})).unwrap();
    assert_eq!(job_row["contract_value_minor"], 125000);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "change_order.create",
            &json!({
                "job_id": job,
                "title": "Internal rework",
                "co_kind": "internal",
                "price_impact_minor": 9000,
                "cost_impact_minor": 4000
            }),
        )
        .unwrap();
    let orders = QueryBus::execute(&eng, &human, "change_orders.list", &json!({"job_id": job})).unwrap();
    let internal = orders
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["co_kind"] == "internal")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(&mut eng, &human, "change_order.approve", &json!({"id": internal}))
        .unwrap();
    let job_row = QueryBus::execute(&eng, &human, "jobs.get", &json!({"id": job})).unwrap();
    assert_eq!(job_row["contract_value_minor"], 125000);
    CommandBus::new()
        .execute(&mut eng, &human, "change_order.void", &json!({"id": id}))
        .unwrap();
    let job_row = QueryBus::execute(&eng, &human, "jobs.get", &json!({"id": job})).unwrap();
    assert_eq!(job_row["contract_value_minor"], 100000);
}

#[test]
fn p5_t5_t6_pay_run_and_1099() {
    let mut db = TempDb::seeded();
    let job = setup_job(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "sub.create",
            &json!({"business_name": "Desert Drywall", "tax_id": "12-3456789", "tin_verification_status": "matched", "backup_withholding": 0}),
        )
        .unwrap();
    let subs = QueryBus::execute(&eng, &human, "subs.list", &json!({})).unwrap();
    let sub = subs[0]["id"].as_str().unwrap().to_string();
    assert_eq!(subs[0]["tax_id_last4"], "6789");
    assert!(subs[0].get("tax_id_envelope").is_none());
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "work_order.create",
            &json!({"job_id": job, "subcontractor_id": sub, "amount_minor": 250000, "retainage_pct": 1000}),
        )
        .unwrap();
    let wos = QueryBus::execute(&eng, &human, "work_orders.list", &json!({})).unwrap();
    let wo = wos[0]["id"].as_str().unwrap().to_string();
    let blocked = CommandBus::new().execute(&mut eng, &human, "work_order.issue", &json!({"id": wo}));
    assert!(blocked.is_err());
    compliant_docs(&mut eng, &human, &sub);
    CommandBus::new()
        .execute(&mut eng, &human, "work_order.issue", &json!({"id": wo}))
        .unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "lien.create",
            &json!({"job_id": job, "subcontractor_id": sub, "waiver_kind": "conditional_progress", "through_date": "2026-12-20", "amount_minor": 250000, "jurisdiction_state": "AZ"}),
        )
        .unwrap();
    let waivers = QueryBus::execute(&eng, &human, "lien.list", &json!({})).unwrap();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "lien.create",
            &json!({"id": waivers[0]["id"], "job_id": job, "waiver_kind": "conditional_progress", "through_date": "2026-12-20"}),
        )
        .ok();
    eng.db
        .conn()
        .execute(
            "UPDATE lien_waivers SET status = 'received' WHERE id = ?1",
            [waivers[0]["id"].as_str().unwrap()],
        )
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "pay_run.create", &json!({"pay_date": "2026-12-20"}))
        .unwrap();
    let runs = QueryBus::execute(&eng, &human, "pay_runs.list", &json!({})).unwrap();
    let run_id = runs[0]["id"].as_str().unwrap().to_string();
    let detail = QueryBus::execute(&eng, &human, "pay_runs.get", &json!({"id": run_id})).unwrap();
    let items = detail["items"].as_array().unwrap();
    let sum: i64 = items.iter().map(|row| row["net_minor"].as_i64().unwrap_or(0)).sum();
    assert_eq!(detail["run"]["total_minor"].as_i64().unwrap(), sum);
    assert_eq!(items[0]["retainage_minor"], 25000);
    CommandBus::new()
        .execute(&mut eng, &human, "pay_run.approve", &json!({"id": run_id}))
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "pay_run.mark_paid", &json!({"id": run_id}))
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "pay_run.create", &json!({"pay_date": "2026-12-21"}))
        .unwrap();
    let runs = QueryBus::execute(&eng, &human, "pay_runs.list", &json!({})).unwrap();
    let second = runs
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["status"] == "draft")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(&mut eng, &human, "pay_run.approve", &json!({"id": second}))
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "pay_run.mark_paid", &json!({"id": second}))
        .unwrap();
    let report = QueryBus::execute(&eng, &human, "form1099.report", &json!({"year": 2026})).unwrap();
    assert_eq!(report["threshold_minor"], 200000);
    assert!(!report["rows"].as_array().unwrap().is_empty());
    assert!(report["csv"].as_str().unwrap().contains("IRIS"));
}

#[test]
fn p5_t7_work_order_pdf_hides_client_price() {
    let mut db = TempDb::seeded();
    let job = setup_job(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "sub.create",
            &json!({"business_name": "Mask Co", "tax_id": "98-7654321", "tin_verification_status": "matched"}),
        )
        .unwrap();
    let sub = QueryBus::execute(&eng, &human, "subs.list", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "work_order.create",
            &json!({"job_id": job, "subcontractor_id": sub, "amount_minor": 50000, "scope_text": "Hang drywall"}),
        )
        .unwrap();
    let wo = QueryBus::execute(&eng, &human, "work_orders.list", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let outcome = CommandBus::new()
        .execute(&mut eng, &human, "work_order.export_pdf", &json!({"id": wo}))
        .unwrap();
    let text = outcome.data.unwrap()["changes"][0]["after"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!text.to_lowercase().contains("markup"));
    assert!(!text.contains("client price"));
    assert!(text.contains("hidden") || text.contains("Work order"));
}

#[test]
fn p5_t8_ical_round_trip() {
    let events = vec![CalEvent {
        uid: "task-1".into(),
        summary: "Prep".into(),
        start: "2026-12-21".into(),
        end: "2026-12-22".into(),
    }];
    let ics = export_ics(&events);
    let back = import_ics(&ics).unwrap();
    assert_eq!(back, events);
}

#[test]
fn p5_t9_annotations_persist_and_export() {
    let mut db = TempDb::seeded();
    let _job = setup_job(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "documents.add",
            &json!({"title": "Plan", "file_name": "plan.pdf", "text": "sheet", "doc_kind": "plan"}),
        )
        .unwrap();
    let docs = QueryBus::execute(&eng, &human, "documents.list", &json!({})).unwrap();
    let version = docs[0]["current_version_id"].as_str().unwrap().to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "annotation.create",
            &json!({"document_version_id": version, "kind": "pin", "text": "Check corner"}),
        )
        .unwrap();
    let anns = QueryBus::execute(&eng, &human, "annotations.list", &json!({})).unwrap();
    assert_eq!(anns[0]["text"], "Check corner");
    let exported = CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "annotation.export",
            &json!({"document_version_id": version}),
        )
        .unwrap();
    let text = exported.data.unwrap()["changes"][0]["after"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.contains("Check corner") || text.contains("pin") || text.contains("Annotated"));
}

#[test]
fn p5_t11_t12_t13_t14_agent_safety() {
    let mut db = TempDb::seeded();
    seed_agent(&db);
    let job = setup_job(&mut db);
    let human = db.human();
    let agent = agent(&db);
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "change_order.create",
            &json!({"job_id": job, "title": "Agent preview", "co_kind": "client", "price_impact_minor": 10000, "cost_impact_minor": 4000, "schedule_impact_days": 1}),
        )
        .unwrap();
    let orders = QueryBus::execute(&eng, &human, "change_orders.list", &json!({"job_id": job})).unwrap();
    let id = orders[0]["id"].as_str().unwrap().to_string();
    let preview = QueryBus::execute(&eng, &human, "change_order.dry_run", &json!({"id": id})).unwrap();
    let mut dry = agent.clone();
    dry.dry_run = true;
    let dry_out = CommandBus::new()
        .execute(
            &mut eng,
            &dry,
            "change_order.propose",
            &json!({"job_id": job, "title": "Dry", "co_kind": "client", "price_impact_minor": 10000}),
        )
        .unwrap();
    assert!(dry_out.preview.unwrap().rollback_confirmed);
    let after = QueryBus::execute(&eng, &human, "change_orders.list", &json!({"job_id": job})).unwrap();
    assert_eq!(after.as_array().unwrap().len(), 1);
    CommandBus::new()
        .execute(&mut eng, &human, "change_order.approve", &json!({"id": id}))
        .unwrap();
    let job_row = QueryBus::execute(&eng, &human, "jobs.get", &json!({"id": job})).unwrap();
    assert_eq!(
        preview["contract_value_after_minor"].as_i64().unwrap(),
        job_row["contract_value_minor"].as_i64().unwrap()
    );
    let denied = CommandBus::new().execute(&mut eng, &agent, "change_order.approve", &json!({"id": id}));
    assert!(denied.is_err());
    let denied_pay = CommandBus::new().execute(&mut eng, &agent, "pay_run.mark_paid", &json!({"id": "x"}));
    assert!(denied_pay.is_err());
    let denied_override = CommandBus::new().execute(
        &mut eng,
        &agent,
        "compliance.override",
        &json!({"subcontractor_id": "x", "subject_table": "work_orders", "subject_id": "y", "reason": "no"}),
    );
    assert!(denied_override.is_err());
    let denied_notice = CommandBus::new().execute(&mut eng, &agent, "notice.send", &json!({}));
    assert!(denied_notice.is_err());
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "schedule.task_create",
            &json!({"job_id": job, "name": "Prep", "start_date": "2026-12-21", "duration_days": 2}),
        )
        .unwrap();
    let tasks = QueryBus::execute(&eng, &human, "schedule.tasks", &json!({})).unwrap();
    let task = tasks[0]["id"].as_str().unwrap().to_string();
    let ui = QueryBus::execute(&eng, &human, "schedule.get", &json!({"job_id": job})).unwrap();
    let mut dry = agent.clone();
    dry.dry_run = true;
    let reschedule = CommandBus::new()
        .execute(
            &mut eng,
            &dry,
            "schedule.propose_reschedule",
            &json!({"id": task, "start_date": "2026-12-22"}),
        )
        .unwrap();
    assert!(reschedule.preview.unwrap().rollback_confirmed);
    let ui_after = QueryBus::execute(&eng, &human, "schedule.get", &json!({"job_id": job})).unwrap();
    assert_eq!(ui["tasks"][0]["start_date"], ui_after["tasks"][0]["start_date"]);
    let staged_move = CommandBus::new()
        .execute(
            &mut eng,
            &agent,
            "schedule.propose_reschedule",
            &json!({"id": task, "start_date": "2026-12-22"}),
        )
        .unwrap();
    let move_id = staged_move.proposal.unwrap()["proposal_id"]
        .as_str()
        .unwrap()
        .to_string();
    approve_proposal(&mut eng, &human, &move_id).unwrap();
    let moved = QueryBus::execute(&eng, &human, "schedule.tasks", &json!({})).unwrap();
    assert_eq!(moved[0]["start_date"], "2026-12-22");
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "sub.create",
            &json!({"business_name": "Expiry Co", "tax_id": "11-1111111"}),
        )
        .unwrap();
    let sub = QueryBus::execute(&eng, &human, "subs.list", &json!({})).unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "compliance.upsert",
            &json!({"subcontractor_id": sub, "doc_kind": "coi_general_liability", "expires_on": "2027-01-05", "coverage_limit_minor": 100000000, "endorsement_additional_insured_ongoing": 1, "endorsement_additional_insured_completed_ops": 1, "endorsement_waiver_of_subrogation": 1, "endorsement_primary_noncontributory": 1}),
        )
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "events.scan", &json!({}))
        .unwrap();
    CommandBus::new()
        .execute(&mut eng, &human, "events.scan", &json!({}))
        .unwrap();
    let events = QueryBus::execute(&eng, &human, "events.list", &json!({})).unwrap();
    let expiring = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["event_type"] == "coi.expiring")
        .count();
    assert_eq!(expiring, 1);
}

#[test]
fn p5_daily_log_unique_and_weather_manual() {
    let mut db = TempDb::seeded();
    let job = setup_job(&mut db);
    let human = db.human();
    let mut eng = engine(&mut db);
    CommandBus::new()
        .execute(
            &mut eng,
            &human,
            "daily_log.create",
            &json!({"job_id": job, "log_date": "2026-12-20", "work_completed": "Prep"}),
        )
        .unwrap();
    let dup = CommandBus::new().execute(
        &mut eng,
        &human,
        "daily_log.create",
        &json!({"job_id": job, "log_date": "2026-12-20", "work_completed": "Again"}),
    );
    assert!(dup.is_err());
    let weather = QueryBus::execute(&eng, &human, "weather.provider", &json!({})).unwrap();
    assert_eq!(weather["provider"], "nws");
}
