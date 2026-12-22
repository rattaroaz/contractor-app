//! Phase 10 integrations, portals, and communications inbox.

use eframe::egui::{self, RichText};
use serde_json::{Value, json};

use crate::app::{DesktopApp, compute_column_widths, left_cell, snap_scroll_height, truncate_to_width};
use crate::ui::theme::{self, Palette};

/// Phase 10 UI state.
#[derive(Default)]
pub struct Phase10Ui {
    /// Integrations tab.
    pub integ_tab: String,
    /// Provider to connect.
    pub provider: String,
    /// Refresh token (never displayed after save).
    pub refresh_token: String,
    /// Selected row.
    pub selected: usize,
    /// Conflict resolution.
    pub resolution: String,
    /// Portal invite email.
    pub invite_email: String,
    /// Portal kind.
    pub invite_kind: String,
    /// Inbox filter.
    pub inbox_tab: String,
}

impl DesktopApp {
    pub(crate) fn seed_phase10_demo(&mut self) {
        self.seed_phase9_demo();
        let _ = self.runtime.command("phase10.ensure_defaults", &json!({}));
        if self.phase10.integ_tab.is_empty() {
            self.phase10.integ_tab = "connections".into();
        }
        if self.phase10.provider.is_empty() {
            self.phase10.provider = "qbo".into();
        }
        if self.phase10.refresh_token.is_empty() {
            self.phase10.refresh_token = "sandbox-refresh-token".into();
        }
        if self.phase10.resolution.is_empty() {
            self.phase10.resolution = "keep_ours".into();
        }
        if self.phase10.invite_email.is_empty() {
            self.phase10.invite_email = "client@example.com".into();
        }
        if self.phase10.invite_kind.is_empty() {
            self.phase10.invite_kind = "client".into();
        }
        if self.phase10.inbox_tab.is_empty() {
            self.phase10.inbox_tab = "unfiled".into();
        }
        let connections = rows(self.runtime.query("accounting.connections", &json!({})));
        if connections.is_empty() {
            let _ = self.runtime.command(
                "accounting.connect",
                &json!({"provider": "qbo", "refresh_token": "sandbox-refresh-token", "realm_or_tenant_id": "sandbox"}),
            );
            let _ = self
                .runtime
                .command("accounting.import_catalog", &json!({"provider": "qbo"}));
            let _ = self.runtime.command(
                "accounting.detect_conflict",
                &json!({
                    "provider": "qbo",
                    "entity": "invoice",
                    "entity_id": "INV-1001",
                    "internal": {"total_minor": 100000, "status": "posted"},
                    "external": {"total_minor": 95000, "status": "posted"}
                }),
            );
        }
        let users = rows(self.runtime.query("portal.users", &json!({})));
        if users.is_empty() {
            let _ = self.runtime.command(
                "portal.invite",
                &json!({"kind": "client", "email": "client@example.com"}),
            );
            let _ = self
                .runtime
                .command("portal.invite", &json!({"kind": "crew", "email": "crew@example.com"}));
            let _ = self
                .runtime
                .command("portal.invite", &json!({"kind": "sub", "email": "sub@example.com"}));
        }
        let inbox = rows(self.runtime.query("comms.inbox", &json!({})));
        if inbox.is_empty() {
            let _ = self.runtime.command(
                "comms.ingest",
                &json!({
                    "channel": "email",
                    "from": "pat@example.com",
                    "to": "office@example.com",
                    "subject": "Question about J-100",
                    "body": "Can we confirm the start date?",
                    "thread_id": "t-1"
                }),
            );
            let _ = self.runtime.command(
                "comms.ingest",
                &json!({
                    "channel": "sms",
                    "from": "+15555550100",
                    "to": "+15555550199",
                    "subject": "",
                    "body": "Running late",
                    "thread_id": "t-2"
                }),
            );
        }
    }

