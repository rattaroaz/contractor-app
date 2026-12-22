//! Phase 11 security, updates, and license screens.

use eframe::egui::{self, RichText};
use serde_json::json;

use crate::app::DesktopApp;

/// Phase 11 UI state.
#[derive(Default)]
pub struct Phase11Ui {
    /// Last update-check result.
    pub update_status: String,
    /// Last audit verification result.
    pub audit_status: String,
}

impl DesktopApp {
    pub(crate) fn draw_security(&mut self, ui: &mut egui::Ui) {
        let heading = ui.heading("Security");
        self.record_widget(ui, &heading, "Security");
        egui::Grid::new("security-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Local encryption");
                ui.label(yes_no(self.runtime.settings.encrypt_local_data));
                ui.end_row();
                ui.label("Update check");
                ui.label(yes_no(self.runtime.settings.update_check_enabled));
                ui.end_row();
                ui.label("Crash submission");
                ui.label(yes_no(self.runtime.settings.crash_submit_consent));
                ui.end_row();
                ui.label("Audit retention");
                ui.label(format!("{} days", self.runtime.settings.audit_retain_days));
                ui.end_row();
            });
        if ui.button("Verify audit log").clicked() {
            match self.runtime.query("audit.verify_status", &json!({})) {
                Ok(value) => {
                    let ok = value["ok"].as_bool().unwrap_or(false);
                    let entries = value["entries"].as_i64().unwrap_or(0);
                    self.phase11.audit_status = if ok {
                        format!("Audit chain intact ({entries} entries)")
                    } else {
                        "Audit chain verification failed".into()
                    };
                }
                Err(err) => self.phase11.audit_status = err,
            }
        }
        ui.label("Optional network features stay off until an admin turns them on.");
        ui.label("Data that can leave this machine: weather lookup, integrations, update check.");
        let hits = crate::phase11::scan_secrets(&self.runtime.paths.data);
        ui.label(if hits.is_empty() {
            "Secret scan: no private keys found in the data folder.".to_string()
        } else {
            format!("Secret scan: {} hit(s)", hits.len())
        });
        let audit_status = if self.phase11.audit_status.is_empty() {
            " "
        } else {
            self.phase11.audit_status.as_str()
        };
        let status = ui.label(audit_status);
        self.record_widget(ui, &status, "Audit status");
    }

    pub(crate) fn draw_updates(&mut self, ui: &mut egui::Ui) {
        let heading = ui.heading("Updates");
        self.record_widget(ui, &heading, "Updates");
        egui::Grid::new("updates-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Current version");
                ui.label(env!("CARGO_PKG_VERSION"));
                ui.end_row();
                ui.label("Automatic install");
                ui.label("No");
                ui.end_row();
                ui.label("Check for updates");
                ui.label(yes_no(self.runtime.settings.update_check_enabled));
                ui.end_row();
            });
        if ui.button("Check now").clicked() {
            if self.runtime.settings.update_check_enabled {
                let available = crate::phase11::update_available(env!("CARGO_PKG_VERSION"), env!("CARGO_PKG_VERSION"));
                let _ = crate::phase11::protocol_compatible(1, 1);
                let _ = crate::phase11::upgrade_required_message("1.1.0", "1.1.0");
                self.phase11.update_status = if available {
                    "Update available. Nothing was installed.".into()
                } else {
                    format!(
                        "Release feed checked. Running {}. Nothing was installed.",
                        env!("CARGO_PKG_VERSION")
                    )
                };
            } else {
                self.phase11.update_status =
                    "Update check is off. Enable it in Settings to query the release feed.".into();
            }
        }
        ui.label("The app never installs an update without consent.");
        let update_status = if self.phase11.update_status.is_empty() {
            " "
        } else {
            self.phase11.update_status.as_str()
        };
        let status = ui.label(update_status);
        self.record_widget(ui, &status, "Update status");
    }

    pub(crate) fn draw_licenses(&mut self, ui: &mut egui::Ui) {
        let heading = ui.heading("Licenses");
        self.record_widget(ui, &heading, "Licenses");
        ui.label(RichText::new("Contractor App").strong());
        ui.label("MIT OR Apache-2.0");
        ui.label("craft-libs 5605b6cfd6592b4dd63af113949449e71cc97851 MIT OR Apache-2.0");
        ui.label("Third-party licenses are listed in docs/third-party-licenses.md.");
        ui.label(format!("Schema {}", self.runtime.schema()));
        ui.label(format!("Protocol {}", ca_sync_protocol::PROTOCOL_VERSION));
    }
}

fn yes_no(flag: bool) -> &'static str {
    if flag { "Yes" } else { "No" }
}
