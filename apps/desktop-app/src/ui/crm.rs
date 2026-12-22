//! Phase 2 CRM, jobs, search, and import screens. Writes go through app-commands.

use eframe::egui::{self, RichText};
use serde_json::{Value, json};

use crate::app::{DesktopApp, Section, compute_column_widths, left_cell, round_up_8, text_width, truncate_to_width};
use crate::ui::theme::{self, Palette};

/// CRM UI state.
#[derive(Default)]
pub struct CrmState {
    /// Selected account.
    pub selected_account: String,
    /// Selected lead.
    pub selected_lead: String,
    /// Selected job.
    pub selected_job: String,
    /// Client tab.
    pub client_tab: String,
    /// Job tab.
    pub job_tab: String,
    /// Lead view: kanban or table.
    pub lead_view: String,
    /// Form fields.
    pub name: String,
    /// Phone.
    pub phone: String,
    /// Email.
    pub email: String,
    /// Extra field.
    pub extra: String,
    /// Filter.
    pub filter: String,
    /// Duplicate warning.
    pub duplicate_warning: String,
    /// Import text.
    pub import_text: String,
    /// Import kind.
    pub import_kind: String,
    /// Timeline body.
    pub timeline_body: String,
    /// Unsaved form.
    pub dirty: bool,
}

impl CrmState {
    /// Start a new-record form for the current section.
    pub fn begin_new(&mut self, section: Section) {
        self.name.clear();
        self.phone.clear();
        self.email.clear();
        self.extra.clear();
        self.dirty = true;
        match section {
            Section::Clients => self.client_tab = "form".into(),
            Section::Leads => self.lead_view = "form".into(),
            Section::Jobs => self.job_tab = "form".into(),
            _ => {}
        }
    }
}