    pub(crate) fn draw_integrations(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Integrations");
        self.record_widget(ui, &heading, "Integrations");
        ui.horizontal(|ui| {
            for (id, label) in [
                ("connections", "Connections"),
                ("mapping", "Mapping"),
                ("queue", "Queue"),
                ("conflicts", "Conflicts"),
            ] {
                let selected = self.phase10.integ_tab == id;
                let response = ui.selectable_label(selected, label);
                self.record_widget(ui, &response, label);
                if response.clicked() {
                    self.phase10.integ_tab = id.into();
                }
            }
        });
        match self.phase10.integ_tab.as_str() {
            "mapping" => self.draw_integration_mapping(ui),
            "queue" => self.draw_integration_queue(ui),
            "conflicts" => self.draw_integration_conflicts(ui),
            _ => self.draw_integration_connections(ui),
        }
    }

    fn draw_integration_connections(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        let connections = rows(self.runtime.query("accounting.connections", &json!({})));
        if connections.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(12.0);
                theme::card_frame(palette).show(ui, |ui| {
                    ui.set_max_width(440.0);
                    ui.vertical_centered(|ui| {
                        theme::section_title(ui, "No connections yet");
                        ui.add_space(6.0);
                        theme::muted(
                            ui,
                            palette,
                            "Connect QuickBooks Online or Xero to sync invoices and payments.",
                        );
                    });
                });
            });
        }
        ui.add_space(8.0);
        theme::card_frame(palette).show(ui, |ui| {
            theme::section_title(ui, "Connect accounting");
            theme::muted(
                ui,
                palette,
                "Choose QuickBooks Online or Xero, then enter the connection key.",
            );
            ui.add_space(8.0);
            egui::Grid::new("integration-connect")
                .num_columns(2)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Provider");
                    egui::ComboBox::from_id_salt("provider")
                        .selected_text(provider_label(&self.phase10.provider))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.phase10.provider, "qbo".into(), "QuickBooks Online");
                            ui.selectable_value(&mut self.phase10.provider, "xero".into(), "Xero");
                        });
                    ui.end_row();
                    ui.label("Connection key");
                    ui.add(egui::TextEdit::singleline(&mut self.phase10.refresh_token).password(true));
                    ui.end_row();
                });
            ui.add_space(8.0);
            if theme::primary_button(ui, palette, "Connect").clicked() {
                let _ = self.runtime.command(
                    "accounting.connect",
                    &json!({"provider": self.phase10.provider, "refresh_token": self.phase10.refresh_token}),
                );
            }
        });
        if connections.is_empty() {
            return;
        }
        ui.add_space(12.0);
        let table: Vec<Vec<String>> = connections
            .iter()
            .map(|row| {
                vec![
                    provider_label(&text(&row["provider"])),
                    human_status(&text(&row["status"])),
                    text(&row["realm_or_tenant_id"]),
                    human_time(&text(&row["last_success_at"])),
                ]
            })
            .collect();
        self.draw_connections_table(ui, palette, &table);
    }

    fn draw_connections_table(&mut self, ui: &mut egui::Ui, palette: Palette, rows: &[Vec<String>]) {
        let headers = ["Provider", "Status", "Account", "Last success"];
        let gap = 8.0;
        let widths = compute_column_widths(
            ui,
            &headers,
            rows,
            ui.available_width(),
            gap,
            &[false, false, false, true],
        );
        theme::card_frame(palette).show(ui, |ui| {
            theme::paint_header_band(ui, palette, 32.0);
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
                    for ((name, width), value) in headers.iter().zip(widths.iter()).zip(row.iter()) {
                        let response = if theme::is_status_column(name) {
                            theme::status_cell(ui, palette, *width, value)
                        } else {
                            left_cell(ui, *width, value.as_str(), true)
                        };
                        self.record_widget(ui, &response, &format!("{name} {value}"));
                        if response.clicked() {
                            self.phase10.selected = index;
                        }
                    }
                });
                ui.separator();
            }
        });
    }

    fn draw_integration_mapping(&mut self, ui: &mut egui::Ui) {
        let mappings = rows(self.runtime.query("accounting.mappings", &json!({})));
        ui.label(count_label(mappings.len(), "mapping", "mappings"));
        let table: Vec<Vec<String>> = mappings
            .iter()
            .map(|row| {
                vec![
                    text(&row["internal_kind"]),
                    text(&row["external_name"]),
                    text(&row["external_id"]),
                    text(&row["internal_id"]),
                ]
            })
            .collect();
        self.draw_phase10_table(
            ui,
            &["Kind", "External name", "External id", "Internal id"],
            &table,
            &[false, true, false, true],
        );
        selected_row(ui, mappings.len(), self.phase10.selected);
    }

    fn draw_integration_queue(&mut self, ui: &mut egui::Ui) {
        if ui.button("Run worker").clicked() {
            let _ = self.runtime.command("accounting.worker_tick", &json!({}));
        }
        let queue = rows(self.runtime.query("accounting.queue", &json!({})));
        ui.label(count_label(queue.len(), "queue item", "queue items"));
        let table: Vec<Vec<String>> = queue
            .iter()
            .map(|row| {
                vec![
                    text(&row["provider"]),
                    text(&row["entity_table"]),
                    text(&row["operation"]),
                    text(&row["status"]),
                    text(&row["attempts"]),
                ]
            })
            .collect();
        self.draw_phase10_table(
            ui,
            &["Provider", "Entity", "Operation", "Status", "Attempts"],
            &table,
            &[false, false, false, false, false],
        );
        selected_row(ui, queue.len(), self.phase10.selected);
    }

    fn draw_integration_conflicts(&mut self, ui: &mut egui::Ui) {
        let conflicts = rows(self.runtime.query("accounting.list_conflicts", &json!({})));
        ui.label(count_label(conflicts.len(), "conflict", "conflicts"));
        let table: Vec<Vec<String>> = conflicts
            .iter()
            .map(|row| {
                let diff = row["diff"]
                    .as_array()
                    .and_then(|items| items.first())
                    .and_then(|item| item["label"].as_str())
                    .unwrap_or("")
                    .to_string();
                vec![text(&row["provider"]), text(&row["entity"]), diff, text(&row["status"])]
            })
            .collect();
        self.draw_phase10_table(
            ui,
            &["Provider", "Entity", "Diff", "Status"],
            &table,
            &[false, false, true, false],
        );
        selected_row(ui, conflicts.len(), self.phase10.selected);
        if let Some(row) = conflicts.get(self.phase10.selected) {
            ui.horizontal(|ui| {
                ui.label("Resolution");
                egui::ComboBox::from_id_salt("resolution")
                    .selected_text(&self.phase10.resolution)
                    .show_ui(ui, |ui| {
                        for choice in ["keep_ours", "keep_theirs", "edit", "retry", "skip"] {
                            ui.selectable_value(&mut self.phase10.resolution, choice.into(), choice);
                        }
                    });
                if ui.button("Apply").clicked() {
                    let _ = self.runtime.command(
                        "accounting.resolve_conflict",
                        &json!({"id": row["id"], "resolution": self.phase10.resolution}),
                    );
                }
            });
        }
    }

    pub(crate) fn draw_portals(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Portals");
        self.record_widget(ui, &heading, "Portals");
        egui::Grid::new("portal-invite")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Kind");
                egui::ComboBox::from_id_salt("portal-kind")
                    .selected_text(&self.phase10.invite_kind)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.phase10.invite_kind, "client".into(), "client");
                        ui.selectable_value(&mut self.phase10.invite_kind, "sub".into(), "sub");
                        ui.selectable_value(&mut self.phase10.invite_kind, "crew".into(), "crew");
                    });
                ui.end_row();
                ui.label("Email");
                ui.text_edit_singleline(&mut self.phase10.invite_email);
                ui.end_row();
            });
        if ui.button("Invite").clicked() {
            let _ = self.runtime.command(
                "portal.invite",
                &json!({"kind": self.phase10.invite_kind, "email": self.phase10.invite_email}),
            );
        }
        let users = rows(self.runtime.query("portal.users", &json!({})));
        ui.label(count_label(users.len(), "portal user", "portal users"));
        let table: Vec<Vec<String>> = users
            .iter()
            .map(|row| {
                vec![
                    text(&row["kind"]),
                    text(&row["email"]),
                    text(&row["status"]),
                    yes_no_status(&row["status"]),
                ]
            })
            .collect();
        self.draw_phase10_table(
            ui,
            &["Kind", "Email", "Status", "Active"],
            &table,
            &[false, true, false, false],
        );
        selected_row(ui, users.len(), self.phase10.selected);
        if let Some(row) = users.get(self.phase10.selected)
            && ui.button("Revoke").clicked()
        {
            let _ = self.runtime.command("portal.revoke", &json!({"id": row["id"]}));
        }
        let activity = rows(self.runtime.query("portal.activity", &json!({})));
        ui.label(count_label(activity.len(), "activity row", "activity rows"));
    }

    pub(crate) fn draw_inbox(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Communications");
        self.record_widget(ui, &heading, "Communications");
        ui.horizontal(|ui| {
            for (id, label) in [("unfiled", "Unfiled"), ("all", "All")] {
                let selected = self.phase10.inbox_tab == id;
                let response = ui.selectable_label(selected, label);
                self.record_widget(ui, &response, label);
                if response.clicked() {
                    self.phase10.inbox_tab = id.into();
                }
            }
        });
        let query = if self.phase10.inbox_tab == "unfiled" {
            "comms.list_unfiled"
        } else {
            "comms.inbox"
        };
        let messages = rows(self.runtime.query(query, &json!({})));
        ui.label(count_label(messages.len(), "message", "messages"));
        let table: Vec<Vec<String>> = messages
            .iter()
            .map(|row| {
                vec![
                    text(&row["channel"]),
                    text(&row["sender"]),
                    text(&row["subject"]),
                    yes_no_filed(&row["filed"]),
                    text(&row["job_id"]),
                ]
            })
            .collect();
        self.draw_phase10_table(
            ui,
            &["Channel", "From", "Subject", "Filed", "Job"],
            &table,
            &[false, true, true, false, false],
        );
        selected_row(ui, messages.len(), self.phase10.selected);
    }

    fn draw_phase10_table(&mut self, ui: &mut egui::Ui, headers: &[&str], rows: &[Vec<String>], truncatable: &[bool]) {
        let gap = 8.0;
        let avail = ui.available_width();
        let widths = compute_column_widths(ui, headers, rows, avail, gap, truncatable);
        let footer_h = 56.0;
        let height = snap_scroll_height((ui.available_height() - footer_h).max(72.0), 28.0);
        egui::ScrollArea::both()
            .id_salt(format!("phase10-{}", headers.join("-")))
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .max_height(height)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (name, width) in headers.iter().zip(widths.iter()) {
                        let response = left_cell(ui, *width, RichText::new(*name).strong(), false);
                        self.record_widget(ui, &response, name);
                    }
                });
                for (index, row) in rows.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for ((name, width), value) in headers.iter().zip(widths.iter()).zip(row.iter()) {
                            let shown = truncate_to_width(ui, value, *width);
                            let response = left_cell(ui, *width, shown.as_str(), true);
                            self.record_widget(ui, &response, &format!("{name} {value}"));
                            if response.clicked() {
                                self.phase10.selected = index;
                            }
                        }
                    });
                }
            });
    }
}

