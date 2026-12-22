//! Phase 8 Users & Roles and Audit screens.

use eframe::egui::{self, RichText};
use serde_json::{Value, json};

use crate::app::{DesktopApp, compute_column_widths, left_cell, snap_scroll_height, truncate_to_width};

/// Phase 8 UI state.
#[derive(Default)]
pub struct Phase8Ui {
    /// Users & Roles tab.
    pub users_tab: String,
    /// Audit tab.
    pub audit_tab: String,
    /// Invite email.
    pub email: String,
    /// Invite display name.
    pub display_name: String,
    /// Selected role name.
    pub role: String,
    /// Audit user filter.
    pub filter_user: String,
    /// Audit entity filter.
    pub filter_entity: String,
    /// Selected row.
    pub selected: usize,
}

impl DesktopApp {
    pub(crate) fn seed_phase8_demo(&mut self) {
        self.seed_phase7_demo();
        let _ = self.runtime.command("phase8.ensure_defaults", &json!({}));
        if self.phase8.users_tab.is_empty() {
            self.phase8.users_tab = "users".into();
        }
        if self.phase8.audit_tab.is_empty() {
            self.phase8.audit_tab = "events".into();
        }
        if self.phase8.email.is_empty() {
            self.phase8.email = "office@example.com".into();
        }
        if self.phase8.display_name.is_empty() {
            self.phase8.display_name = "Office Manager".into();
        }
        if self.phase8.role.is_empty() {
            self.phase8.role = "Office Manager".into();
        }
    }

    pub(crate) fn draw_users_roles(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Users & Roles");
        self.record_widget(ui, &heading, "Users & Roles");
        ui.horizontal(|ui| {
            for (id, label) in [("users", "Users"), ("roles", "Roles"), ("permissions", "Permissions")] {
                let response = ui.selectable_label(self.phase8.users_tab == id, label);
                self.record_widget(ui, &response, label);
                if response.clicked() {
                    self.phase8.users_tab = id.into();
                }
            }
        });
        match self.phase8.users_tab.as_str() {
            "roles" => self.draw_roles(ui),
            "permissions" => self.draw_permissions(ui),
            _ => self.draw_users(ui),
        }
    }

