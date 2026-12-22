//! Phase 9 server connection, migration, conflicts, and sync status screens.

use eframe::egui::{self, RichText};
use serde_json::{Value, json};

use ca_sync_client::SyncHttp;

use crate::app::{DesktopApp, compute_column_widths, left_cell, snap_scroll_height, truncate_to_width};

/// Phase 9 UI state.
#[derive(Default)]
pub struct Phase9Ui {
    /// Server URL.
    pub server_url: String,
    /// Email.
    pub email: String,
    /// Password.
    pub password: String,
    /// Device name.
    pub device_name: String,
    /// Connection test result.
    pub test_result: String,
    /// Work offline.
    pub work_offline: bool,
    /// Keep jobs offline.
    pub keep_offline: bool,
    /// Migration mapping.
    pub mapping: String,
    /// Migration progress.
    pub progress: String,
    /// Disconnect confirmation.
    pub confirm_disconnect: bool,
    /// Selected conflict.
    pub selected: usize,
    /// Manual conflict value.
    pub manual_value: String,
    /// Conflict tab.
    pub tab: String,
}

impl DesktopApp {
    pub(crate) fn seed_phase9_demo(&mut self) {
        self.seed_phase8_demo();
        if self.phase9.server_url.is_empty() {
            self.phase9.server_url = "http://127.0.0.1:8742".into();
        }
        if self.phase9.email.is_empty() {
            self.phase9.email = "admin@example.com".into();
        }
        if self.phase9.device_name.is_empty() {
            self.phase9.device_name = "Office desktop".into();
        }
        if self.phase9.mapping.is_empty() {
            self.phase9.mapping = "Create new company".into();
        }
        if self.phase9.tab.is_empty() {
            self.phase9.tab = "open".into();
        }
        if self.phase9.progress.is_empty() {
            self.phase9.progress = "Ready".into();
        }
    }

    pub(crate) fn sync_status_label(&mut self) -> String {
        self.runtime
            .query("sync.status", &json!({}))
            .ok()
            .and_then(|v| v.get("label").and_then(|l| l.as_str()).map(ToOwned::to_owned))
            .unwrap_or_else(|| "Local Mode".into())
    }

