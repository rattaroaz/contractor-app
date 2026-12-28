//! Application chrome: header, grouped sidebar, status bar, and welcome card.

use eframe::egui::{self, Color32, CornerRadius, Key, RichText, Stroke};

use super::nav::{self, ADVANCED_ITEMS, GROUPS, TOOLS_ITEMS};
use super::theme::{self, Palette};
use crate::app::{DesktopApp, Section};

impl DesktopApp {
    pub(crate) fn palette(&self) -> Palette {
        Palette::new(
            self.runtime.settings.theme == "dark" || (self.runtime.settings.theme == "system" && self.theme_dark),
        )
    }

    pub(crate) fn draw_wizard(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.bg_canvas))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.08).max(16.0));
                    theme::card_frame(palette).show(ui, |ui| {
                        ui.set_max_width(500.0);
                        ui.set_min_width(420.0);
                        theme::page_title(ui, "Contractor App");
                        ui.add_space(4.0);
                        theme::muted(
                            ui,
                            palette,
                            "Set up your company to start tracking clients, estimates, jobs, and invoices.",
                        );
                        ui.add_space(12.0);
                        ui.label("Company name");
                        let company = theme::text_field(ui, palette, &mut self.wizard_company, "Company name");
                        company.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Company name"));
                        ui.label("Currency");
                        theme::text_field(ui, palette, &mut self.wizard_currency, "USD");
                        ui.label("Time zone");
                        theme::text_field(ui, palette, &mut self.wizard_tz, "America/Phoenix");
                        ui.label("Your name");
                        theme::text_field(ui, palette, &mut self.wizard_admin, "Your name");
                        ui.add_space(6.0);
                        ui.label("Trade preset");
                        ui.horizontal_wrapped(|ui| {
                            for (id, label, hint) in [
                                ("", "Skip", "Start with a blank catalog"),
                                ("painting", "Painting", "Interior and exterior paint jobs"),
                                ("gc", "General Contractor", "Multi-trade project delivery"),
                                ("remodel", "Remodel", "Kitchen, bath, and whole-home work"),
                                ("mep", "MEP", "Mechanical, electrical, and plumbing"),
                                ("roofing", "Roofing", "Roof replacement and repair"),
                            ] {
                                let selected = self.wizard_pack == id;
                                let fill = if selected { palette.accent_soft } else { palette.bg_card };
                                let response = ui.add(
                                    egui::Button::new(RichText::new(label).color(palette.text))
                                        .fill(fill)
                                        .stroke(Stroke::new(
                                            1.0,
                                            if selected { palette.accent_text } else { palette.border },
                                        ))
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(egui::vec2(0.0, 32.0)),
                                );
                                response.clone().on_hover_text(hint);
                                if response.clicked() {
                                    self.wizard_pack = id.into();
                                }
                            }
                        });
                        let hint = match self.wizard_pack.as_str() {
                            "painting" => "Interior and exterior paint jobs",
                            "gc" => "Multi-trade project delivery",
                            "remodel" => "Kitchen, bath, and whole-home work",
                            "mep" => "Mechanical, electrical, and plumbing",
                            "roofing" => "Roof replacement and repair",
                            _ => "Start with a blank catalog",
                        };
                        theme::muted(ui, palette, hint);
                        ui.add_space(12.0);
                        if theme::primary_button(ui, palette, "Get Started").clicked() {
                            self.finish_wizard(false);
                        }
                        ui.add_space(6.0);
                        if theme::secondary_button(ui, palette, "Explore with sample data").clicked() {
                            self.finish_wizard(true);
                        }
                        if !self.wizard_error.is_empty() {
                            ui.colored_label(palette.danger, &self.wizard_error);
                        }
                    });
                });
            });
    }

    fn finish_wizard(&mut self, sample: bool) {
        match self.runtime.complete_first_run(
            &self.wizard_company,
            &self.wizard_currency,
            &self.wizard_tz,
            &self.wizard_admin,
        ) {
            Ok(()) => {
                let _ = self.runtime.command("phase7.ensure_defaults", &serde_json::json!({}));
                if !self.wizard_pack.is_empty() {
                    let _ = self
                        .runtime
                        .command("pack.install", &serde_json::json!({"pack_id": self.wizard_pack}));
                }
                self.company_name = self.wizard_company.clone();
                if sample {
                    self.load_sample_data();
                }
                self.toast = Some("Company created".into());
            }
            Err(err) => self.wizard_error = err,
        }
    }

    pub(crate) fn load_sample_data(&mut self) {
        self.seed_phase10_demo();
        self.search_query.clear();
        self.search_rows.clear();
        if std::env::args().any(|arg| arg == "--automation") && std::env::var_os("CA_FILL_SEARCH").is_some() {
            self.search_query = "Kitchen".into();
            self.run_search();
        }
        self.toast = Some("Sample company data loaded".into());
    }

    pub(crate) fn draw_shell(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        self.draw_header(ui, palette);
        self.draw_status_bar(ui, palette);
        self.draw_sidebar(ui, palette);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_canvas)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ui, |ui| {
                self.draw_parent_tabs(ui, palette);
                match self.section {
                    Section::Dashboard => self.draw_dashboard(ui),
                    Section::Leads => self.draw_leads(ui),
                    Section::Clients | Section::Sites => self.draw_clients(ui),
                    Section::Jobs => self.draw_jobs(ui),
                    Section::Estimates => self.draw_estimates(ui),
                    Section::Catalog => self.draw_catalog(ui),
                    Section::Takeoff => self.draw_takeoff(ui),
                    Section::Documents => self.draw_documents(ui),
                    Section::Templates => self.draw_templates(ui),
                    Section::Proposals => self.draw_proposals(ui),
                    Section::Contracts => self.draw_contracts(ui),
                    Section::Signatures => self.draw_signatures(ui),
                    Section::Print => self.draw_print(ui),
                    Section::Execution => self.draw_execution(ui),
                    Section::Schedule => self.draw_schedule(ui),
                    Section::Subcontractors => self.draw_subs(ui),
                    Section::Plans => self.draw_plans(ui),
                    Section::Time => self.draw_time(ui),
                    Section::Equipment => self.draw_equipment(ui),
                    Section::Purchasing => self.draw_purchasing(ui),
                    Section::JobCost => self.draw_job_cost(ui),
                    Section::Billing => self.draw_billing(ui),
                    Section::Customize => self.draw_customize(ui),
                    Section::Records => self.draw_records(ui),
                    Section::Workflows => self.draw_workflows(ui),
                    Section::Automations => self.draw_automations(ui),
                    Section::Forms => self.draw_forms(ui),
                    Section::Views => self.draw_views(ui),
                    Section::Formulas => self.draw_formulas(ui),
                    Section::Designer => self.draw_designer(ui),
                    Section::Plugins => self.draw_plugins(ui),
                    Section::Packs => self.draw_packs(ui),
                    Section::Workspace => self.draw_workspace(ui),
                    Section::UsersRoles => self.draw_users_roles(ui),
                    Section::Audit => self.draw_audit(ui),
                    Section::ServerConnection => self.draw_server_connection(ui),
                    Section::Migrate => self.draw_migrate(ui),
                    Section::Conflicts => self.draw_conflicts(ui),
                    Section::Integrations => self.draw_integrations(ui),
                    Section::Portals => self.draw_portals(ui),
                    Section::Inbox => self.draw_inbox(ui),
                    Section::Tasks => self.draw_tasks(ui),
                    Section::Search => self.draw_search(ui),
                    Section::Duplicates => self.draw_duplicates(ui),
                    Section::Import => self.draw_import(ui),
                    Section::Settings => self.draw_settings(ui),
                    Section::Backup => self.draw_backup(ui),
                    Section::Review => self.draw_review(ui),
                    Section::Agents => self.draw_agents(ui),
                    Section::Security => self.draw_security(ui),
                    Section::Updates => self.draw_updates(ui),
                    Section::Licenses => self.draw_licenses(ui),
                }
            });
    }

    fn draw_parent_tabs(&mut self, ui: &mut egui::Ui, palette: Palette) {
        let tabs: &[(&str, Section)] = match self.section {
            Section::Clients | Section::Sites => &[("Clients", Section::Clients), ("Sites", Section::Sites)],
            Section::Estimates | Section::Proposals => {
                &[("Estimates", Section::Estimates), ("Proposals", Section::Proposals)]
            }
            Section::Jobs | Section::Execution => &[("Jobs", Section::Jobs), ("Execution", Section::Execution)],
            Section::Time | Section::Equipment => &[("Time", Section::Time), ("Equipment", Section::Equipment)],
            Section::Documents | Section::Contracts => {
                &[("Documents", Section::Documents), ("Contracts", Section::Contracts)]
            }
            Section::Templates | Section::Plans => &[("Templates", Section::Templates), ("Plans", Section::Plans)],
            _ => &[],
        };
        if tabs.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            for (label, section) in tabs {
                let selected = self.section == *section;
                let response = ui.add(
                    egui::Button::new(RichText::new(*label).color(if selected {
                        palette.accent_text
                    } else {
                        palette.text
                    }))
                    .fill(if selected {
                        palette.accent_soft
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(Stroke::NONE)
                    .min_size(egui::vec2(0.0, 28.0)),
                );
                self.record_widget(ui, &response, label);
                if response.clicked() {
                    self.section = *section;
                }
            }
        });
        ui.add_space(4.0);
    }

    fn draw_header(&mut self, ui: &mut egui::Ui, palette: Palette) {
        egui::Panel::top("topbar")
            .exact_size(52.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(1.0, palette.border))
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let title = self.header_title();
                    let title_response = ui.label(RichText::new(&title).size(16.0).strong());
                    self.record_widget(ui, &title_response, "Screen title");
                    ui.add_space(8.0);
                    let search_width = (ui.available_width() - 220.0).clamp(240.0, 460.0);
                    let search = theme::text_field_width(
                        ui,
                        palette,
                        &mut self.search_query,
                        "Search clients, jobs, estimates...",
                        search_width,
                    );
                    search.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search clients, jobs, estimates")
                    });
                    self.record_widget(ui, &search, "Search");
                    if self.search_focus {
                        search.request_focus();
                        self.search_focus = false;
                    }
                    ui.label(RichText::new("Ctrl+K").size(12.0).color(palette.muted));
                    if ui.button("Help").clicked() {
                        self.shortcuts_open = true;
                    }
                    if ui.button("About").clicked() {
                        self.about_open = true;
                    }
                    if search.changed() || (search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                        self.run_search();
                        if !self.search_query.trim().is_empty() {
                            self.section = Section::Search;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let theme_label = if self.runtime.settings.theme == "dark" {
                            "Light"
                        } else {
                            "Dark"
                        };
                        if theme::ghost_button(ui, palette, theme_label).clicked() {
                            self.runtime.settings.theme = if self.runtime.settings.theme == "dark" {
                                "light".into()
                            } else {
                                "dark".into()
                            };
                            self.theme_dark = self.runtime.settings.theme == "dark";
                        }
                        if self.company_name.is_empty()
                            && let Some(actor) = self.runtime.actor.as_ref()
                            && let Ok(Some(name)) = ca_storage_sqlite::company_name(
                                self.runtime.db.conn(),
                                &actor.company_id.to_canonical(),
                            )
                        {
                            self.company_name = name;
                        }
                        if self.companies.len() > 1 {
                            let current = self.company_name.clone();
                            egui::ComboBox::from_id_salt("company-switcher")
                                .selected_text(&current)
                                .show_ui(ui, |ui| {
                                    for company in self.companies.clone() {
                                        let name = company["name"].as_str().unwrap_or("").to_string();
                                        let id = company["id"].as_str().unwrap_or("").to_string();
                                        if ui.selectable_label(name == current, &name).clicked() {
                                            self.switch_company(&id, &name);
                                        }
                                    }
                                });
                        } else {
                            let badge = ui.add(
                                egui::Button::new(RichText::new(&self.company_name).color(palette.text))
                                    .fill(palette.bg_header)
                                    .stroke(Stroke::new(1.0, palette.border))
                                    .corner_radius(CornerRadius::same(6)),
                            );
                            let company = self.company_name.clone();
                            self.record_widget(ui, &badge, &company);
                        }
                        ui.scope(|ui| {
                            ui.visuals_mut().widgets.inactive.weak_bg_fill = palette.accent;
                            ui.visuals_mut().widgets.inactive.bg_fill = palette.accent;
                            ui.visuals_mut().widgets.hovered.weak_bg_fill = palette.accent;
                            ui.visuals_mut().widgets.hovered.bg_fill = palette.accent;
                            ui.visuals_mut().widgets.active.weak_bg_fill = palette.accent;
                            ui.visuals_mut().widgets.open.weak_bg_fill = palette.accent;
                            ui.visuals_mut().override_text_color = Some(Color32::WHITE);
                            ui.menu_button(RichText::new("+ New").strong().color(Color32::WHITE), |ui| {
                                ui.visuals_mut().override_text_color = Some(palette.text);
                                if ui.button("New Lead").clicked() {
                                    self.section = Section::Leads;
                                    self.crm.begin_new(Section::Leads);
                                    ui.close();
                                }
                                if ui.button("New Client").clicked() {
                                    self.section = Section::Clients;
                                    self.crm.begin_new(Section::Clients);
                                    ui.close();
                                }
                                if ui.button("New Estimate").clicked() {
                                    self.section = Section::Estimates;
                                    let mut input = serde_json::json!({"title": "New estimate"});
                                    if !self.crm.selected_account.is_empty() {
                                        input["account_id"] = serde_json::json!(self.crm.selected_account);
                                    }
                                    let _ = self.runtime.command("estimate.create", &input);
                                    ui.close();
                                }
                                if ui.button("New Job").clicked() {
                                    self.section = Section::Jobs;
                                    self.crm.begin_new(Section::Jobs);
                                    if !self.crm.selected_account.is_empty() {
                                        self.crm.extra = self.crm.selected_account.clone();
                                    }
                                    ui.close();
                                }
                                if ui.button("New Invoice").clicked() {
                                    self.section = Section::Billing;
                                    ui.close();
                                }
                            });
                        });
                    });
                });
            });
    }

    fn header_title(&mut self) -> String {
        if matches!(self.section, Section::Jobs | Section::Execution)
            && self.crm.job_tab == "hub"
            && let Ok(job) = self
                .runtime
                .query("jobs.get", &serde_json::json!({"id": self.crm.selected_job}))
        {
            let number = json_text(&job["job_number"]);
            let name = json_text(&job["name"]);
            let name = if name.is_empty() { "Job".into() } else { name };
            return format!("Jobs > #{number} {name}");
        }
        nav::screen_title(self.section).to_string()
    }

    fn draw_sidebar(&mut self, ui: &mut egui::Ui, palette: Palette) {
        egui::Panel::left("nav")
            .exact_size(228.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_sidebar)
                    .stroke(Stroke::new(1.0, palette.border))
                    .inner_margin(egui::Margin::symmetric(8, 8)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let footer = 42.0;
                let scroll_h = (ui.available_height() - footer).max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt("nav-scroll")
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        for group in GROUPS {
                            ui.add_space(4.0);
                            ui.label(RichText::new(group.title).size(11.0).color(palette.muted).strong());
                            for item in group.items {
                                self.nav_row(ui, palette, item.section, item.label, item.icon);
                            }
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new("TOOLS & ADMIN").size(11.0).color(palette.muted).strong());
                        let tools_label = if self.tools_admin_open {
                            "Tools & Admin  v"
                        } else {
                            "Tools & Admin  >"
                        };
                        if self.nav_toggle(ui, palette, tools_label, self.tools_admin_open) {
                            self.tools_admin_open = !self.tools_admin_open;
                            self.tools_admin_reveal = self.tools_admin_open;
                        }
                        if self.tools_admin_open {
                            for item in TOOLS_ITEMS {
                                let response = self.nav_row(ui, palette, item.section, item.label, item.icon);
                                if self.tools_admin_reveal && item.label == "Catalog" {
                                    response.scroll_to_me(Some(egui::Align::TOP));
                                }
                            }
                            let advanced = if self.advanced_open {
                                "Advanced / Platform  v"
                            } else {
                                "Advanced / Platform  >"
                            };
                            let advanced_response = self.nav_toggle_response(ui, palette, advanced, self.advanced_open);
                            if advanced_response.clicked() {
                                self.advanced_open = !self.advanced_open;
                            }
                            if self.tools_admin_reveal {
                                advanced_response.scroll_to_me(Some(egui::Align::BOTTOM));
                                self.tools_admin_reveal = false;
                            }
                            if self.advanced_open {
                                for item in ADVANCED_ITEMS {
                                    self.nav_row(ui, palette, item.section, item.label, item.icon);
                                }
                            }
                        }
                    });
                ui.separator();
                let review_label = if self.last_pending > 0 {
                    format!("Review Queue ({})", self.last_pending)
                } else {
                    "Review Queue".into()
                };
                self.nav_row(ui, palette, Section::Review, &review_label, theme::Icon::Tasks);
                self.nav_row(ui, palette, Section::Settings, "Settings", theme::Icon::Settings);
            });
    }

    fn nav_toggle(&mut self, ui: &mut egui::Ui, palette: Palette, label: &str, open: bool) -> bool {
        self.nav_toggle_response(ui, palette, label, open).clicked()
    }

    fn nav_toggle_response(&mut self, ui: &mut egui::Ui, palette: Palette, label: &str, open: bool) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
        let fill = if open || response.hovered() {
            palette.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 6.0, fill);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(8.0, 4.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center))
                .sense(egui::Sense::hover()),
        );
        child.add(egui::Label::new(RichText::new(label).strong().color(palette.text)).selectable(false));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Tools & Admin"));
        self.record_widget(ui, &response, "Tools & Admin");
        response
    }

    fn nav_row(
        &mut self,
        ui: &mut egui::Ui,
        palette: Palette,
        section: Section,
        label: &str,
        icon: theme::Icon,
    ) -> egui::Response {
        let active = nav::section_matches(self.section, section);
        let fill = if active {
            palette.accent_soft
        } else {
            Color32::TRANSPARENT
        };
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
        if response.hovered() && !active {
            ui.painter().rect_filled(rect, 6.0, palette.hover);
        } else {
            ui.painter().rect_filled(rect, 6.0, fill);
        }
        if active {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.left_top(), egui::vec2(3.0, rect.height())),
                1.0,
                palette.accent,
            );
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(8.0, 4.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center))
                .sense(egui::Sense::hover()),
        );
        theme::nav_icon(&mut child, palette, icon, active);
        let text = if active {
            RichText::new(label).strong().color(palette.text)
        } else {
            RichText::new(label).color(palette.text)
        };
        child.add(egui::Label::new(text).selectable(false));
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        self.record_widget(ui, &response, label);
        if response.clicked() {
            self.section = section;
            if section == Section::Review {
                self.refresh_review();
            }
            if section == Section::Agents {
                self.refresh_agents();
            }
            if section == Section::Jobs {
                self.crm.job_tab.clear();
            }
        }
        response
    }

    fn draw_status_bar(&mut self, ui: &mut egui::Ui, palette: Palette) {
        egui::Panel::bottom("status")
            .exact_size(32.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(1.0, palette.border))
                    .inner_margin(egui::Margin::symmetric(12, 0)),
            )
            .show(ui, |ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_height(ui.available_height());
                    ui.spacing_mut().interact_size.y = 18.0;
                    ui.spacing_mut().button_padding = egui::vec2(8.0, 2.0);
                    let text = self.status_bar_text();
                    let label = ui.label(RichText::new(text).size(12.0).color(palette.muted));
                    self.record_widget(ui, &label, "Status");
                    let backup = ui.add(
                        egui::Button::new(RichText::new("Backup").size(12.0).color(palette.text))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(6))
                            .min_size(egui::vec2(0.0, 18.0)),
                    );
                    self.record_widget(ui, &backup, "Backup");
                    if backup.clicked() {
                        self.section = Section::Backup;
                    }
                });
            });
    }

    pub(crate) fn human_backup_label(&self) -> String {
        match self.runtime.last_backup.as_deref() {
            None | Some("") | Some("never") => "No backup yet".into(),
            Some(name) => {
                let path = self.runtime.paths.backups.join(name);
                if let Ok(meta) = std::fs::metadata(&path)
                    && let Ok(modified) = meta.modified()
                {
                    let datetime: chrono::DateTime<chrono::Local> = modified.into();
                    format!("Today, {}", datetime.format("%-I:%M %p"))
                } else {
                    "Today".into()
                }
            }
        }
    }

    pub(crate) fn status_bar_text(&mut self) -> String {
        let backup = self.human_backup_label();
        format!(
            "{}  |  {}  |  {} bytes  |  schema {}  |  Last backup: {backup}",
            self.company_name,
            self.runtime.paths.db_path().display(),
            self.runtime.db_size(),
            self.runtime.schema()
        )
    }
}

fn json_text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Object(map) => map.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}