impl DesktopApp {
    pub(crate) fn draw_dashboard(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        let heading = theme::page_title(ui, "Dashboard");
        self.record_widget(ui, &heading, "Dashboard");
        let widgets = self.runtime.query("dashboard.widgets", &json!({})).unwrap_or(json!({}));
        let open_leads = widgets["open_leads"]
            .as_u64()
            .or(widgets["open_leads"].as_i64().map(|n| n as u64))
            .unwrap_or(0);
        let active_jobs = widgets["active_jobs"]
            .as_u64()
            .or(widgets["active_jobs"].as_i64().map(|n| n as u64))
            .unwrap_or(0);
        let pending_estimates = self
            .runtime
            .query("estimates.list", &json!({}))
            .ok()
            .and_then(|v| {
                v.as_array()
                    .map(|rows| rows.iter().filter(|r| r["status"] != "approved").count() as u64)
            })
            .unwrap_or(0);
        let unpaid = self
            .runtime
            .query("billing.list_invoices", &json!({}))
            .ok()
            .and_then(|v| {
                v.as_array().map(|rows| {
                    rows.iter()
                        .filter(|r| r["balance_minor"].as_i64().unwrap_or(0) > 0 || r["status"] == "posted")
                        .count() as u64
                })
            })
            .unwrap_or(0);
        let clients = self
            .runtime
            .query("crm.list_accounts", &json!({}))
            .ok()
            .and_then(|v| v.as_array().map(Vec::len))
            .unwrap_or(0);
        let jobs = self
            .runtime
            .query("jobs.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().map(Vec::len))
            .unwrap_or(0);
        ui.add_space(8.0);
        let mut kpi_target = None;
        ui.columns(4, |cols| {
            if kpi_card(&mut cols[0], palette, "Open Leads", open_leads, "Needs a follow-up") {
                kpi_target = Some(Section::Leads);
            }
            if kpi_card(&mut cols[1], palette, "Active Jobs", active_jobs, "In the field") {
                kpi_target = Some(Section::Jobs);
            }
            if kpi_card(
                &mut cols[2],
                palette,
                "Pending Estimates",
                pending_estimates,
                "Waiting on a decision",
            ) {
                kpi_target = Some(Section::Estimates);
            }
            if kpi_card(&mut cols[3], palette, "Unpaid Invoices", unpaid, "Collect what is owed") {
                kpi_target = Some(Section::Billing);
            }
        });
        if let Some(section) = kpi_target {
            self.section = section;
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if theme::secondary_button(ui, palette, "+ New Client").clicked() {
                self.section = Section::Clients;
                self.crm.begin_new(Section::Clients);
            }
            if theme::secondary_button(ui, palette, "+ New Estimate").clicked() {
                self.section = Section::Estimates;
                let _ = self
                    .runtime
                    .command("estimate.create", &json!({"title": "New estimate"}));
            }
            if theme::secondary_button(ui, palette, "+ New Job").clicked() {
                self.section = Section::Jobs;
                self.crm.begin_new(Section::Jobs);
            }
            if theme::secondary_button(ui, palette, "+ New Invoice").clicked() {
                self.section = Section::Billing;
            }
        });
        if clients == 0 && jobs == 0 {
            ui.add_space(12.0);
            theme::card_frame(palette).show(ui, |ui| {
                theme::section_title(ui, "Get Started");
                theme::muted(ui, palette, "Four steps to run the first job from lead to invoice.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("1. Add your first client");
                    if theme::secondary_button(ui, palette, "+ Add Client").clicked() {
                        self.section = Section::Clients;
                        self.crm.begin_new(Section::Clients);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("2. Create an estimate");
                    if theme::secondary_button(ui, palette, "+ New Estimate").clicked() {
                        self.section = Section::Estimates;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("3. Schedule a job");
                    if theme::secondary_button(ui, palette, "+ New Job").clicked() {
                        self.section = Section::Jobs;
                        self.crm.begin_new(Section::Jobs);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("4. Record or send an invoice");
                    if theme::secondary_button(ui, palette, "+ New Invoice").clicked() {
                        self.section = Section::Billing;
                    }
                });
            });
            ui.add_space(8.0);
            theme::card_frame(palette).show(ui, |ui| {
                theme::section_title(ui, "Load sample company data");
                theme::muted(
                    ui,
                    palette,
                    "Fill the workspace with a sample client, estimate, and job so you can click around.",
                );
                let load_card = theme::primary_button(ui, palette, "Load sample company data");
                self.record_widget(ui, &load_card, "Load sample company data");
                if load_card.clicked() {
                    self.load_sample_data();
                }
            });
        } else {
            ui.add_space(12.0);
            ui.columns(2, |cols| {
                theme::card_frame(palette).show(&mut cols[0], |ui| {
                    theme::section_title(ui, "Upcoming Schedule & Active Jobs");
                    if let Ok(rows) = self.runtime.query("jobs.list", &json!({})) {
                        for row in rows.as_array().cloned().unwrap_or_default().into_iter().take(6) {
                            ui.label(format!(
                                "{}  {}  {}",
                                text(&row["job_number"]),
                                text(&row["name"]),
                                human_status(&text(&row["status"]))
                            ));
                        }
                    }
                });
                theme::card_frame(palette).show(&mut cols[1], |ui| {
                    theme::section_title(ui, "Recent Activity & Alerts");
                    if let Some(rows) = widgets["recent_activity"].as_array() {
                        if rows.is_empty() {
                            theme::muted(ui, palette, "No recent activity yet.");
                        }
                        for row in rows.iter().take(6) {
                            ui.label(
                                row["subject"]
                                    .as_str()
                                    .or(row["channel"].as_str())
                                    .unwrap_or("Activity"),
                            );
                        }
                    }
                });
            });
        }
        if self.runtime.unclean {
            theme::muted(
                ui,
                palette,
                "The last session did not close cleanly. Your data is still here.",
            );
        }
    }

    pub(crate) fn draw_clients(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        if self.section == Section::Sites {
            self.draw_sites(ui);
            return;
        }
        let heading = theme::page_title(ui, "Clients");
        self.record_widget(ui, &heading, "Clients");
        let has_clients = self
            .runtime
            .query("crm.list_accounts", &json!({}))
            .ok()
            .and_then(|v| v.as_array().map(|rows| !rows.is_empty()))
            .unwrap_or(false);
        ui.horizontal(|ui| {
            ui.label("Filter");
            ui.add_space(8.0);
            theme::text_field_width(ui, palette, &mut self.crm.filter, "Filter clients", 200.0);
            if (self.crm.client_tab == "form" || has_clients)
                && theme::primary_button(ui, palette, "+ Add Client").clicked()
            {
                self.crm.begin_new(Section::Clients);
            }
            if theme::secondary_button(ui, palette, "Export CSV").clicked() {
                self.export_clients();
            }
            if theme::secondary_button(ui, palette, "Hierarchy").clicked() {
                self.crm.client_tab = "hierarchy".into();
            }
        });
        if self.crm.client_tab == "form" {
            self.draw_client_form(ui);
            return;
        }
        if self.crm.client_tab == "hierarchy" {
            self.draw_hierarchy(ui);
            return;
        }
        let rows = self
            .runtime
            .query("crm.list_accounts", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let filtered: Vec<_> = rows
            .into_iter()
            .filter(|row| {
                self.crm.filter.is_empty()
                    || row["name"]
                        .as_str()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .contains(&self.crm.filter.to_ascii_lowercase())
            })
            .collect();
        if filtered.is_empty() {
            if theme::empty_state(
                ui,
                palette,
                "No clients yet",
                "Add a client to start estimates, jobs, and invoices.",
                "+ Add Client",
            ) {
                self.crm.begin_new(Section::Clients);
            }
            return;
        }
        self.draw_table(
            ui,
            &["Name", "Type", "Phone", "Email", "Status"],
            &filtered
                .iter()
                .map(|row| {
                    vec![
                        text(&row["name"]),
                        text(&row["account_type"]),
                        text(&row["phone_e164"]),
                        text(&row["email_normalized"]),
                        badge(row),
                    ]
                })
                .collect::<Vec<_>>(),
            &[false, false, false, true, false],
            |app, index| {
                app.crm.selected_account = filtered[index]["id"].as_str().unwrap_or("").into();
                app.crm.client_tab = "detail".into();
            },
        );
        if self.crm.client_tab == "detail" && !self.crm.selected_account.is_empty() {
            self.draw_client_detail(ui);
        }
    }

    fn draw_client_form(&mut self, ui: &mut egui::Ui) {
        ui.label("Name *");
        ui.text_edit_singleline(&mut self.crm.name);
        ui.label("Phone");
        ui.text_edit_singleline(&mut self.crm.phone);
        ui.label("Email");
        ui.text_edit_singleline(&mut self.crm.email);
        if !self.crm.duplicate_warning.is_empty() {
            ui.label(&self.crm.duplicate_warning);
            if ui.button("Use existing").clicked() {
                self.crm.client_tab.clear();
            }
        }
        ui.horizontal(|ui| {
            if ui.button("Save").clicked() {
                self.save_client(false);
            }
            if ui.button("Create anyway").clicked() {
                self.save_client(true);
            }
            if ui.button("Cancel").clicked() {
                self.crm.client_tab.clear();
                self.crm.dirty = false;
            }
        });
        if self.crm.name.trim().is_empty() {
            ui.label("Name is required.");
        }
    }

    fn save_client(&mut self, force: bool) {
        if self.crm.name.trim().is_empty() {
            self.error_set("Name is required.");
            return;
        }
        if !force
            && let Ok(dups) = self.runtime.query(
                "crm.check_duplicates",
                &json!({"phone": self.crm.phone, "email": self.crm.email}),
            )
            && dups["matches"].as_array().is_some_and(|rows| !rows.is_empty())
        {
            self.crm.duplicate_warning = format!(
                "Possible duplicates: {}. Use existing or Create anyway.",
                dups["matches"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|row| text(&row["name"]))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            return;
        }
        match self.runtime.command(
            "crm.propose_account",
            &json!({"name": self.crm.name, "phone": self.crm.phone, "email": self.crm.email, "account_type": "homeowner"}),
        ) {
            Ok(_) => {
                self.crm.client_tab.clear();
                self.crm.dirty = false;
                self.crm.duplicate_warning.clear();
                self.toast = Some("Client saved".into());
            }
            Err(err) => self.error_set(&err),
        }
    }

    fn draw_client_detail(&mut self, ui: &mut egui::Ui) {
        let id = self.crm.selected_account.clone();
        let Ok(account) = self.runtime.query("crm.get_account", &json!({"id": id})) else {
            return;
        };
        ui.separator();
        ui.label(format!("Client {}", text(&account["name"])));
        ui.horizontal(|ui| {
            for tab in ["Sites", "Contacts", "Leads", "Jobs", "Timeline", "Tasks"] {
                if ui.selectable_label(self.crm.client_tab == tab, tab).clicked() {
                    self.crm.client_tab = tab.into();
                }
            }
        });
        match self.crm.client_tab.as_str() {
            "Sites" => {
                if ui.button("Add site").clicked() {
                    let _ = self.runtime.command(
                        "crm.propose_site",
                        &json!({"account_id": id, "name": "Primary site", "address_line1": "100 Main Street", "city": "Phoenix", "region": "AZ", "postal_code": "85001", "country": "US"}),
                    );
                }
                self.simple_list(ui, "crm.list_sites", json!({"account_id": id}), "name");
            }
            "Contacts" => {
                ui.horizontal(|ui| {
                    ui.label("First");
                    ui.text_edit_singleline(&mut self.crm.extra);
                    if ui.button("Add contact").clicked() {
                        let _ = self.runtime.command(
                            "crm.propose_contact",
                            &json!({"first_name": self.crm.extra, "last_name": "Contact", "account_id": id, "phone": self.crm.phone, "email": self.crm.email}),
                        );
                    }
                });
                self.simple_list(ui, "crm.list_contacts", json!({}), "last_name");
            }
            "Timeline" => {
                ui.text_edit_singleline(&mut self.crm.timeline_body);
                if ui.button("Log note").clicked() {
                    let _ = self.runtime.command(
                        "crm.propose_log_communication",
                        &json!({"channel": "note", "body": self.crm.timeline_body, "account_id": id, "direction": "internal"}),
                    );
                }
                self.simple_list(ui, "crm.timeline", json!({"account_id": id}), "body");
            }
            "Jobs" => self.simple_list(ui, "jobs.list", json!({"account_id": id}), "name"),
            "Leads" => self.simple_list(ui, "crm.list_leads", json!({}), "title"),
            "Tasks" => self.simple_list(ui, "crm.tasks", json!({"queue": "mine"}), "title"),
            _ => {}
        }
        ui.horizontal(|ui| {
            if theme::primary_button(ui, self.palette(), "+ New Estimate").clicked() {
                self.section = Section::Estimates;
                let _ = self
                    .runtime
                    .command("estimate.create", &json!({"title": "New estimate", "account_id": id}));
            }
            if theme::secondary_button(ui, self.palette(), "+ New Job").clicked() {
                self.crm.extra = id.clone();
                self.crm.selected_account = id.clone();
                self.section = Section::Jobs;
                self.crm.begin_new(Section::Jobs);
            }
        });
        if theme::destructive_button(ui, self.palette(), "Delete client").clicked() {
            let _ = self.runtime.command("crm.delete_account", &json!({"id": id}));
            self.undo_restore = Some(("accounts".into(), id, std::time::Instant::now()));
            self.toast = Some("Client deleted. Undo available for 10 seconds.".into());
        }
        if let Some((table, row_id, at)) = self.undo_restore.clone()
            && at.elapsed().as_secs() < 10
            && ui.button("Undo").clicked()
        {
            let command = if table == "accounts" {
                "crm.restore_account"
            } else {
                "crm.restore_contact"
            };
            let _ = self.runtime.command(command, &json!({"id": row_id}));
            self.undo_restore = None;
        }
    }

    fn draw_hierarchy(&mut self, ui: &mut egui::Ui) {
        if let Ok(tree) = self.runtime.query("crm.hierarchy", &json!({}))
            && let Some(accounts) = tree["accounts"].as_array()
        {
            for account in accounts {
                ui.label(format!("Company / client: {}", text(&account["name"])));
                if let Some(sites) = tree["sites"].as_array() {
                    for site in sites.iter().filter(|site| site["account_id"] == account["id"]) {
                        ui.label(format!("  Site: {}", text(&site["name"])));
                    }
                }
                if let Some(jobs) = tree["jobs"].as_array() {
                    for job in jobs.iter().filter(|job| job["account_id"] == account["id"]) {
                        ui.label(format!("  Job: {} {}", text(&job["job_number"]), text(&job["name"])));
                    }
                }
            }
        }
        if ui.button("Back to list").clicked() {
            self.crm.client_tab.clear();
        }
    }

    pub(crate) fn draw_leads(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        let heading = theme::page_title(ui, "Leads");
        self.record_widget(ui, &heading, "Leads");
        ui.horizontal(|ui| {
            if ui.selectable_label(self.crm.lead_view != "table", "Kanban").clicked() {
                self.crm.lead_view = "kanban".into();
            }
            if ui.selectable_label(self.crm.lead_view == "table", "Table").clicked() {
                self.crm.lead_view = "table".into();
            }
            if theme::primary_button(ui, palette, "+ Add Lead").clicked() {
                self.crm.begin_new(Section::Leads);
            }
            if ui.button("ROI").clicked() {
                self.crm.lead_view = "roi".into();
            }
        });
        if self.crm.lead_view == "form" {
            ui.label("Title *");
            ui.text_edit_singleline(&mut self.crm.name);
            if ui.button("Save lead").clicked() && !self.crm.name.trim().is_empty() {
                let _ = self
                    .runtime
                    .command("crm.propose_lead", &json!({"title": self.crm.name}));
                self.crm.lead_view = "kanban".into();
            }
            return;
        }
        if self.crm.lead_view == "roi" {
            if let Ok(rows) = self.runtime.query("crm.roi", &json!({})) {
                let roi_rows = rows.as_array().cloned().unwrap_or_default();
                if roi_rows.is_empty() {
                    ui.label("No lead-source results in this range.");
                    return;
                }
                self.draw_table(
                    ui,
                    &["Source", "Leads", "Wins", "Win rate", "Won value"],
                    &roi_rows
                        .iter()
                        .map(|row| {
                            vec![
                                text(&row["name"]),
                                row["leads"].to_string(),
                                row["wins"].to_string(),
                                format_win_rate(&row["win_rate_bp"]),
                                format_money(&row["won_value_minor"]),
                            ]
                        })
                        .collect::<Vec<_>>(),
                    &[true, false, false, false, false],
                    |_, _| {},
                );
            }
            return;
        }
        let stages = self
            .runtime
            .query("crm.list_stages", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let leads = self
            .runtime
            .query("crm.list_leads", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if leads.is_empty() {
            if theme::empty_state(
                ui,
                palette,
                "No leads yet",
                "Capture the first opportunity, then convert it to a client and estimate.",
                "+ Add Lead",
            ) {
                self.crm.begin_new(Section::Leads);
            }
            return;
        }
        if self.crm.lead_view == "table" {
            self.draw_table(
                ui,
                &["Title", "Stage", "Value", "Status"],
                &leads
                    .iter()
                    .map(|row| {
                        vec![
                            text(&row["title"]),
                            stage_name(&stages, &row["stage_id"]),
                            format_money(&row["estimated_value_minor"]),
                            badge(row),
                        ]
                    })
                    .collect::<Vec<_>>(),
                &[true, true, false, false],
                |app, index| {
                    app.crm.selected_lead = leads[index]["id"].as_str().unwrap_or("").into();
                },
            );
        } else {
            self.draw_kanban(ui, &stages, &leads);
        }
        if !self.crm.selected_lead.is_empty() {
            self.draw_lead_detail(ui, &stages);
        }
    }

    fn draw_kanban(&mut self, ui: &mut egui::Ui, stages: &[Value], leads: &[Value]) {
        let mut ordered = stages.to_vec();
        ordered.sort_by(|left, right| {
            left["sort_order"]
                .as_i64()
                .unwrap_or(0)
                .cmp(&right["sort_order"].as_i64().unwrap_or(0))
        });
        let gap = 8.0;
        let avail = ui.available_width();
        let headers: Vec<String> = ordered.iter().map(|stage| text(&stage["name"])).collect();
        let header_refs: Vec<&str> = headers.iter().map(String::as_str).collect();
        let rows = kanban_measure_rows(&ordered, leads);
        let truncatable = vec![false; headers.len()];
        let mut widths = compute_column_widths(ui, &header_refs, &rows, avail, gap, &truncatable);
        let font = egui::TextStyle::Body.resolve(ui.style());
        let button_pad = ui.spacing().button_padding.x * 2.0;
        for (index, header) in headers.iter().enumerate() {
            let mut natural = text_width(ui, header, &font);
            for lead in leads.iter().filter(|lead| lead["stage_id"] == ordered[index]["id"]) {
                natural = natural.max(text_width(ui, &text(&lead["title"]), &font) + button_pad);
            }
            widths[index] = widths[index].max(round_up_8((natural + 8.0).max(32.0)));
        }
        let board_height = ui.available_height();
        egui::ScrollArea::horizontal()
            .id_salt("leads-kanban")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .max_height(board_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (stage, col_w) in ordered.iter().zip(widths.iter()) {
                        let header = text(&stage["name"]);
                        let allocated = ui.allocate_ui_with_layout(
                            egui::vec2(*col_w, board_height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_min_width(*col_w);
                                ui.set_max_width(*col_w);
                                let shown = truncate_to_width(ui, &header, *col_w);
                                let response = ui.label(RichText::new(&shown).strong());
                                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &header));
                                if shown != header {
                                    response.clone().on_hover_text(&header);
                                }
                                self.record_widget(ui, &response, &format!("kanban:{header}"));
                                for lead in leads.iter().filter(|lead| lead["stage_id"] == stage["id"]) {
                                    let title = text(&lead["title"]);
                                    let shown = truncate_to_width(ui, &title, (*col_w - button_pad).max(16.0));
                                    let response = ui.add_sized([*col_w, 24.0], egui::Button::new(shown.as_str()));
                                    response
                                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &title));
                                    if shown != title {
                                        response.clone().on_hover_text(&title);
                                    }
                                    self.record_widget(ui, &response, &format!("kanban-card:{title}"));
                                    if response.clicked() {
                                        self.crm.selected_lead = lead["id"].as_str().unwrap_or("").into();
                                    }
                                }
                            },
                        );
                        self.record_widget(ui, &allocated.response, &format!("kanban-col:{header}"));
                    }
                });
            });
    }

    pub(crate) fn draw_sites(&mut self, ui: &mut egui::Ui) {
        let heading = ui.heading("Sites");
        self.record_widget(ui, &heading, "Sites");
        let sites = self
            .runtime
            .query("crm.list_sites", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let accounts = self
            .runtime
            .query("crm.list_accounts", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if sites.is_empty() {
            ui.label("No sites yet.");
            if ui.button("Open clients").clicked() {
                self.section = Section::Clients;
            }
            return;
        }
        let rows: Vec<Vec<String>> = sites
            .iter()
            .map(|site| {
                let client = accounts
                    .iter()
                    .find(|account| account["id"] == site["account_id"])
                    .map(|account| text(&account["name"]))
                    .unwrap_or_default();
                vec![
                    text(&site["name"]),
                    client,
                    text(&site["address_line1"]),
                    text(&site["city"]),
                    text(&site["region"]),
                ]
            })
            .collect();
        self.draw_table(
            ui,
            &["Name", "Client", "Address", "City", "Region"],
            &rows,
            &[true, true, true, false, false],
            |_, _| {},
        );
    }

    fn draw_lead_detail(&mut self, ui: &mut egui::Ui, stages: &[Value]) {
        let id = self.crm.selected_lead.clone();
        let Ok(lead) = self.runtime.query("crm.get_lead", &json!({"id": id})) else {
            return;
        };
        ui.separator();
        ui.label(format!("Lead {}", text(&lead["title"])));
        ui.label(format!("Value {}", format_money(&lead["estimated_value_minor"])));
        ui.horizontal(|ui| {
            ui.label("Move");
            for stage in stages {
                if ui.button(text(&stage["name"])).clicked() {
                    let _ = self
                        .runtime
                        .command("crm.propose_stage_change", &json!({"id": id, "stage_id": stage["id"]}));
                }
            }
        });
        let won = stages
            .iter()
            .any(|stage| stage["id"] == lead["stage_id"] && stage["stage_kind"] == "won");
        ui.horizontal(|ui| {
            if theme::primary_button(ui, self.palette(), "Convert to Client").clicked() {
                if lead["account_id"].as_str().unwrap_or("").is_empty() {
                    let _ = self.runtime.command(
                        "crm.propose_account",
                        &json!({"name": text(&lead["title"]), "account_type": "homeowner"}),
                    );
                }
                self.section = Section::Clients;
                self.toast = Some("Lead converted to a client".into());
            }
            if theme::secondary_button(ui, self.palette(), "Create Estimate").clicked() {
                self.section = Section::Estimates;
                let _ = self
                    .runtime
                    .command("estimate.create", &json!({"title": text(&lead["title"])}));
            }
        });
        if won && ui.button("Convert to job").clicked() {
            let _ = self.runtime.command("leads.propose_convert_to_job", &json!({"id": id}));
            self.toast = Some("Lead converted to job".into());
        }
        ui.text_edit_singleline(&mut self.crm.timeline_body);
        if ui.button("Log note").clicked() {
            let _ = self.runtime.command(
                "crm.propose_log_communication",
                &json!({"channel": "note", "body": self.crm.timeline_body, "lead_id": id}),
            );
        }
    }

    pub(crate) fn draw_jobs(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        if self.crm.job_tab == "hub" && !self.crm.selected_job.is_empty() {
            self.draw_job_hub(ui);
            return;
        }
        let heading = theme::page_title(ui, "Jobs");
        self.record_widget(ui, &heading, "Jobs");
        ui.horizontal(|ui| {
            ui.label("Status");
            theme::text_field_width(ui, palette, &mut self.crm.filter, "Filter by status", 180.0);
            if theme::primary_button(ui, palette, "+ New Job").clicked() {
                self.crm.begin_new(Section::Jobs);
            }
        });
        if self.crm.job_tab == "form" {
            theme::card_frame(palette).show(ui, |ui| {
                ui.label("Name *");
                theme::text_field(ui, palette, &mut self.crm.name, "Job name");
                ui.label("Client");
                self.draw_client_picker(ui, palette);
                ui.horizontal(|ui| {
                    if theme::primary_button(ui, palette, "Save").clicked() {
                        let _ = self.runtime.command(
                            "jobs.propose_create",
                            &json!({"name": self.crm.name, "account_id": self.crm.extra}),
                        );
                        self.crm.job_tab.clear();
                    }
                    if theme::secondary_button(ui, palette, "Cancel").clicked() {
                        self.crm.job_tab.clear();
                    }
                });
            });
            return;
        }
        let rows = self
            .runtime
            .query("jobs.list", &json!({"status": self.crm.filter}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if rows.is_empty() {
            if theme::empty_state(
                ui,
                palette,
                "No jobs yet",
                "Create a job from a client or convert an approved estimate.",
                "+ New Job",
            ) {
                self.crm.begin_new(Section::Jobs);
            }
            return;
        }
        self.draw_table(
            ui,
            &["Number", "Name", "Status", "Start", "Value"],
            &rows
                .iter()
                .map(|row| {
                    vec![
                        text(&row["job_number"]),
                        text(&row["name"]),
                        human_status(&text(&row["status"])),
                        text(&row["start_date"]),
                        format_money(&row["contract_value_minor"]),
                    ]
                })
                .collect::<Vec<_>>(),
            &[false, true, false, false, false],
            |app, index| {
                app.crm.selected_job = rows[index]["id"].as_str().unwrap_or("").into();
                app.crm.job_tab = "hub".into();
            },
        );
    }

    fn draw_client_picker(&mut self, ui: &mut egui::Ui, palette: Palette) {
        let accounts = self
            .runtime
            .query("crm.list_accounts", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let current = accounts
            .iter()
            .find(|row| row["id"].as_str() == Some(self.crm.extra.as_str()))
            .map(|row| text(&row["name"]))
            .unwrap_or_else(|| "Select a client".into());
        theme::text_field_width(ui, palette, &mut self.crm.filter, "Search clients", 240.0);
        egui::ComboBox::from_id_salt("client-picker")
            .selected_text(&current)
            .width(280.0)
            .show_ui(ui, |ui| {
                for account in &accounts {
                    let name = text(&account["name"]);
                    if !self.crm.filter.is_empty()
                        && !name
                            .to_ascii_lowercase()
                            .contains(&self.crm.filter.to_ascii_lowercase())
                    {
                        continue;
                    }
                    let id = account["id"].as_str().unwrap_or("").to_string();
                    if ui.selectable_label(self.crm.extra == id, &name).clicked() {
                        self.crm.extra = id;
                    }
                }
            });
    }

    fn draw_job_hub(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        let id = self.crm.selected_job.clone();
        let Ok(job) = self.runtime.query("jobs.get", &json!({"id": id})) else {
            self.crm.job_tab.clear();
            return;
        };
        let client = self
            .runtime
            .query("crm.get_account", &json!({"id": job["account_id"]}))
            .ok()
            .map(|row| text(&row["name"]))
            .unwrap_or_else(|| "Client".into());
        ui.horizontal(|ui| {
            if theme::ghost_button(ui, palette, "Jobs").clicked() {
                self.crm.job_tab.clear();
                self.crm.selected_job.clear();
            }
            ui.label(format!("> #{} {}", text(&job["job_number"]), text(&job["name"])));
        });
        theme::page_title(ui, &format!("{}  {}", text(&job["job_number"]), text(&job["name"])));
        theme::muted(ui, palette, &format!("{client}  |  {}", text(&job["start_date"])));
        ui.add_space(8.0);
        let steps = ["Lead", "Estimate", "Scheduled", "In Progress", "Invoiced", "Paid"];
        let current = match text(&job["status"]).as_str() {
            "estimating" | "proposed" => 1,
            "scheduled" | "contracted" => 2,
            "in_progress" => 3,
            "invoiced" => 4,
            "complete" | "closed" | "paid" => 5,
            _ => 0,
        };
        ui.horizontal(|ui| {
            for (index, step) in steps.iter().enumerate() {
                let active = index <= current;
                let color = if active { palette.accent_text } else { palette.muted };
                ui.label(RichText::new(*step).color(color).strong());
                if index + 1 < steps.len() {
                    ui.label(RichText::new(">").color(palette.muted));
                }
            }
        });
        ui.horizontal(|ui| {
            let next = match current {
                0 | 1 => "Schedule Work",
                2 => "Start Work",
                3 => "Create Invoice",
                4 => "Record Payment",
                _ => "Open Billing",
            };
            if theme::primary_button(ui, palette, next).clicked() {
                match next {
                    "Schedule Work" => self.section = Section::Schedule,
                    "Start Work" => {
                        let _ = self.runtime.command(
                            "jobs.propose_status_change",
                            &json!({"id": id, "status": "in_progress"}),
                        );
                    }
                    "Create Invoice" | "Record Payment" | "Open Billing" => self.section = Section::Billing,
                    _ => {}
                }
            }
            ui.menu_button("...", |ui| {
                for status in ["estimating", "proposed", "contracted", "scheduled", "in_progress"] {
                    if ui.button(human_status(status)).clicked() {
                        let _ = self
                            .runtime
                            .command("jobs.propose_status_change", &json!({"id": id, "status": status}));
                        ui.close();
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            for tab in [
                "Overview",
                "Estimate & Scope",
                "Schedule",
                "Subs & Costs",
                "Documents",
                "Billing",
                "Activity",
            ] {
                if ui
                    .selectable_label(
                        self.crm.job_tab == tab || (tab == "Overview" && self.crm.job_tab == "hub"),
                        tab,
                    )
                    .clicked()
                {
                    self.crm.job_tab = tab.into();
                }
            }
        });
        match self.crm.job_tab.as_str() {
            "Estimate & Scope" => {
                if theme::secondary_button(ui, palette, "Open estimates").clicked() {
                    self.section = Section::Estimates;
                }
            }
            "Schedule" => {
                if theme::primary_button(ui, palette, "Schedule Work").clicked() {
                    self.section = Section::Schedule;
                }
            }
            "Billing" => {
                if theme::primary_button(ui, palette, "Create Invoice").clicked() {
                    self.section = Section::Billing;
                }
            }
            "Activity" => {
                theme::text_field(ui, palette, &mut self.crm.timeline_body, "Log a note");
                if theme::secondary_button(ui, palette, "Log note").clicked() {
                    let _ = self.runtime.command(
                        "crm.propose_log_communication",
                        &json!({"channel": "note", "body": self.crm.timeline_body, "job_id": id}),
                    );
                }
            }
            _ => {
                theme::card_frame(palette).show(ui, |ui| {
                    theme::status_pill(ui, palette, &human_status(&text(&job["status"])));
                    ui.label(format!("Start {}", text(&job["start_date"])));
                    ui.label(format!("Value {}", format_money(&job["contract_value_minor"])));
                });
            }
        }
    }

    #[allow(dead_code)]
    fn draw_job_detail(&mut self, ui: &mut egui::Ui) {
        let id = self.crm.selected_job.clone();
        let Ok(job) = self.runtime.query("jobs.get", &json!({"id": id})) else {
            return;
        };
        ui.separator();
        ui.label(format!("{} {}", text(&job["job_number"]), text(&job["name"])));
        ui.horizontal(|ui| {
            for tab in ["Overview", "Estimates", "Timeline"] {
                if ui
                    .selectable_label(
                        self.crm.job_tab == tab || (tab == "Overview" && self.crm.job_tab == "detail"),
                        tab,
                    )
                    .clicked()
                {
                    self.crm.job_tab = tab.into();
                }
            }
        });
        ui.label(format!("Status {}", human_status(&text(&job["status"]))));
        ui.label(format!("Start {}", text(&job["start_date"])));
        ui.horizontal(|ui| {
            for status in ["estimating", "proposed", "contracted", "scheduled", "in_progress"] {
                if ui.button(human_status(status)).clicked() {
                    let _ = self
                        .runtime
                        .command("jobs.propose_status_change", &json!({"id": id, "status": status}));
                }
            }
        });
        if self.crm.job_tab == "Estimates" {
            if ui.button("Open estimates").clicked() {
                self.section = Section::Estimates;
            }
            if let Ok(rows) = self.runtime.query("estimates.list", &json!({})) {
                for row in rows.as_array().cloned().unwrap_or_default() {
                    if text(&row["job_id"]) == id || text(&row["job_id"]).is_empty() {
                        ui.label(format!(
                            "{} {} {}",
                            text(&row["estimate_number"]),
                            text(&row["title"]),
                            format_money(&row["total_minor"])
                        ));
                    }
                }
            }
        }
        if self.crm.job_tab == "Timeline" {
            ui.text_edit_singleline(&mut self.crm.timeline_body);
            if ui.button("Log note").clicked() {
                let _ = self.runtime.command(
                    "crm.propose_log_communication",
                    &json!({"channel": "note", "body": self.crm.timeline_body, "job_id": id}),
                );
            }
            self.simple_list(ui, "crm.timeline", json!({"job_id": id}), "body");
        }
    }

    pub(crate) fn draw_tasks(&mut self, ui: &mut egui::Ui) {
        ui.heading("Tasks");
        ui.horizontal(|ui| {
            for queue in ["mine", "overdue", "today", "visits"] {
                if ui.button(queue).clicked() {
                    self.crm.filter = queue.into();
                }
            }
        });
        let queue = if self.crm.filter.is_empty() {
            "mine"
        } else {
            self.crm.filter.as_str()
        };
        let rows = self
            .runtime
            .query("crm.tasks", &json!({"queue": queue}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if rows.is_empty() {
            ui.label("No tasks in this queue.");
            return;
        }
        let titles: Vec<String> = rows.iter().map(|row| text(&row["title"])).collect();
        let dues: Vec<String> = rows.iter().map(|row| text(&row["due_at"])).collect();
        let values: Vec<Vec<String>> = titles
            .iter()
            .zip(dues.iter())
            .map(|(title, due)| vec![title.clone(), due.clone(), "Complete".into()])
            .collect();
        let gap = 8.0;
        let mut widths = compute_column_widths(
            ui,
            &["Task", "Due", "Action"],
            &values,
            ui.available_width(),
            gap,
            &[true, false, false],
        );
        let font = egui::TextStyle::Body.resolve(ui.style());
        let button_pad = ui.spacing().button_padding.x * 2.0;
        widths[2] = widths[2].max(round_up_8(
            (text_width(ui, "Complete", &font) + button_pad + 8.0).max(32.0),
        ));
        for (index, row) in rows.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let title = &titles[index];
                let shown = truncate_to_width(ui, title, widths[0]);
                let response = left_cell(ui, widths[0], shown.as_str(), false);
                if shown != *title {
                    response.clone().on_hover_text(title);
                }
                self.record_widget(ui, &response, &format!("task:{title}"));
                let due = &dues[index];
                let due_shown = truncate_to_width(ui, due, widths[1]);
                let due_response = left_cell(ui, widths[1], due_shown.as_str(), false);
                self.record_widget(ui, &due_response, &format!("task-due:{due}"));
                let complete = ui.add_sized([widths[2], 24.0], egui::Button::new("Complete"));
                complete.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Complete"));
                self.record_widget(ui, &complete, "Complete");
                if complete.clicked() {
                    let _ = self.runtime.command("crm.complete_task", &json!({"id": row["id"]}));
                }
            });
        }
    }

    pub(crate) fn draw_search(&mut self, ui: &mut egui::Ui) {
        ui.heading("Search");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.search_query);
            if ui.button("Search").clicked() {
                self.run_search();
            }
        });
        if self.search_rows.is_empty() {
            ui.label("No matches. Try a client, job number, or phone.");
            return;
        }
        let mut current = String::new();
        for (index, row) in self.search_rows.clone().iter().enumerate() {
            let table = text(&row["entity_table"]);
            if table != current {
                ui.label(RichText::new(&table).strong());
                current = table;
            }
            let selected = index == self.search_index;
            if ui.selectable_label(selected, text(&row["title"])).clicked() {
                self.search_index = index;
                self.open_search_hit();
            }
        }
    }

    pub(crate) fn draw_duplicates(&mut self, ui: &mut egui::Ui) {
        ui.heading("Duplicate review");
        let groups = self
            .runtime
            .query("crm.duplicate_groups", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if groups.is_empty() {
            ui.label("No duplicate groups.");
            return;
        }
        let mut names = Vec::new();
        for group in &groups {
            if let Some(matches) = group["matches"].as_array() {
                for item in matches {
                    names.push(text(&item["name"]));
                }
            }
        }
        let values: Vec<Vec<String>> = names.iter().map(|name| vec![name.clone(), "Merge".into()]).collect();
        let gap = 8.0;
        let mut widths = compute_column_widths(
            ui,
            &["Match", "Action"],
            &values,
            ui.available_width(),
            gap,
            &[true, false],
        );
        let font = egui::TextStyle::Body.resolve(ui.style());
        let button_pad = ui.spacing().button_padding.x * 2.0;
        widths[1] = widths[1].max(round_up_8(
            (text_width(ui, "Merge", &font) + button_pad + 8.0).max(32.0),
        ));
        for group in groups {
            ui.label(format!("Keep {}", text(&group["account"]["name"])));
            if let Some(matches) = group["matches"].as_array() {
                for item in matches {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        let name = text(&item["name"]);
                        let shown = truncate_to_width(ui, &name, widths[0]);
                        let response = left_cell(ui, widths[0], shown.as_str(), false);
                        if shown != name {
                            response.clone().on_hover_text(&name);
                        }
                        self.record_widget(ui, &response, &format!("duplicate:{name}"));
                        let merge = ui.add_sized([widths[1], 24.0], egui::Button::new("Merge"));
                        merge.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Merge"));
                        self.record_widget(ui, &merge, "Merge");
                        if merge.clicked() {
                            let _ = self.runtime.command(
                                "crm.propose_merge",
                                &json!({"surviving_id": group["account"]["id"], "duplicate_id": item["id"]}),
                            );
                        }
                    });
                }
            }
        }
    }

    pub(crate) fn draw_import(&mut self, ui: &mut egui::Ui) {
        ui.heading("Import");
        ui.horizontal(|ui| {
            for kind in ["clients", "contacts", "jobs", "estimates", "history"] {
                if ui.selectable_label(self.crm.import_kind == kind, kind).clicked() {
                    self.crm.import_kind = kind.into();
                }
            }
        });
        ui.label("Paste CSV or JSON rows");
        ui.text_edit_multiline(&mut self.crm.import_text);
        ui.horizontal(|ui| {
            if ui.button("Preview").clicked() {
                let rows = parse_import(&self.crm.import_text);
                self.toast = Some(format!("Preview {} rows", rows.len()));
            }
            if ui.button("Dry run").clicked() {
                let rows = parse_import(&self.crm.import_text);
                let kind = if self.crm.import_kind.is_empty() {
                    "clients"
                } else {
                    self.crm.import_kind.as_str()
                };
                let _ = self
                    .runtime
                    .query("import.preview", &json!({"kind": kind, "rows": rows}));
                self.toast = Some("Dry run complete. Nothing was saved.".into());
            }
            if ui.button("Commit").clicked() {
                let rows = parse_import(&self.crm.import_text);
                let kind = if self.crm.import_kind.is_empty() {
                    "clients"
                } else {
                    self.crm.import_kind.as_str()
                };
                match self
                    .runtime
                    .command("import.commit", &json!({"kind": kind, "rows": rows}))
                {
                    Ok(_) => self.toast = Some("Import committed".into()),
                    Err(err) => self.error_set(&err),
                }
            }
        });
    }

    fn draw_table(
        &mut self,
        ui: &mut egui::Ui,
        headers: &[&str],
        rows: &[Vec<String>],
        truncatable: &[bool],
        mut on_click: impl FnMut(&mut Self, usize),
    ) {
        let gap = ca_ui_adapters::column_gap();
        let avail = ui.available_width();
        let height = ui.available_height();
        let widths = compute_column_widths(ui, headers, rows, avail, gap, truncatable);
        let palette = self.palette();
        theme::card_frame(palette).show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("crm-table")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    theme::paint_header_band(ui, palette, 32.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.set_min_height(32.0);
                        for (name, width) in headers.iter().zip(widths.iter()) {
                            let response = left_cell(ui, *width, RichText::new(*name).size(12.5).strong(), false);
                            self.record_widget(ui, &response, name);
                        }
                    });
                    ui.separator();
                    for (index, row) in rows.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.spacing_mut().interact_size.y = 36.0;
                            let mut clicked = false;
                            for ((name, width), value) in headers.iter().zip(widths.iter()).zip(row.iter()) {
                                let response = if theme::is_status_column(name) {
                                    theme::status_cell(ui, palette, *width, value)
                                } else {
                                    let shown = truncate_to_width(ui, value, *width);
                                    let response = left_cell(ui, *width, shown.as_str(), true);
                                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, value));
                                    if shown != *value && (response.hovered() || response.has_focus()) {
                                        response.clone().on_hover_text(value);
                                    }
                                    response
                                };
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

    fn simple_list(&mut self, ui: &mut egui::Ui, query: &str, input: Value, field: &str) {
        if let Ok(value) = self.runtime.query(query, &input)
            && let Some(rows) = value.as_array()
        {
            for row in rows {
                ui.label(text(&row[field]));
            }
        }
    }

    fn export_clients(&mut self) {
        if let Ok(value) = self.runtime.query("crm.list_accounts", &json!({}))
            && let Some(rows) = value.as_array()
        {
            let mut csv = String::from("name,phone,email\n");
            for row in rows {
                csv.push_str(&format!(
                    "{},{},{}\n",
                    text(&row["name"]),
                    text(&row["phone_e164"]),
                    text(&row["email_normalized"])
                ));
            }
            let path = self.runtime.paths.data.join("clients.csv");
            let _ = std::fs::write(path, csv);
            self.toast = Some("Clients exported".into());
        }
    }

    fn error_set(&mut self, err: &str) {
        self.error_details = Some(err.to_string());
    }
}

fn kanban_measure_rows(stages: &[Value], leads: &[Value]) -> Vec<Vec<String>> {
    let mut columns: Vec<Vec<String>> = stages.iter().map(|_| Vec::new()).collect();
    for (index, stage) in stages.iter().enumerate() {
        for lead in leads.iter().filter(|lead| lead["stage_id"] == stage["id"]) {
            columns[index].push(text(&lead["title"]));
        }
    }
    let max_len = columns.iter().map(Vec::len).max().unwrap_or(0);
    (0..max_len)
        .map(|row| {
            columns
                .iter()
                .map(|column| column.get(row).cloned().unwrap_or_default())
                .collect()
        })
        .collect()
}

fn stage_name(stages: &[Value], stage_id: &Value) -> String {
    stages
        .iter()
        .find(|stage| stage["id"] == *stage_id)
        .map(|stage| text(&stage["name"]))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| text(stage_id))
}

fn format_money(value: &Value) -> String {
    let minor = value
        .as_i64()
        .or_else(|| value.as_u64().map(|n| n as i64))
        .or_else(|| value.as_f64().map(|n| n as i64))
        .unwrap_or(0);
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    format!("{sign}${}.{:02}", abs / 100, abs % 100)
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Object(map) => map.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn badge(row: &Value) -> String {
    if row["approval_status"] == "pending_approval" || row["approval_status"] == "draft" {
        "Agent draft".into()
    } else if row["approval_status"] == "approved" || row["approval_status"].as_str().unwrap_or("").is_empty() {
        "Approved".into()
    } else {
        human_status(&text(&row["approval_status"]))
    }
}

fn human_status(status: &str) -> String {
    match status {
        "in_progress" => "In progress".into(),
        "pending_approval" => "Pending approval".into(),
        "site_visit" => "Site visit".into(),
        other => {
            let mut chars = other.replace('_', " ");
            if let Some(first) = chars.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            chars
        }
    }
}

fn format_win_rate(value: &Value) -> String {
    let bp = value
        .as_i64()
        .or_else(|| value.as_u64().map(|n| n as i64))
        .or_else(|| value.as_f64().map(|n| n as i64))
        .unwrap_or(0);
    format!("{:.2}%", bp as f64 / 100.0)
}

fn kpi_card(ui: &mut egui::Ui, palette: Palette, label: &str, value: u64, note: &str) -> bool {
    let mut clicked = false;
    let inner = theme::card_frame(palette).show(ui, |ui| {
        ui.label(RichText::new(value.to_string()).size(26.0).strong());
        ui.label(RichText::new(label).size(13.5).strong());
        theme::muted(ui, palette, note);
    });
    let response = inner.response.interact(egui::Sense::click());
    if response.clicked() {
        clicked = true;
    }
    clicked
}

fn parse_import(text: &str) -> Vec<Value> {
    let trimmed = text.trim();
    if trimmed.starts_with('[') {
        return serde_json::from_str(trimmed).unwrap_or_default();
    }
    if trimmed.starts_with('{') {
        return serde_json::from_str::<Value>(trimmed)
            .ok()
            .and_then(|v| v.get("rows").cloned())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
    }
    let mut lines = trimmed.lines();
    let Some(header) = lines.next() else {
        return Vec::new();
    };
    let cols: Vec<_> = header.split(',').map(|c| c.trim().to_string()).collect();
    lines
        .map(|line| {
            let values: Vec<_> = line.split(',').map(|c| c.trim().to_string()).collect();
            let mut map = serde_json::Map::new();
            for (col, value) in cols.iter().zip(values) {
                map.insert(col.clone(), json!(value));
            }
            Value::Object(map)
        })
        .collect()
}