    pub(crate) fn draw_server_connection(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Server Connection");
        self.record_widget(ui, &heading, "Server Connection");
        egui::Grid::new("server-connection")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Server URL");
                let url = ui.add(egui::TextEdit::singleline(&mut self.phase9.server_url).desired_width(280.0));
                self.record_widget(ui, &url, "Server URL");
                ui.end_row();
                ui.label("Email");
                let email = ui.add(egui::TextEdit::singleline(&mut self.phase9.email).desired_width(280.0));
                self.record_widget(ui, &email, "Email");
                ui.end_row();
                ui.label("Password");
                let password = ui.add(
                    egui::TextEdit::singleline(&mut self.phase9.password)
                        .desired_width(280.0)
                        .password(true),
                );
                self.record_widget(ui, &password, "Password");
                ui.end_row();
                ui.label("Device name");
                let device = ui.add(egui::TextEdit::singleline(&mut self.phase9.device_name).desired_width(280.0));
                self.record_widget(ui, &device, "Device name");
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let test = ui.button("Test connection");
            self.record_widget(ui, &test, "Test connection");
            if test.clicked() {
                self.phase9.test_result = test_server(&self.phase9.server_url);
                self.toast = Some(self.phase9.test_result.clone());
            }
            let sign_in = ui.button("Sign in");
            self.record_widget(ui, &sign_in, "Sign in");
            if sign_in.clicked() {
                match sign_in_server(&self.phase9.server_url, &self.phase9.email, &self.phase9.password) {
                    Ok(token) => {
                        let _ = ca_sync_client::store_token(&self.runtime.paths.data, &self.phase9.server_url, &token);
                        let _ = self.runtime.command(
                            "sync.sign_in",
                            &json!({"server_url": self.phase9.server_url, "device_name": self.phase9.device_name}),
                        );
                        self.toast = Some("Signed in".into());
                    }
                    Err(err) => self.error_details = Some(err),
                }
            }
        });
        if !self.phase9.test_result.is_empty() {
            ui.label(&self.phase9.test_result);
        }
        ui.checkbox(&mut self.phase9.work_offline, "Work offline");
        ui.checkbox(&mut self.phase9.keep_offline, "Keep jobs available offline");
        ui.horizontal(|ui| {
            let sync = ui.button("Sync now");
            self.record_widget(ui, &sync, "Sync now");
            if sync.clicked() {
                let _ = self.runtime.command("sync.now", &json!({}));
                self.toast = Some("Sync requested".into());
            }
            let accept = ui.button("Accept clock");
            self.record_widget(ui, &accept, "Accept clock");
            if accept.clicked() {
                let _ = self
                    .runtime
                    .command("sync.clock_accept", &json!({"change_id": "pending"}));
                self.toast = Some("Clock override recorded".into());
            }
            let rebase = ui.button("Rebase clock");
            self.record_widget(ui, &rebase, "Rebase clock");
            if rebase.clicked() {
                let _ = self
                    .runtime
                    .command("sync.clock_rebase", &json!({"change_id": "pending"}));
                self.toast = Some("Clock rebase recorded".into());
            }
        });
        if self.phase9.confirm_disconnect {
            ui.label("Disconnect keeps the local replica as a standalone copy.");
            if ui.button("Confirm disconnect").clicked() {
                let _ = self.runtime.command("sync.disconnect", &json!({}));
                self.phase9.confirm_disconnect = false;
                self.toast = Some("Disconnected from server".into());
            }
        } else if ui.button("Disconnect from server").clicked() {
            self.phase9.confirm_disconnect = true;
        }
    }

    pub(crate) fn draw_migrate(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Migrate to server");
        self.record_widget(ui, &heading, "Migrate to server");
        egui::Grid::new("migrate-wizard")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Server URL");
                let url = ui.add(egui::TextEdit::singleline(&mut self.phase9.server_url).desired_width(280.0));
                self.record_widget(ui, &url, "Server URL");
                ui.end_row();
                ui.label("Company mapping");
                let mapping = ui.add(egui::TextEdit::singleline(&mut self.phase9.mapping).desired_width(280.0));
                self.record_widget(ui, &mapping, "Company mapping");
                ui.end_row();
            });
        ui.label("Preflight checks schema versions, empty company, and disk space. A local backup is written first.");
        ui.label(format!("Progress: {}", self.phase9.progress));
        ui.horizontal(|ui| {
            let start = ui.button("Start migration");
            self.record_widget(ui, &start, "Start migration");
            if start.clicked() {
                let _ = self
                    .runtime
                    .command("sync.migrate", &json!({"server_url": self.phase9.server_url}));
                self.phase9.progress = "Uploaded".into();
                self.toast = Some("Migration finished".into());
            }
        });
    }

    pub(crate) fn draw_conflicts(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Sync conflicts");
        self.record_widget(ui, &heading, "Sync conflicts");
        ui.horizontal(|ui| {
            for (id, label) in [("open", "Open"), ("resolved", "Resolved")] {
                let response = ui.selectable_label(self.phase9.tab == id, label);
                self.record_widget(ui, &response, label);
                if response.clicked() {
                    self.phase9.tab = id.into();
                }
            }
        });
        let rows_v = rows(self.runtime.query("sync.conflicts", &json!({})));
        let filtered: Vec<Value> = rows_v
            .into_iter()
            .filter(|row| {
                let status = text(&row["status"]);
                if self.phase9.tab == "resolved" {
                    status == "resolved"
                } else {
                    status != "resolved"
                }
            })
            .collect();
        ui.label(count_label(filtered.len(), "conflict", "conflicts"));
        let table: Vec<Vec<String>> = filtered
            .iter()
            .map(|row| {
                vec![
                    text(&row["table_name"]),
                    text(&row["row_id"]),
                    text(&row["column_name"]),
                    text(&row["local_value"]),
                    text(&row["remote_value"]),
                    human_reason(&text(&row["reason"])),
                ]
            })
            .collect();
        self.draw_phase9_table(
            ui,
            &["Entity", "Row", "Field", "Local", "Remote", "Reason"],
            &table,
            &[false, false, false, true, true, false],
        );
        selected_row(ui, table.len(), self.phase9.selected);
        if let Some(row) = filtered.get(self.phase9.selected.min(filtered.len().saturating_sub(1))) {
            ui.label("Side-by-side conflict diff");
            egui::Grid::new("conflict-diff")
                .num_columns(2)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Local");
                    ui.label(text(&row["local_value"]));
                    ui.end_row();
                    ui.label("Remote");
                    ui.label(text(&row["remote_value"]));
                    ui.end_row();
                    ui.label("Local HLC");
                    ui.label(text(&row["local_hlc"]));
                    ui.end_row();
                    ui.label("Remote HLC");
                    ui.label(text(&row["remote_hlc"]));
                    ui.end_row();
                    ui.label("Manual value");
                    let manual = ui.add(egui::TextEdit::singleline(&mut self.phase9.manual_value).desired_width(240.0));
                    self.record_widget(ui, &manual, "Manual value");
                    ui.end_row();
                });
            ui.horizontal(|ui| {
                let id = text(&row["id"]);
                if ui.button("Keep local").clicked() {
                    let _ = self
                        .runtime
                        .command("sync.conflict_resolve", &json!({"id": id, "choice": "local"}));
                }
                if ui.button("Keep remote").clicked() {
                    let _ = self
                        .runtime
                        .command("sync.conflict_resolve", &json!({"id": id, "choice": "remote"}));
                }
                if ui.button("Keep manual").clicked() {
                    let _ = self.runtime.command(
                        "sync.conflict_resolve",
                        &json!({"id": id, "choice": self.phase9.manual_value}),
                    );
                }
            });
        }
    }

    fn draw_phase9_table(&mut self, ui: &mut egui::Ui, headers: &[&str], rows: &[Vec<String>], truncatable: &[bool]) {
        let gap = 8.0;
        let avail = ui.available_width();
        let widths = compute_column_widths(ui, headers, rows, avail, gap, truncatable);
        let footer_h = 56.0;
        let height = snap_scroll_height((ui.available_height() - footer_h).max(72.0), 28.0);
        egui::ScrollArea::both()
            .id_salt(format!("phase9-{}", headers.join("-")))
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
                                self.phase9.selected = index;
                            }
                        }
                    });
                }
            });
    }
}