fn rows(result: Result<Value, String>) -> Vec<Value> {
    result.ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(flag) => {
            if *flag {
                "Yes".into()
            } else {
                "No".into()
            }
        }
        other => other.to_string(),
    }
}

fn yes_no_filed(value: &Value) -> String {
    if value.as_i64() == Some(1) || value.as_bool() == Some(true) || value.as_str() == Some("1") {
        "Yes".into()
    } else {
        "No".into()
    }
}

fn yes_no_status(value: &Value) -> String {
    if value.as_str() == Some("revoked") {
        "No".into()
    } else {
        "Yes".into()
    }
}

fn count_label(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("1 {singular}")
    } else {
        format!("{count} {plural}")
    }
}

fn provider_label(provider: &str) -> String {
    match provider {
        "qbo" => "QuickBooks Online".into(),
        "xero" => "Xero".into(),
        other => other.to_string(),
    }
}

fn human_time(value: &str) -> String {
    if value.ends_with('Z') {
        value.trim_end_matches('Z').replace('T', " ")
    } else {
        value.to_string()
    }
}

fn human_status(status: &str) -> String {
    if status.is_empty() {
        "Connected".into()
    } else {
        let mut chars = status.replace('_', " ");
        if let Some(first) = chars.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        chars
    }
}

fn selected_row(ui: &mut egui::Ui, len: usize, index: usize) {
    if len == 0 {
        ui.label("Nothing selected yet");
    } else {
        ui.label(format!("Selected row {}", index.min(len - 1) + 1));
    }
}
