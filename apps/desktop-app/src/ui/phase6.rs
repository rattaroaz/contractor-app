//! Phase 6 time, equipment, purchasing, job cost, and billing screens.

use eframe::egui::{self, Color32, RichText};
use serde_json::{Value, json};

use crate::app::{DesktopApp, compute_column_widths, left_cell, truncate_to_width};

/// Phase 6 UI state.
#[derive(Default)]
pub struct Phase6Ui {
    /// Selected job.
    pub job: String,
    /// Time tab.
    pub time_tab: String,
    /// Equipment tab.
    pub equip_tab: String,
    /// Purchasing tab.
    pub buy_tab: String,
    /// Job cost tab.
    pub cost_tab: String,
    /// Billing tab.
    pub bill_tab: String,
    /// Employee name.
    pub employee_name: String,
    /// Hours entry.
    pub hours: String,
    /// Selected time entry.
    pub time_id: String,
    /// Selected PO.
    pub po_id: String,
    /// Selected bill.
    pub bill_id: String,
    /// Selected invoice.
    pub invoice_id: String,
    /// AR aging keyboard row.
    pub aging_index: usize,
    /// Profitability group.
    pub group_by: String,
}

impl DesktopApp {
    pub(crate) fn seed_phase6_demo(&mut self) {
        self.seed_phase5_demo();
        let _ = self.runtime.command("phase6.ensure_defaults", &json!({}));
        if self.phase6.job.is_empty() {
            self.phase6.job = self.phase5.job.clone();
        }
        if self.phase6.time_tab.is_empty() {
            self.phase6.time_tab = "timesheet".into();
        }
        if self.phase6.equip_tab.is_empty() {
            self.phase6.equip_tab = "assets".into();
        }
        if self.phase6.buy_tab.is_empty() {
            self.phase6.buy_tab = "orders".into();
        }
        if self.phase6.cost_tab.is_empty() {
            self.phase6.cost_tab = "five".into();
        }
        if self.phase6.bill_tab.is_empty() {
            self.phase6.bill_tab = "invoices".into();
        }
        if self.phase6.hours.is_empty() {
            self.phase6.hours = "8".into();
        }
        if self.phase6.group_by.is_empty() {
            self.phase6.group_by = "trade".into();
        }
        let employees = rows(self.runtime.query("employees.list", &json!({})));
        if employees.is_empty() {
            let _ = self.runtime.command(
                "employee.create",
                &json!({"name": "Alex Rivera", "trade": "Paint", "pay_type": "hourly", "base_rate_minor": 2800, "burden_pct": "0.25", "billable_rate_minor": 6500}),
            );
            let employees = rows(self.runtime.query("employees.list", &json!({})));
            if let Some(employee) = employees.first()
                && !self.phase6.job.is_empty()
            {
                let _ = self.runtime.command(
                    "time.entry_create",
                    &json!({"employee_id": employee["id"], "job_id": self.phase6.job, "work_date": "2026-12-21", "hours": "8", "entry_source": "office_batch"}),
                );
            }
        }
        if rows(self.runtime.query("equipment.list", &json!({}))).is_empty() {
            let _ = self.runtime.command(
                "equipment.create",
                &json!({"name": "Sprayer", "asset_tag": "EQ-100", "kind": "sprayer", "internal_rate_minor": 4500, "rate_unit": "day"}),
            );
        }
        if rows(self.runtime.query("po.list", &json!({}))).is_empty() && !self.phase6.job.is_empty() {
            let vendor = self
                .runtime
                .command("vendor.create", &json!({"name": "Valley Supply"}))
                .ok();
            let _ = vendor;
            let vendors = rows(self.runtime.query("vendors.list", &json!({})));
            if let Some(vendor) = vendors
                .iter()
                .find(|row| row["name"] == "Valley Supply")
                .or(vendors.first())
            {
                let _ = self.runtime.command(
                    "po.create",
                    &json!({"vendor_id": vendor["id"], "job_id": self.phase6.job, "order_date": "2026-12-20", "expected_date": "2026-12-24", "ship_to": "Jobsite"}),
                );
                let pos = rows(self.runtime.query("po.list", &json!({})));
                if let Some(po) = pos.first() {
                    self.phase6.po_id = text(&po["id"]);
                    let _ = self.runtime.command(
                        "po.add_line",
                        &json!({"po_id": po["id"], "description": "Primer", "quantity": "10", "unit": "gal", "unit_cost_minor": 2500}),
                    );
                }
            }
        }
        let _ = self
            .runtime
            .command("billing.deposit_realize", &json!({"job_id": self.phase6.job}));
        let _ = self.runtime.command("job_cost.post_budget", &json!({}));
        let _ = self.runtime.command("events.scan_phase6", &json!({}));
    }

    pub(crate) fn draw_time(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Time tracking");
        self.record_widget(ui, &heading, "Time tracking");
        ui.horizontal(|ui| {
            for (id, label) in [
                ("timesheet", "Timesheet"),
                ("approval", "Approval"),
                ("certified", "Certified payroll"),
            ] {
                if ui.selectable_label(self.phase6.time_tab == id, label).clicked() {
                    self.phase6.time_tab = id.into();
                }
            }
        });
        match self.phase6.time_tab.as_str() {
            "approval" => self.draw_time_approval(ui),
            "certified" => self.draw_certified(ui),
            _ => self.draw_timesheet(ui),
        }
    }