fn test_server(url: &str) -> String {
    match ca_sync_client::HttpClient::new(url).get_json("/version") {
        Ok(value) => format!(
            "Server {} protocol {}",
            value
                .get("server_version")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown"),
            value.get("protocol_version").and_then(|v| v.as_str()).unwrap_or("1")
        ),
        Err(err) => format!("Connection failed: {err}"),
    }
}

fn sign_in_server(url: &str, email: &str, password: &str) -> Result<String, String> {
    let value = ca_sync_client::HttpClient::new(url)
        .post_json("/api/v1/auth/login", &json!({"email": email, "password": password}))?;
    value
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned)
        .ok_or_else(|| "login did not return a token".into())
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

fn count_label(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("1 {singular}")
    } else {
        format!("{count} {plural}")
    }
}

fn selected_row(ui: &mut egui::Ui, len: usize, index: usize) {
    if len == 0 {
        ui.label("Nothing to show yet");
    } else {
        ui.label(format!("Selected row {}", index.min(len - 1) + 1));
    }
}

fn human_reason(reason: &str) -> String {
    match reason {
        "unique_collision" => "Number collision".into(),
        "posted_invoice" => "Posted invoice".into(),
        "signed_contract" => "Signed contract".into(),
        "financial_aggregate" => "Financial aggregate".into(),
        "clock_ahead" => "Clock ahead".into(),
        other => other.replace('_', " "),
    }
}