    pub(crate) fn draw_audit(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Audit");
        self.record_widget(ui, &heading, "Audit");
        ui.horizontal(|ui| {
            for (id, label) in [("events", "Events"), ("changes", "Field changes")] {
                let response = ui.selectable_label(self.phase8.audit_tab == id, label);
                self.record_widget(ui, &response, label);
                if response.clicked() {
                    self.phase8.audit_tab = id.into();
                }
            }
        });
        egui::Grid::new("audit-filters")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("User");
                let user = ui.add(egui::TextEdit::singleline(&mut self.phase8.filter_user).desired_width(240.0));
                self.record_widget(ui, &user, "User");
                ui.end_row();
                ui.label("Entity");
                let entity = ui.add(egui::TextEdit::singleline(&mut self.phase8.filter_entity).desired_width(240.0));
                self.record_widget(ui, &entity, "Entity");
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let export = ui.button("Export CSV");
            self.record_widget(ui, &export, "Export CSV");
            if export.clicked() {
                match self.export_audit_csv() {
                    Ok(path) => self.toast = Some(format!("Exported {path}")),
                    Err(err) => self.error_details = Some(err),
                }
            }
        });
        if self.phase8.audit_tab == "changes" {
            let rows_v = rows(self.runtime.query("audit.change_log", &json!({})));
            let table: Vec<Vec<String>> = rows_v
                .iter()
                .filter(|row| self.audit_match(row))
                .map(|row| {
                    vec![
                        text(&row["table_name"]),
                        text(&row["column_name"]),
                        format!("{} -> {}", text(&row["old_value"]), text(&row["new_value"])),
                        text(&row["changed_at"]),
                    ]
                })
                .collect();
            ui.label(count_label(table.len(), "change", "changes"));
            self.draw_phase8_table(
                ui,
                &["Entity", "Field", "Old -> New", "When"],
                &table,
                &[false, false, true, false],
            );
            selected_row(ui, table.len(), self.phase8.selected);
        } else {
            let rows_v = rows(self.runtime.query("audit.list", &json!({})));
            let table: Vec<Vec<String>> = rows_v
                .iter()
                .filter(|row| self.audit_match(row))
                .map(|row| {
                    vec![
                        human(&text(&row["event_kind"])),
                        text(&row["subject_table"]),
                        text(&row["created_at"]),
                    ]
                })
                .collect();
            ui.label(count_label(table.len(), "event", "events"));
            self.draw_phase8_table(ui, &["Event", "Entity", "When"], &table, &[false, false, false]);
            selected_row(ui, table.len(), self.phase8.selected);
        }
    }

    fn export_audit_csv(&mut self) -> Result<String, String> {
        let dest = self.runtime.paths.data.join("audit-export.csv");
        let mut body = String::from("kind,entity,when\n");
        if self.phase8.audit_tab == "changes" {
            body = String::from("entity,field,old_new,when\n");
            let rows_v = rows(self.runtime.query("audit.change_log", &json!({})));
            for row in rows_v.iter().filter(|row| self.audit_match(row)) {
                body.push_str(&format!(
                    "{},{},{} -> {},{}\n",
                    text(&row["table_name"]),
                    text(&row["column_name"]),
                    text(&row["old_value"]),
                    text(&row["new_value"]),
                    text(&row["changed_at"])
                ));
            }
        } else {
            let rows_v = rows(self.runtime.query("audit.list", &json!({})));
            for row in rows_v.iter().filter(|row| self.audit_match(row)) {
                body.push_str(&format!(
                    "{},{},{}\n",
                    human(&text(&row["event_kind"])),
                    text(&row["subject_table"]),
                    text(&row["created_at"])
                ));
            }
        }
        std::fs::write(&dest, body).map_err(|e| e.to_string())?;
        let _ = self.runtime.command("audit.export_csv", &json!({}));
        Ok(dest.display().to_string())
    }

    fn draw_users(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("user-invite")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Email");
                let email = ui.add(egui::TextEdit::singleline(&mut self.phase8.email).desired_width(280.0));
                self.record_widget(ui, &email, "Email");
                ui.end_row();
                ui.label("Display name");
                let name = ui.add(egui::TextEdit::singleline(&mut self.phase8.display_name).desired_width(280.0));
                self.record_widget(ui, &name, "Display name");
                ui.end_row();
                ui.label("Role");
                let role = ui.add(egui::TextEdit::singleline(&mut self.phase8.role).desired_width(280.0));
                self.record_widget(ui, &role, "Role");
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let invite = ui.button("Invite user");
            self.record_widget(ui, &invite, "Invite user");
            if invite.clicked() {
                let _ = self.runtime.command(
                    "user.invite",
                    &json!({"email": self.phase8.email, "display_name": self.phase8.display_name, "role": self.phase8.role}),
                );
            }
        });
        let users = rows(self.runtime.query("user.list", &json!({})));
        ui.label(count_label(users.len(), "user", "users"));
        let table: Vec<Vec<String>> = users
            .iter()
            .map(|row| {
                vec![
                    text(&row["display_name"]),
                    text(&row["email"]),
                    text(&row["role"]),
                    yes_no(&row["is_active"]),
                    yes_no(&row["mfa_enabled"]),
                ]
            })
            .collect();
        self.draw_phase8_table(
            ui,
            &["Name", "Email", "Role", "Active", "MFA"],
            &table,
            &[false, false, false, false, false],
        );
        selected_row(ui, users.len(), self.phase8.selected);
    }

    fn draw_roles(&mut self, ui: &mut egui::Ui) {
        let roles = rows(self.runtime.query("role.list", &json!({})));
        ui.label(count_label(roles.len(), "role", "roles"));
        let table: Vec<Vec<String>> = roles
            .iter()
            .map(|row| vec![text(&row["name"]), yes_no(&row["is_system"])])
            .collect();
        self.draw_phase8_table(ui, &["Role", "System"], &table, &[false, false]);
    }

    fn draw_permissions(&mut self, ui: &mut egui::Ui) {
        let perms = rows(self.runtime.query("role.permissions", &json!({})));
        ui.label(count_label(perms.len(), "permission", "permissions"));
        let table: Vec<Vec<String>> = perms
            .iter()
            .map(|row| vec![text(&row["role_name"]), text(&row["permission_key"])])
            .collect();
        self.draw_phase8_table(ui, &["Role", "Permission"], &table, &[false, true]);
    }

    fn audit_match(&self, row: &Value) -> bool {
        let user_ok = self.phase8.filter_user.is_empty()
            || text(&row["actor_id"]).contains(&self.phase8.filter_user)
            || text(&row["event_kind"]).contains(&self.phase8.filter_user);
        let entity_ok = self.phase8.filter_entity.is_empty()
            || text(&row["subject_table"]).contains(&self.phase8.filter_entity)
            || text(&row["table_name"]).contains(&self.phase8.filter_entity);
        user_ok && entity_ok
    }

    fn draw_phase8_table(&mut self, ui: &mut egui::Ui, headers: &[&str], rows: &[Vec<String>], truncatable: &[bool]) {
        let gap = 8.0;
        let avail = ui.available_width();
        let widths = compute_column_widths(ui, headers, rows, avail, gap, truncatable);
        let footer_h = 56.0;
        let height = snap_scroll_height((ui.available_height() - footer_h).max(72.0), 28.0);
        egui::ScrollArea::both()
            .id_salt(format!("phase8-{}", headers.join("-")))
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
                                self.phase8.selected = index;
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
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn yes_no(value: &Value) -> String {
    match value {
        Value::Bool(true) => "Yes".into(),
        Value::Bool(false) => "No".into(),
        Value::Number(n) if n.as_i64() == Some(1) => "Yes".into(),
        Value::Number(_) => "No".into(),
        other => text(other),
    }
}

fn human(status: &str) -> String {
    match status {
        "failed_login" => "Failed login".into(),
        other => {
            let mut chars = other.replace('_', " ");
            if let Some(first) = chars.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            chars
        }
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