    fn draw_timesheet(&mut self, ui: &mut egui::Ui) {
        let employees = rows(self.runtime.query("employees.list", &json!({})));
        let entries = rows(self.runtime.query("time.list_entries", &json!({})));
        ui.label("Office batch timesheet");
        egui::Grid::new("time-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Employee");
                let name = ui.add(egui::TextEdit::singleline(&mut self.phase6.employee_name).desired_width(240.0));
                self.record_widget(ui, &name, "Employee");
                ui.end_row();
                ui.label("Hours");
                let hours = ui.add(egui::TextEdit::singleline(&mut self.phase6.hours).desired_width(240.0));
                self.record_widget(ui, &hours, "Hours");
                ui.end_row();
            });
        let table: Vec<Vec<String>> = entries
            .iter()
            .map(|row| {
                let employee = employees
                    .iter()
                    .find(|emp| emp["id"] == row["employee_id"])
                    .map(|emp| text(&emp["name"]))
                    .unwrap_or_else(|| "Employee".into());
                vec![
                    employee,
                    text(&row["work_date"]),
                    text(&row["hours"]),
                    human(&text(&row["status"])),
                    human(&text(&row["entry_source"])),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Employee", "Date", "Hours", "Status", "Source"],
            &table,
            &[true, false, false, false, false],
            |app, index| {
                app.phase6.time_id = text(&entries[index]["id"]);
            },
        );
        let footer_h = 48.0;
        let _ = (ui.available_height() - footer_h).max(32.0);
        ui.horizontal(|ui| {
            let add = ui.button("Add employee");
            self.record_widget(ui, &add, "Add employee");
            if add.clicked() {
                let name = if self.phase6.employee_name.is_empty() {
                    "Alex Rivera"
                } else {
                    &self.phase6.employee_name
                };
                let _ = self.runtime.command("employee.create", &json!({"name": name, "trade": "Paint"}));
            }
            let save = ui.button("Save hours");
            self.record_widget(ui, &save, "Save hours");
            if save.clicked()
                && let Some(employee) = employees.first()
            {
                let _ = self.runtime.command(
                    "time.entry_create",
                    &json!({"employee_id": employee["id"], "job_id": self.phase6.job, "work_date": "2026-12-22", "hours": self.phase6.hours}),
                );
            }
            let submit = ui.button("Submit week");
            self.record_widget(ui, &submit, "Submit week");
            if submit.clicked() && !self.phase6.time_id.is_empty() {
                let _ = self.runtime.command("time.submit", &json!({"id": self.phase6.time_id}));
            }
        });
    }

    fn draw_time_approval(&mut self, ui: &mut egui::Ui) {
        let entries = rows(self.runtime.query("time.list_entries", &json!({})));
        let table: Vec<Vec<String>> = entries
            .iter()
            .map(|row| {
                let exception = if text(&row["hours"]).parse::<f64>().unwrap_or(0.0) > 10.0 {
                    "Overtime"
                } else {
                    ""
                };
                vec![
                    text(&row["work_date"]),
                    text(&row["hours"]),
                    human(&text(&row["status"])),
                    exception.into(),
                    money(&row["labor_cost_minor"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Date", "Hours", "Status", "Exception", "Labor cost"],
            &table,
            &[false, false, false, true, false],
            |app, index| {
                app.phase6.time_id = text(&entries[index]["id"]);
            },
        );
        ui.horizontal(|ui| {
            let approve = ui.button("Approve timesheet");
            self.record_widget(ui, &approve, "Approve timesheet");
            if approve.clicked() && !self.phase6.time_id.is_empty() {
                let _ = self
                    .runtime
                    .command("time.approve", &json!({"id": self.phase6.time_id}));
            }
            let undo = ui.button("Unapprove");
            self.record_widget(ui, &undo, "Unapprove");
            if undo.clicked() && !self.phase6.time_id.is_empty() {
                let _ = self
                    .runtime
                    .command("time.unapprove", &json!({"id": self.phase6.time_id}));
            }
        });
    }

    fn draw_certified(&mut self, ui: &mut egui::Ui) {
        ui.label("Certified payroll export uses WH-347 columns 6B fringe credit and 6C cash in lieu.");
        let export = ui.button("Export certified payroll");
        self.record_widget(ui, &export, "Export certified payroll");
        if export.clicked() {
            let _ = self.runtime.command(
                "time.certified_export",
                &json!({"job_id": self.phase6.job, "week_start": "2026-12-14"}),
            );
        }
    }

    pub(crate) fn draw_equipment(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Equipment");
        self.record_widget(ui, &heading, "Equipment");
        ui.horizontal(|ui| {
            for (id, label) in [("assets", "Assets"), ("usage", "Usage"), ("maint", "Maintenance")] {
                if ui.selectable_label(self.phase6.equip_tab == id, label).clicked() {
                    self.phase6.equip_tab = id.into();
                }
            }
        });
        match self.phase6.equip_tab.as_str() {
            "usage" => {
                let usage = rows(self.runtime.query("equipment.usage", &json!({})));
                let table: Vec<Vec<String>> = usage
                    .iter()
                    .map(|row| {
                        vec![
                            text(&row["checked_out_at"]),
                            text(&row["checked_in_at"]),
                            text(&row["quantity"]),
                            money(&row["charged_minor"]),
                        ]
                    })
                    .collect();
                self.draw_phase6_table(
                    ui,
                    &["Out", "In", "Qty", "Charged"],
                    &table,
                    &[true, true, false, false],
                    |_, _| {},
                );
            }
            "maint" => {
                let rows_v = rows(self.runtime.query("equipment.maintenance", &json!({})));
                let table: Vec<Vec<String>> = rows_v
                    .iter()
                    .map(|row| {
                        vec![
                            human(&text(&row["schedule_kind"])),
                            text(&row["due_on"]),
                            human(&text(&row["status"])),
                        ]
                    })
                    .collect();
                self.draw_phase6_table(
                    ui,
                    &["Kind", "Due", "Status"],
                    &table,
                    &[false, false, false],
                    |_, _| {},
                );
                let add = ui.button("Schedule maintenance");
                self.record_widget(ui, &add, "Schedule maintenance");
                if add.clicked()
                    && let Some(eq) = rows(self.runtime.query("equipment.list", &json!({}))).first()
                {
                    let _ = self.runtime.command(
                        "equipment.maintenance_create",
                        &json!({"equipment_id": eq["id"], "schedule_kind": "date", "due_on": "2026-12-28"}),
                    );
                }
            }
            _ => {
                let assets = rows(self.runtime.query("equipment.list", &json!({})));
                let table: Vec<Vec<String>> = assets
                    .iter()
                    .map(|row| {
                        vec![
                            text(&row["name"]),
                            text(&row["asset_tag"]),
                            human(&text(&row["kind"])),
                            money(&row["internal_rate_minor"]),
                            human(&text(&row["status"])),
                        ]
                    })
                    .collect();
                self.draw_phase6_table(
                    ui,
                    &["Name", "Tag", "Kind", "Rate", "Status"],
                    &table,
                    &[true, false, false, false, false],
                    |_, _| {},
                );
                ui.horizontal(|ui| {
                    let checkout = ui.button("Check out");
                    self.record_widget(ui, &checkout, "Check out");
                    if checkout.clicked()
                        && let Some(eq) = assets.first()
                    {
                        let _ = self.runtime.command(
                            "equipment.checkout",
                            &json!({"equipment_id": eq["id"], "job_id": self.phase6.job, "quantity": "1"}),
                        );
                    }
                    let checkin = ui.button("Check in");
                    self.record_widget(ui, &checkin, "Check in");
                    if checkin.clicked()
                        && let Some(usage) = rows(self.runtime.query("equipment.usage", &json!({})))
                            .into_iter()
                            .find(|row| row["checked_in_at"].is_null() || text(&row["checked_in_at"]).is_empty())
                    {
                        let _ = self
                            .runtime
                            .command("equipment.checkin", &json!({"id": usage["id"], "quantity": "1"}));
                    }
                });
            }
        }
    }

    pub(crate) fn draw_purchasing(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Purchasing");
        self.record_widget(ui, &heading, "Purchasing");
        ui.horizontal(|ui| {
            for (id, label) in [
                ("orders", "Orders"),
                ("receive", "Receiving"),
                ("bills", "Bills"),
                ("match", "3-way match"),
                ("backorder", "Backorders"),
                ("expense", "Expenses"),
            ] {
                if ui.selectable_label(self.phase6.buy_tab == id, label).clicked() {
                    self.phase6.buy_tab = id.into();
                }
            }
        });
        match self.phase6.buy_tab.as_str() {
            "receive" => self.draw_receiving(ui),
            "bills" => self.draw_bills(ui),
            "match" => self.draw_match(ui),
            "backorder" => self.draw_backorders(ui),
            "expense" => self.draw_expenses(ui),
            _ => self.draw_pos(ui),
        }
    }

    fn draw_pos(&mut self, ui: &mut egui::Ui) {
        let pos = rows(self.runtime.query("po.list", &json!({})));
        let table: Vec<Vec<String>> = pos
            .iter()
            .map(|row| {
                vec![
                    text(&row["po_number"]),
                    human(&text(&row["status"])),
                    text(&row["order_date"]),
                    money(&row["total_minor"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["PO", "Status", "Date", "Total"],
            &table,
            &[false, false, false, false],
            |app, index| {
                app.phase6.po_id = text(&pos[index]["id"]);
            },
        );
        ui.horizontal(|ui| {
            let issue = ui.button("Issue PO");
            self.record_widget(ui, &issue, "Issue PO");
            if issue.clicked() && !self.phase6.po_id.is_empty() {
                let _ = self.runtime.command("po.issue", &json!({"id": self.phase6.po_id}));
            }
            let from_est = ui.button("POs from estimate");
            self.record_widget(ui, &from_est, "POs from estimate");
            if from_est.clicked()
                && let Some(est) = rows(self.runtime.query("estimates.list", &json!({}))).first()
            {
                let _ = self
                    .runtime
                    .command("po.from_estimate", &json!({"estimate_id": est["id"]}));
            }
        });
    }

    fn draw_receiving(&mut self, ui: &mut egui::Ui) {
        let receipts = rows(self.runtime.query("receiving.list", &json!({})));
        let table: Vec<Vec<String>> = receipts
            .iter()
            .map(|row| {
                vec![
                    text(&row["received_date"]),
                    text(&row["packing_slip_no"]),
                    text(&row["received_by"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Date", "Packing slip", "Received by"],
            &table,
            &[false, true, true],
            |_, _| {},
        );
        let receive = ui.button("Receive PO");
        self.record_widget(ui, &receive, "Receive PO");
        if receive.clicked() && !self.phase6.po_id.is_empty() {
            let _ = self.runtime.command(
                "receiving.create",
                &json!({"po_id": self.phase6.po_id, "received_date": "2026-12-20", "received_by": "Office", "packing_slip_no": "PS-1"}),
            );
        }
    }

    fn draw_bills(&mut self, ui: &mut egui::Ui) {
        let bills = rows(self.runtime.query("bills.list", &json!({})));
        let table: Vec<Vec<String>> = bills
            .iter()
            .map(|row| {
                vec![
                    text(&row["bill_number"]),
                    human(&text(&row["match_status"])),
                    human(&text(&row["status"])),
                    money(&row["total_minor"]),
                    text(&row["due_date"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Bill", "Match", "Status", "Total", "Due"],
            &table,
            &[false, false, false, false, false],
            |app, index| {
                app.phase6.bill_id = text(&bills[index]["id"]);
            },
        );
        ui.label("Attach a receipt from a local folder, or enter the bill manually if OCR is unavailable.");
        ui.horizontal(|ui| {
            let add = ui.button("Enter bill");
            self.record_widget(ui, &add, "Enter bill");
            if add.clicked() {
                let vendors = rows(self.runtime.query("vendors.list", &json!({})));
                if let Some(vendor) = vendors.first() {
                    let _ = self.runtime.command(
                        "bill.create",
                        &json!({"vendor_id": vendor["id"], "job_id": self.phase6.job, "po_id": self.phase6.po_id, "bill_number": "B-100", "bill_date": "2026-12-20", "due_date": "2027-01-19"}),
                    );
                    let bills = rows(self.runtime.query("bills.list", &json!({})));
                    if let Some(bill) = bills.last() {
                        self.phase6.bill_id = text(&bill["id"]);
                        if let Ok(detail) = self.runtime.query("po.get", &json!({"id": self.phase6.po_id}))
                            && let Some(line) = detail["lines"].as_array().and_then(|a| a.first())
                        {
                            let _ = self.runtime.command(
                                "bill.add_line",
                                &json!({"bill_id": bill["id"], "po_line_id": line["id"], "description": line["description"], "quantity": line["quantity"], "unit_cost_minor": line["unit_cost_minor"], "cost_code_id": line["cost_code_id"]}),
                            );
                        }
                    }
                }
            }
            let ocr = ui.button("Stage receipt");
            self.record_widget(ui, &ocr, "Stage receipt");
            if ocr.clicked() {
                let _ = self.runtime.command(
                    "ocr.stage_receipt",
                    &json!({"job_id": self.phase6.job, "receipt_text": "Primer 10 gal", "total_minor": 25000}),
                );
            }
        });
    }

    fn draw_match(&mut self, ui: &mut egui::Ui) {
        let bills = rows(self.runtime.query("bills.list", &json!({})));
        let table: Vec<Vec<String>> = bills
            .iter()
            .map(|row| {
                vec![
                    text(&row["bill_number"]),
                    human(&text(&row["match_status"])),
                    text(&row["match_reasons"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Bill", "Match", "Reasons"],
            &table,
            &[false, false, true],
            |app, index| {
                app.phase6.bill_id = text(&bills[index]["id"]);
            },
        );
        ui.horizontal(|ui| {
            let run = ui.button("Run 3-way match");
            self.record_widget(ui, &run, "Run 3-way match");
            if run.clicked() && !self.phase6.bill_id.is_empty() {
                let _ = self
                    .runtime
                    .command("bill.match", &json!({"bill_id": self.phase6.bill_id}));
            }
            let approve = ui.button("Approve bill");
            self.record_widget(ui, &approve, "Approve bill");
            if approve.clicked() && !self.phase6.bill_id.is_empty() {
                let _ = self.runtime.command(
                    "bill.approve",
                    &json!({"id": self.phase6.bill_id, "review_exception": true}),
                );
            }
        });
    }

    fn draw_backorders(&mut self, ui: &mut egui::Ui) {
        let rows_v = rows(self.runtime.query("backorders.list", &json!({})));
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| {
                vec![
                    text(&row["po_number"]),
                    text(&row["description"]),
                    text(&row["outstanding"]),
                    text(&row["expected_date"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["PO", "Item", "Outstanding", "Expected"],
            &table,
            &[false, true, false, false],
            |_, _| {},
        );
    }

    fn draw_expenses(&mut self, ui: &mut egui::Ui) {
        let expenses = rows(self.runtime.query("expenses.list", &json!({})));
        let table: Vec<Vec<String>> = expenses
            .iter()
            .map(|row| {
                vec![
                    text(&row["expense_date"]),
                    text(&row["vendor_name"]),
                    human(&text(&row["method"])),
                    money(&row["amount_minor"]),
                    human(&text(&row["status"])),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Date", "Vendor", "Method", "Amount", "Status"],
            &table,
            &[false, true, false, false, false],
            |_, _| {},
        );
        let add = ui.button("Add expense");
        self.record_widget(ui, &add, "Add expense");
        if add.clicked() {
            let _ = self.runtime.command(
                "expense.create",
                &json!({"job_id": self.phase6.job, "expense_date": "2026-12-20", "vendor_name": "Hardware", "method": "card", "amount_minor": 4599}),
            );
        }
    }

    pub(crate) fn draw_job_cost(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Job cost");
        self.record_widget(ui, &heading, "Job cost");
        if let Ok(alerts) = self.runtime.query("job_cost.alerts", &json!({}))
            && let Some(rows_v) = alerts.as_array()
            && !rows_v.is_empty()
        {
            let color = warning_color(self.runtime.settings.theme == "dark");
            let label = if rows_v.len() == 1 {
                "1 margin alert".to_string()
            } else {
                format!("{} margin alerts", rows_v.len())
            };
            ui.colored_label(color, label);
        }
        ui.horizontal(|ui| {
            for (id, label) in [
                ("five", "Five column"),
                ("wip", "WIP"),
                ("profit", "Profitability"),
                ("snap", "Snapshots"),
            ] {
                if ui.selectable_label(self.phase6.cost_tab == id, label).clicked() {
                    self.phase6.cost_tab = id.into();
                }
            }
        });
        match self.phase6.cost_tab.as_str() {
            "wip" => self.draw_wip(ui),
            "profit" => self.draw_profit(ui),
            "snap" => self.draw_snapshots(ui),
            _ => self.draw_five(ui),
        }
    }

    fn draw_five(&mut self, ui: &mut egui::Ui) {
        let five = self
            .runtime
            .query("job_cost.get_five_column", &json!({"job_id": self.phase6.job}))
            .unwrap_or(json!({}));
        ui.label(format!(
            "Revised {} | Committed {} | Actual {} | EAC {} | Margin {}",
            money(&five["revised_budget_minor"]),
            money(&five["committed_minor"]),
            money(&five["actual_minor"]),
            money(&five["eac_minor"]),
            money(&five["projected_margin_minor"])
        ));
        let rows_v = five["rows"].as_array().cloned().unwrap_or_default();
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| {
                vec![
                    if text(&row["cost_code_id"]).is_empty() {
                        "Job".into()
                    } else {
                        "Cost code".into()
                    },
                    money(&row["budget_minor"]),
                    money(&row["approved_co_minor"]),
                    money(&row["revised_budget_minor"]),
                    money(&row["committed_minor"]),
                    money(&row["actual_minor"]),
                    money(&row["etc_minor"]),
                    money(&row["eac_minor"]),
                    money(&row["projected_variance_minor"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &[
                "Code",
                "Budget",
                "COs",
                "Revised",
                "Committed",
                "Actual",
                "ETC",
                "EAC",
                "Variance",
            ],
            &table,
            &[true, false, false, false, false, false, false, false, false],
            |_, _| {},
        );
        let ledger = rows(self.runtime.query(
            "job_cost.ledger",
            &json!({"job_id": self.phase6.job, "column_kind": "actual"}),
        ));
        ui.label("Actual postings");
        let ledger_rows: Vec<Vec<String>> = ledger
            .iter()
            .map(|row| {
                vec![
                    human(&text(&row["source_table"])),
                    money(&row["amount_minor"]),
                    text(&row["posted_at"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Source", "Amount", "Posted"],
            &ledger_rows,
            &[true, false, true],
            |_, _| {},
        );
        ui.horizontal(|ui| {
            let forecast = ui.button("Forecast adjust");
            self.record_widget(ui, &forecast, "Forecast adjust");
            if forecast.clicked() {
                let _ = self.runtime.command(
                    "job_cost.forecast",
                    &json!({"job_id": self.phase6.job, "amount_minor": 0, "pm_etc_override_minor": five["etc_minor"]}),
                );
            }
            let export = ui.button("Export CSV");
            self.record_widget(ui, &export, "Export CSV");
            if export.clicked() {
                let _ = self
                    .runtime
                    .command("job_cost.export", &json!({"job_id": self.phase6.job}));
            }
        });
    }

    fn draw_wip(&mut self, ui: &mut egui::Ui) {
        let rows_v = rows(self.runtime.query("job_cost.get_wip", &json!({})));
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| {
                vec![
                    text(&row["job_number"]),
                    money(&row["revised_contract_minor"]),
                    money(&row["cost_to_date_minor"]),
                    format!("{}%", row["pct_complete_bp"].as_i64().unwrap_or(0) / 100),
                    money(&row["earned_revenue_minor"]),
                    money(&row["billed_to_date_minor"]),
                    money(&row["overbilling_minor"]),
                    money(&row["underbilling_minor"]),
                    money(&row["backlog_minor"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &[
                "Job", "Contract", "Cost", "Complete", "Earned", "Billed", "Over", "Under", "Backlog",
            ],
            &table,
            &[false, false, false, false, false, false, false, false, false],
            |_, _| {},
        );
    }

    fn draw_profit(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for group in ["trade", "pm", "estimator", "client_type", "lead_source"] {
                if ui
                    .selectable_label(self.phase6.group_by == group, profit_group_label(group))
                    .clicked()
                {
                    self.phase6.group_by = group.into();
                }
            }
        });
        let rows_v = rows(
            self.runtime
                .query("job_cost.profitability", &json!({"group_by": self.phase6.group_by})),
        );
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| {
                vec![
                    human(&text(&row["group"])),
                    money(&row["revenue_minor"]),
                    money(&row["eac_minor"]),
                    money(&row["margin_minor"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Group", "Revenue", "EAC", "Margin"],
            &table,
            &[true, false, false, false],
            |_, _| {},
        );
    }

    fn draw_snapshots(&mut self, ui: &mut egui::Ui) {
        let rows_v = rows(self.runtime.query("job_cost.snapshots", &json!({})));
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| vec![text(&row["period_month"]), text(&row["payload_json"])])
            .collect();
        self.draw_phase6_table(ui, &["Period", "Snapshot"], &table, &[false, true], |_, _| {});
        let save = ui.button("Close period");
        self.record_widget(ui, &save, "Close period");
        if save.clicked() {
            let _ = self.runtime.command(
                "job_cost.snapshot",
                &json!({"job_id": self.phase6.job, "period_month": "2026-12"}),
            );
        }
    }

    pub(crate) fn draw_billing(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Invoices & Billing");
        self.record_widget(ui, &heading, "Billing");
        ui.horizontal(|ui| {
            for (id, label) in [
                ("invoices", "Invoices"),
                ("sov", "SOV"),
                ("progress", "Progress"),
                ("pay", "Payments"),
                ("aging", "AR aging"),
                ("cash", "Cash flow"),
                ("remind", "Reminders"),
            ] {
                if ui.selectable_label(self.phase6.bill_tab == id, label).clicked() {
                    self.phase6.bill_tab = id.into();
                }
            }
        });
        match self.phase6.bill_tab.as_str() {
            "sov" => self.draw_sov(ui),
            "progress" => self.draw_progress(ui),
            "pay" => self.draw_payments(ui),
            "aging" => self.draw_aging(ui),
            "cash" => self.draw_cash(ui),
            "remind" => self.draw_reminders(ui),
            _ => self.draw_invoices(ui),
        }
    }

    fn draw_invoices(&mut self, ui: &mut egui::Ui) {
        let invoices = rows(self.runtime.query("billing.list_invoices", &json!({})));
        if invoices.is_empty() {
            let palette = self.palette();
            if crate::ui::theme::empty_state(
                ui,
                palette,
                "No invoices yet",
                "Create an invoice from a job to bill the client.",
                "+ New Invoice",
            ) {
                let _ = self.runtime.command(
                    "invoice.create",
                    &json!({"job_id": self.phase6.job, "invoice_kind": "progress", "subtotal_minor": 100000, "title": "Progress"}),
                );
            }
            return;
        }
        let table: Vec<Vec<String>> = invoices
            .iter()
            .map(|row| {
                vec![
                    text(&row["invoice_number"]),
                    human(&text(&row["invoice_kind"])),
                    human(&text(&row["status"])),
                    money(&row["total_minor"]),
                    money(&row["balance_minor"]),
                    text(&row["due_date"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Invoice", "Kind", "Status", "Total", "Balance", "Due"],
            &table,
            &[false, false, false, false, false, false],
            |app, index| {
                app.phase6.invoice_id = text(&invoices[index]["id"]);
            },
        );
        ui.horizontal(|ui| {
            let draft = ui.button("Draft invoice");
            self.record_widget(ui, &draft, "Draft invoice");
            if draft.clicked() {
                let _ = self.runtime.command(
                    "invoice.create",
                    &json!({"job_id": self.phase6.job, "invoice_kind": "progress", "subtotal_minor": 100000, "title": "Progress"}),
                );
            }
            let post = ui.button("Post invoice");
            self.record_widget(ui, &post, "Post invoice");
            if post.clicked() && !self.phase6.invoice_id.is_empty() {
                let _ = self.runtime.command("invoice.post", &json!({"id": self.phase6.invoice_id}));
            }
            let pdf = ui.button("Invoice PDF");
            self.record_widget(ui, &pdf, "Invoice PDF");
            if pdf.clicked() && !self.phase6.invoice_id.is_empty() {
                let _ = self.runtime.command("invoice.pdf", &json!({"id": self.phase6.invoice_id}));
            }
            let draw = ui.button("Progress draw");
            self.record_widget(ui, &draw, "Progress draw");
            if draw.clicked() {
                let _ = self.runtime.command("billing.progress_draw", &json!({"job_id": self.phase6.job}));
            }
            let tm = ui.button("T&M invoice");
            self.record_widget(ui, &tm, "T&M invoice");
            if tm.clicked() {
                let _ = self.runtime.command("billing.tm_draft", &json!({"job_id": self.phase6.job, "materials_cost_minor": 0}));
            }
        });
    }

    fn draw_sov(&mut self, ui: &mut egui::Ui) {
        let detail = self
            .runtime
            .query("billing.get_sov", &json!({"job_id": self.phase6.job}))
            .unwrap_or(json!({}));
        let lines = detail["lines"].as_array().cloned().unwrap_or_default();
        let table: Vec<Vec<String>> = lines
            .iter()
            .map(|row| {
                vec![
                    text(&row["item_no"]),
                    text(&row["description"]),
                    money(&row["scheduled_value_minor"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Item", "Description", "Scheduled"],
            &table,
            &[false, true, false],
            |_, _| {},
        );
        let create = ui.button("Create SOV");
        self.record_widget(ui, &create, "Create SOV");
        if create.clicked() {
            let _ = self.runtime.command(
                "sov.create",
                &json!({"job_id": self.phase6.job, "retainage_pct": "0.10"}),
            );
            if let Ok(detail) = self
                .runtime
                .query("billing.get_sov", &json!({"job_id": self.phase6.job}))
                && let Some(sov) = detail["sov"].as_array().and_then(|a| a.first())
            {
                let job = rows(self.runtime.query("jobs.list", &json!({})))
                    .into_iter()
                    .find(|row| text(&row["id"]) == self.phase6.job);
                let value = job.and_then(|row| row["contract_value_minor"].as_i64()).unwrap_or(0);
                let _ = self.runtime.command(
                    "sov.add_line",
                    &json!({"sov_id": sov["id"], "item_no": "1", "description": "Contract", "scheduled_value_minor": value, "sort_order": 1}),
                );
            }
        }
    }

    fn draw_progress(&mut self, ui: &mut egui::Ui) {
        let apps = rows(self.runtime.query("progress.list", &json!({})));
        let table: Vec<Vec<String>> = apps
            .iter()
            .map(|row| {
                vec![
                    format!("{}", row["application_no"].as_i64().unwrap_or(0)),
                    text(&row["period_to"]),
                    human(&text(&row["status"])),
                    money(&row["current_payment_due_minor"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["App", "Period", "Status", "Due"],
            &table,
            &[false, false, false, false],
            |_, _| {},
        );
        ui.label("AIA-style application (not a licensed official AIA form).");
        let create = ui.button("New application");
        self.record_widget(ui, &create, "New application");
        if create.clicked()
            && let Ok(detail) = self
                .runtime
                .query("billing.get_sov", &json!({"job_id": self.phase6.job}))
            && let Some(sov) = detail["sov"].as_array().and_then(|a| a.first())
        {
            let _ = self.runtime.command(
                "progress.create",
                &json!({"sov_id": sov["id"], "period_to": "2026-12-31", "lines": [{"item_no": "1", "this_period_minor": 25000, "stored_materials_minor": 0}]}),
            );
        }
    }

    fn draw_payments(&mut self, ui: &mut egui::Ui) {
        let payments = rows(self.runtime.query("payments.list", &json!({})));
        let table: Vec<Vec<String>> = payments
            .iter()
            .map(|row| {
                vec![
                    text(&row["received_date"]),
                    human(&text(&row["method"])),
                    money(&row["amount_minor"]),
                    text(&row["reference"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Date", "Method", "Amount", "Reference"],
            &table,
            &[false, false, false, true],
            |_, _| {},
        );
        ui.horizontal(|ui| {
            let record = ui.button("Record payment");
            self.record_widget(ui, &record, "Record payment");
            if record.clicked() && !self.phase6.invoice_id.is_empty() {
                let invoices = rows(self.runtime.query("billing.list_invoices", &json!({})));
                if let Some(invoice) = invoices.iter().find(|row| text(&row["id"]) == self.phase6.invoice_id) {
                    let _ = self.runtime.command(
                        "payment.record",
                        &json!({"invoice_id": invoice["id"], "account_id": invoice["account_id"], "amount_minor": 10000, "method": "check", "reference": "1001", "received_date": "2026-12-20"}),
                    );
                }
            }
            let credit = ui.button("Credit memo");
            self.record_widget(ui, &credit, "Credit memo");
            if credit.clicked() && !self.phase6.invoice_id.is_empty() {
                let _ = self.runtime.command(
                    "credit.create",
                    &json!({"invoice_id": self.phase6.invoice_id, "amount_minor": 1000}),
                );
            }
            let release = ui.button("Release retainage");
            self.record_widget(ui, &release, "Release retainage");
            if release.clicked() {
                let _ = self
                    .runtime
                    .command("retainage.release", &json!({"job_id": self.phase6.job}));
            }
        });
    }

    fn draw_aging(&mut self, ui: &mut egui::Ui) {
        let rows_v = rows(self.runtime.query("billing.ar_aging", &json!({"as_of": "2026-12-20"})));
        if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            self.phase6.aging_index = (self.phase6.aging_index + 1).min(rows_v.len().saturating_sub(1));
        }
        if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            self.phase6.aging_index = self.phase6.aging_index.saturating_sub(1);
        }
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| {
                vec![
                    text(&row["invoice_number"]),
                    money(&row["current_minor"]),
                    money(&row["over_30_minor"]),
                    money(&row["over_60_minor"]),
                    money(&row["over_90_minor"]),
                    money(&row["over_120_minor"]),
                    money(&row["open_bal_minor"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Invoice", "Current", ">30", ">60", ">90", ">120", "Open Bal"],
            &table,
            &[false, false, false, false, false, false, false],
            |app, index| {
                app.phase6.aging_index = index;
            },
        );
        if rows_v.is_empty() {
            ui.label("No open receivables");
        } else {
            ui.label(format!("Selected row {}", self.phase6.aging_index + 1));
        }
    }

    fn draw_cash(&mut self, ui: &mut egui::Ui) {
        let rows_v = rows(self.runtime.query("billing.cash_flow_forecast", &json!({})));
        ui.horizontal(|ui| {
            for row in &rows_v {
                let net = row["net_minor"].as_i64().unwrap_or(0);
                let height = ((net.unsigned_abs() as f32) / 5000.0).clamp(8.0, 64.0);
                let color = if net >= 0 {
                    Color32::from_rgb(31, 78, 121)
                } else {
                    warning_color(self.runtime.settings.theme == "dark")
                };
                let (rect, response) = ui.allocate_exact_size(egui::vec2(16.0, height), egui::Sense::hover());
                ui.painter().rect_filled(rect, 0.0, color);
                self.record_widget(ui, &response, &format!("week {}", text(&row["week"])));
            }
        });
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| {
                vec![
                    text(&row["week"]),
                    money(&row["ar_in_minor"]),
                    money(&row["ap_out_minor"]),
                    money(&row["sub_out_minor"]),
                    money(&row["net_minor"]),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Week", "AR", "AP", "Subs", "Net"],
            &table,
            &[false, false, false, false, false],
            |_, _| {},
        );
    }

    fn draw_reminders(&mut self, ui: &mut egui::Ui) {
        let rows_v = rows(self.runtime.query("billing.reminders", &json!({})));
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| {
                vec![
                    format!("{}", row["days_overdue"].as_i64().unwrap_or(0)),
                    text(&row["draft_text"]),
                    human(&text(&row["status"])),
                ]
            })
            .collect();
        self.draw_phase6_table(
            ui,
            &["Days", "Draft", "Status"],
            &table,
            &[false, true, false],
            |_, _| {},
        );
        let generate = ui.button("Generate reminders");
        self.record_widget(ui, &generate, "Generate reminders");
        if generate.clicked() {
            let _ = self.runtime.command("reminder.generate", &json!({}));
        }
    }

    fn draw_phase6_table(
        &mut self,
        ui: &mut egui::Ui,
        headers: &[&str],
        rows: &[Vec<String>],
        truncatable: &[bool],
        mut on_click: impl FnMut(&mut Self, usize),
    ) {
        let gap = 8.0;
        let avail = ui.available_width();
        let widths = compute_column_widths(ui, headers, rows, avail, gap, truncatable);
        let footer_h = 56.0;
        let height = (ui.available_height() - footer_h).max(72.0);
        let palette = self.palette();
        crate::ui::theme::card_frame(palette).show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt(headers.join("-"))
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .max_height(height)
                .show(ui, |ui| {
                    crate::ui::theme::paint_header_band(ui, palette, 32.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.set_min_height(32.0);
                        for (name, width) in headers.iter().zip(widths.iter()) {
                            let response = left_cell(ui, *width, RichText::new(*name).strong(), false);
                            self.record_widget(ui, &response, name);
                        }
                    });
                    ui.separator();
                    for (index, row) in rows.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let mut clicked = false;
                            for ((name, width), value) in headers.iter().zip(widths.iter()).zip(row.iter()) {
                                if crate::ui::theme::is_status_column(name) {
                                    let response = crate::ui::theme::status_cell(ui, palette, *width, value);
                                    self.record_widget(ui, &response, &format!("{name} {value}"));
                                    if response.clicked() {
                                        clicked = true;
                                    }
                                    continue;
                                }
                                let shown = truncate_to_width(ui, value, *width);
                                let response = left_cell(ui, *width, shown.as_str(), true);
                                if shown != *value && (response.hovered() || response.has_focus()) {
                                    response.clone().on_hover_text(value);
                                }
                                self.record_widget(ui, &response, &format!("{name} {value}"));
                                if response.clicked() {
                                    clicked = true;
                                }
                            }
                            if clicked {
                                on_click(self, index);
                            }
                        });
                        ui.separator();
                    }
                });
        });
    }
}

fn rows(result: Result<Value, String>) -> Vec<Value> {
    result.ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn money(value: &Value) -> String {
    money_i(value.as_i64().unwrap_or(0))
}

fn money_i(minor: i64) -> String {
    ca_core_domain::format_currency_minor(minor)
}

fn profit_group_label(group: &str) -> String {
    match group {
        "pm" => "PM".into(),
        "trade" => "Trade".into(),
        "estimator" => "Estimator".into(),
        "client_type" => "Client type".into(),
        "lead_source" => "Lead source".into(),
        other => human(other),
    }
}

fn human(status: &str) -> String {
    let mut chars = status.replace('_', " ");
    if let Some(first) = chars.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    chars
}

fn warning_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(245, 166, 35)
    } else {
        Color32::from_rgb(154, 72, 0)
    }
}
