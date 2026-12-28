//! Phase 7 custom entities, workflows, automations, views, formulas, designer, plugins, and packs.

use eframe::egui::{self, Color32, RichText};
use serde_json::{Value, json};

use crate::app::{DesktopApp, compute_column_widths, left_cell, truncate_to_width};

/// Phase 7 UI state.
#[derive(Default)]
pub struct Phase7Ui {
    /// Custom entities screen tab.
    pub customize_tab: String,
    /// Automations screen tab.
    pub automations_tab: String,
    /// Saved views screen tab.
    pub views_tab: String,
    /// Formulas screen tab.
    pub formulas_tab: String,
    /// Entity api name draft.
    pub entity_api: String,
    /// Entity label draft.
    pub entity_label: String,
    /// Field api name draft.
    pub field_api: String,
    /// Field label draft.
    pub field_label: String,
    /// Field type draft.
    pub field_type: String,
    /// Selected entity id.
    pub entity_id: String,
    /// Record display name.
    pub record_name: String,
    /// Formula expression draft.
    pub formula: String,
    /// Formula sample input.
    pub sample: String,
    /// Automation name.
    pub automation_name: String,
    /// View name.
    pub view_name: String,
    /// Form name.
    pub form_name: String,
    /// Template text.
    pub template_text: String,
    /// Plugin name.
    pub plugin_name: String,
    /// Selected pack.
    pub pack_id: String,
    /// Workspace name.
    pub workspace_name: String,
    /// Nav hide Jobs.
    pub hide_jobs: bool,
    /// Selected table row.
    pub selected: usize,
    /// Designer undo stack length marker.
    pub designer_version: i64,
    /// Designer blocks as (text, x, y, w, h).
    pub designer_blocks: Vec<(String, f32, f32, f32, f32)>,
    /// Selected designer block.
    pub designer_selected: usize,
}

impl DesktopApp {
    pub(crate) fn seed_phase7_demo(&mut self) {
        self.seed_phase6_demo();
        let _ = self.runtime.command("phase7.ensure_defaults", &json!({}));
        if self.phase7.customize_tab.is_empty() {
            self.phase7.customize_tab = "entities".into();
        }
        if self.phase7.automations_tab.is_empty() {
            self.phase7.automations_tab = "rules".into();
        }
        if self.phase7.views_tab.is_empty() {
            self.phase7.views_tab = "table".into();
        }
        if self.phase7.formulas_tab.is_empty() {
            self.phase7.formulas_tab = "editor".into();
        }
        if self.phase7.entity_api.is_empty() {
            self.phase7.entity_api = "paint_rooms".into();
        }
        if self.phase7.entity_label.is_empty() {
            self.phase7.entity_label = "Paint Rooms".into();
        }
        if self.phase7.field_api.is_empty() {
            self.phase7.field_api = "wall_sqft".into();
        }
        if self.phase7.field_label.is_empty() {
            self.phase7.field_label = "Wall sq ft".into();
        }
        if self.phase7.field_type.is_empty() {
            self.phase7.field_type = "area_unit".into();
        }
        if self.phase7.formula.is_empty() {
            self.phase7.formula = "ceil((WallSqFt * Coats) / SpreadRate * (1 + WastePct))".into();
        }
        if self.phase7.sample.is_empty() {
            self.phase7.sample = "350".into();
        }
        if self.phase7.automation_name.is_empty() {
            self.phase7.automation_name = "Room created".into();
        }
        if self.phase7.view_name.is_empty() {
            self.phase7.view_name = "Rooms kanban".into();
        }
        if self.phase7.form_name.is_empty() {
            self.phase7.form_name = "Room form".into();
        }
        if self.phase7.template_text.is_empty() {
            self.phase7.template_text = "Proposal for {{client.name}}".into();
        }
        if self.phase7.plugin_name.is_empty() {
            self.phase7.plugin_name = "hello-plugin".into();
        }
        if self.phase7.pack_id.is_empty() {
            self.phase7.pack_id = "painting".into();
        }
        if self.phase7.workspace_name.is_empty() {
            self.phase7.workspace_name = "Office".into();
        }
        let entities = rows(self.runtime.query("meta.list_entities", &json!({})));
        if let Some(entity) = entities.iter().find(|row| row["api_name"] == "paint_rooms") {
            self.phase7.entity_id = text(&entity["id"]);
        }
    }

    pub(crate) fn draw_customize(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Custom entities");
        self.record_widget(ui, &heading, "Custom entities");
        self.draw_phase7_tabs(
            ui,
            "customize",
            &[("entities", "Entities"), ("fields", "Fields"), ("preview", "Preview")],
        );
        match self.phase7.customize_tab.as_str() {
            "fields" => self.draw_fields(ui),
            "preview" => self.draw_form_preview(ui),
            _ => self.draw_entities(ui),
        }
    }

    pub(crate) fn draw_records(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Records");
        self.record_widget(ui, &heading, "Records");
        let records = rows(
            self.runtime
                .query("custom.list_records", &json!({"entity_id": self.phase7.entity_id})),
        );
        ui.label(count_label(records.len(), "record", "records"));
        egui::Grid::new("record-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Display name");
                let name = ui.add(egui::TextEdit::singleline(&mut self.phase7.record_name).desired_width(240.0));
                self.record_widget(ui, &name, "Display name");
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let create = ui.button("Create record");
            self.record_widget(ui, &create, "Create record");
            if create.clicked() && !self.phase7.entity_id.is_empty() {
                let _ = self.runtime.command(
                    "custom.record_create",
                    &json!({"entity_id": self.phase7.entity_id, "display_name": self.phase7.record_name, "values": {"wall_sqft": 120, "room_name": self.phase7.record_name}}),
                );
            }
        });
        let table: Vec<Vec<String>> = records
            .iter()
            .map(|row| vec![text(&row["display_name"]), text(&row["values_json"])])
            .collect();
        self.draw_phase7_table(ui, &["Name", "Values"], &table, &[false, true]);
        selected_row(ui, records.len(), self.phase7.selected);
    }

    pub(crate) fn draw_workflows(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Workflows");
        self.record_widget(ui, &heading, "Workflows");
        let workflows = rows(self.runtime.query("workflow.list", &json!({})));
        ui.label(count_label(workflows.len(), "workflow", "workflows"));
        let table: Vec<Vec<String>> = workflows
            .iter()
            .map(|row| vec![text(&row["name"]), text(&row["state_field"]), yes_no(&row["is_active"])])
            .collect();
        self.draw_phase7_table(ui, &["Name", "State field", "Active"], &table, &[false, false, false]);
        if let Some(workflow) = workflows.first() {
            let states = rows(
                self.runtime
                    .query("workflow.states", &json!({"workflow_id": workflow["id"]})),
            );
            ui.label(count_label(states.len(), "state", "states"));
            let state_table: Vec<Vec<String>> = states
                .iter()
                .map(|row| vec![text(&row["label"]), text(&row["api_name"])])
                .collect();
            self.draw_phase7_table(ui, &["State", "API name"], &state_table, &[false, false]);
        }
    }

    pub(crate) fn draw_automations(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Automations");
        self.record_widget(ui, &heading, "Automations");
        self.draw_phase7_tabs(
            ui,
            "automations",
            &[("rules", "Rules"), ("history", "History"), ("approvals", "Approvals")],
        );
        match self.phase7.automations_tab.as_str() {
            "history" => self.draw_automation_history(ui),
            "approvals" => self.draw_approvals(ui),
            _ => self.draw_automation_list(ui),
        }
    }

    pub(crate) fn draw_forms(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Form layouts");
        self.record_widget(ui, &heading, "Form layouts");
        egui::Grid::new("form-layout")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Form name");
                let name = ui.add(egui::TextEdit::singleline(&mut self.phase7.form_name).desired_width(240.0));
                self.record_widget(ui, &name, "Form name");
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let save = ui.button("Save form");
            self.record_widget(ui, &save, "Save form");
            if save.clicked() && !self.phase7.entity_id.is_empty() {
                let _ = self.runtime.command(
                    "form.save",
                    &json!({"entity_id": self.phase7.entity_id, "name": self.phase7.form_name, "is_default": true, "layout": {"tabs": [{"name": "Main", "sections": [{"name": "Details", "fields": ["wall_sqft"]}]}]}}),
                );
            }
            let up = ui.button("Move up");
            self.record_widget(ui, &up, "Move up");
            let down = ui.button("Move down");
            self.record_widget(ui, &down, "Move down");
        });
        let forms = rows(self.runtime.query("form.list", &json!({})));
        ui.label(count_label(forms.len(), "form", "forms"));
        let table: Vec<Vec<String>> = forms
            .iter()
            .map(|row| vec![text(&row["name"]), text(&row["role_id"]), text(&row["job_type"])])
            .collect();
        self.draw_phase7_table(ui, &["Name", "Role", "Job type"], &table, &[false, false, false]);
    }

    pub(crate) fn draw_views(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Saved views");
        self.record_widget(ui, &heading, "Saved views");
        self.draw_phase7_tabs(
            ui,
            "views",
            &[
                ("table", "Table"),
                ("kanban", "Kanban"),
                ("gantt", "Gantt"),
                ("calendar", "Calendar"),
                ("pivot", "Pivot"),
            ],
        );
        ui.horizontal(|ui| {
            let save = ui.button("Save view");
            self.record_widget(ui, &save, "Save view");
            if save.clicked() && !self.phase7.entity_id.is_empty() {
                let kind = if self.phase7.views_tab.is_empty() {
                    "table"
                } else {
                    self.phase7.views_tab.as_str()
                };
                let config = match kind {
                    "kanban" => json!({"kanban_field": "status"}),
                    "gantt" => json!({"start_field": "start_date", "end_field": "end_date"}),
                    "calendar" => json!({"date_field": "start_date"}),
                    "pivot" => json!({"rows": "display_name", "columns": "status", "values": "wall_sqft", "agg": "sum"}),
                    _ => json!({"columns": ["display_name"]}),
                };
                let _ = self.runtime.command(
                    "view.save",
                    &json!({"entity_id": self.phase7.entity_id, "name": self.phase7.view_name, "view_kind": kind, "config": config}),
                );
            }
        });
        let views = rows(self.runtime.query("view.list", &json!({})));
        let table: Vec<Vec<String>> = views
            .iter()
            .map(|row| vec![text(&row["name"]), human(&text(&row["view_kind"]))])
            .collect();
        self.draw_phase7_table(ui, &["Name", "Kind"], &table, &[false, false]);
        if let Some(view) = views
            .iter()
            .find(|row| row["view_kind"] == self.phase7.views_tab)
            .or(views.first())
            && let Ok(rendered) = self.runtime.query("view.render", &json!({"id": view["id"]}))
        {
            ui.label(format!("Showing {}", human(&text(&rendered["kind"]))));
            let records = rendered["records"]
                .as_array()
                .cloned()
                .or_else(|| rendered["rows"].as_array().cloned())
                .unwrap_or_default();
            match rendered["kind"].as_str().unwrap_or("table") {
                "kanban" => {
                    ui.horizontal(|ui| {
                        for record in &records {
                            ui.group(|ui| {
                                ui.label(text(&record["display_name"]));
                                ui.label(text(&record["status"]));
                            });
                        }
                    });
                }
                "calendar" | "gantt" => {
                    for record in &records {
                        ui.label(format!(
                            "{}  {} → {}",
                            text(&record["display_name"]),
                            text(&record["start_date"]),
                            text(&record["end_date"])
                        ));
                    }
                }
                "pivot" => {
                    ui.label(format!("Pivot rows {}", records.len()));
                }
                _ => {
                    let table: Vec<Vec<String>> = records
                        .iter()
                        .map(|record| vec![text(&record["display_name"]), text(&record["status"])])
                        .collect();
                    self.draw_phase7_table(ui, &["Name", "Status"], &table, &[false, false]);
                }
            }
        }
    }

    pub(crate) fn draw_formulas(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Formulas");
        self.record_widget(ui, &heading, "Formulas");
        self.draw_phase7_tabs(
            ui,
            "formulas",
            &[
                ("editor", "Editor"),
                ("library", "Library"),
                ("rates", "Rate cards"),
                ("assembly", "Assemblies"),
            ],
        );
        match self.phase7.formulas_tab.as_str() {
            "library" => self.draw_formula_library(ui),
            "rates" => self.draw_rate_cards(ui),
            "assembly" => self.draw_parametric(ui),
            _ => self.draw_formula_editor(ui),
        }
    }

    pub(crate) fn draw_designer(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Template designer");
        self.record_widget(ui, &heading, "Template designer");
        egui::Grid::new("designer-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Block text");
                let text_edit = ui.add(egui::TextEdit::singleline(&mut self.phase7.template_text).desired_width(320.0));
                self.record_widget(ui, &text_edit, "Block text");
                ui.end_row();
            });
        ui.label("Merge fields: client.name | job.name | company.name");
        ui.horizontal(|ui| {
            let save = ui.button("Save template");
            self.record_widget(ui, &save, "Save template");
            if save.clicked() {
                let body = json!({
                    "name": "Designed proposal",
                    "kind": "proposal",
                    "page": {"size": "letter", "margins": [72, 72, 72, 72]},
                    "header": "{{company.name}}",
                    "footer": "Thank you",
                    "blocks": [{"type": "text", "text": self.phase7.template_text}]
                });
                let _ = self.runtime.command(
                    "template.design_save",
                    &json!({"name": "Designed proposal", "kind": "proposal", "body": body}),
                );
                self.phase7.designer_version += 1;
            }
            let undo = ui.button("Undo");
            self.record_widget(ui, &undo, "Undo");
            if undo.clicked() {
                self.phase7.designer_version = self.phase7.designer_version.saturating_sub(1);
            }
            let redo = ui.button("Redo");
            self.record_widget(ui, &redo, "Redo");
            let preview = ui.button("Preview client");
            self.record_widget(ui, &preview, "Preview client");
            let sub = ui.button("Preview sub");
            self.record_widget(ui, &sub, "Preview sub");
        });
        ui.horizontal(|ui| {
            if ui.button("Add block").clicked() {
                let y = 16.0 + (self.phase7.designer_blocks.len() as f32 * 32.0);
                self.phase7
                    .designer_blocks
                    .push((self.phase7.template_text.clone(), 16.0, y, 240.0, 24.0));
                self.phase7.designer_version += 1;
            }
            if ui.button("Snap selected").clicked()
                && let Some(block) = self.phase7.designer_blocks.get_mut(self.phase7.designer_selected)
            {
                block.1 = (block.1 / 8.0).round() * 8.0;
                block.2 = (block.2 / 8.0).round() * 8.0;
            }
        });
        ui.label(format!("Designer version {}", self.phase7.designer_version));
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().min(480.0), 240.0),
            egui::Sense::click_and_drag(),
        );
        ui.painter().rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, Color32::from_rgb(31, 78, 121)),
            egui::StrokeKind::Inside,
        );
        if self.phase7.designer_blocks.is_empty() && !self.phase7.template_text.is_empty() {
            self.phase7
                .designer_blocks
                .push((self.phase7.template_text.clone(), 16.0, 16.0, 240.0, 24.0));
        }
        for (index, block) in self.phase7.designer_blocks.iter().enumerate() {
            let block_rect = egui::Rect::from_min_size(
                rect.left_top() + egui::vec2(block.1, block.2),
                egui::vec2(block.3, block.4),
            );
            let stroke = if index == self.phase7.designer_selected {
                egui::Stroke::new(2.0, Color32::from_rgb(31, 78, 121))
            } else {
                egui::Stroke::new(1.0, Color32::from_rgb(120, 120, 120))
            };
            ui.painter()
                .rect_stroke(block_rect, 0.0, stroke, egui::StrokeKind::Inside);
            ui.painter().text(
                block_rect.left_top() + egui::vec2(8.0, 4.0),
                egui::Align2::LEFT_TOP,
                &block.0,
                egui::FontId::proportional(14.0),
                ui.visuals().text_color(),
            );
        }
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            for (index, block) in self.phase7.designer_blocks.iter().enumerate() {
                let block_rect = egui::Rect::from_min_size(
                    rect.left_top() + egui::vec2(block.1, block.2),
                    egui::vec2(block.3, block.4),
                );
                if block_rect.contains(pos) {
                    self.phase7.designer_selected = index;
                }
            }
        }
        if response.dragged()
            && let Some(block) = self.phase7.designer_blocks.get_mut(self.phase7.designer_selected)
        {
            block.1 = ((block.1 + response.drag_delta().x) / 8.0).round() * 8.0;
            block.2 = ((block.2 + response.drag_delta().y) / 8.0).round() * 8.0;
        }
        self.record_widget(ui, &response, "Page preview");
    }

    pub(crate) fn draw_plugins(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Plugins");
        self.record_widget(ui, &heading, "Plugins");
        egui::Grid::new("plugin-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Plugin name");
                let name = ui.add(egui::TextEdit::singleline(&mut self.phase7.plugin_name).desired_width(240.0));
                self.record_widget(ui, &name, "Plugin name");
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let install = ui.button("Install plugin");
            self.record_widget(ui, &install, "Install plugin");
            if install.clicked() {
                let manifest = json!({"name": self.phase7.plugin_name, "version": "1.0.0", "capabilities": ["read_entities"], "entry_points": ["run"]});
                let _ = self.runtime.command(
                    "plugin.install",
                    &json!({"manifest": manifest.to_string(), "source": "log installed"}),
                );
            }
        });
        let plugins = rows(self.runtime.query("plugin.list", &json!({})));
        ui.label(count_label(plugins.len(), "plugin", "plugins"));
        let table: Vec<Vec<String>> = plugins
            .iter()
            .map(|row| {
                vec![
                    text(&row["name"]),
                    text(&row["version"]),
                    if row["is_enabled"].as_i64().unwrap_or(0) == 1 {
                        "Enabled".into()
                    } else {
                        "Disabled".into()
                    },
                ]
            })
            .collect();
        self.draw_phase7_table(ui, &["Name", "Version", "Status"], &table, &[false, false, false]);
        let logs = rows(self.runtime.query("plugin.logs", &json!({})));
        ui.label(count_label(logs.len(), "log", "logs"));
    }

    pub(crate) fn draw_packs(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Trade packs");
        self.record_widget(ui, &heading, "Trade packs");
        let packs = rows(self.runtime.query("pack.list", &json!({})));
        ui.label(count_label(packs.len(), "pack", "packs"));
        ui.horizontal(|ui| {
            for pack in &packs {
                let id = text(&pack["id"]);
                if ui
                    .selectable_label(self.phase7.pack_id == id, text(&pack["name"]))
                    .clicked()
                {
                    self.phase7.pack_id = id;
                }
            }
        });
        if let Ok(preview) = self
            .runtime
            .query("pack.preview", &json!({"pack_id": self.phase7.pack_id}))
        {
            ui.label(format!(
                "{}  version {}",
                text(&preview["name"]),
                text(&preview["version"])
            ));
            if let Some(entities) = preview["entities"].as_array() {
                ui.label(count_label(entities.len(), "entity", "entities"));
            }
        }
        ui.horizontal(|ui| {
            let install = ui.button("Install pack");
            self.record_widget(ui, &install, "Install pack");
            if install.clicked() {
                let _ = self
                    .runtime
                    .command("pack.install", &json!({"pack_id": self.phase7.pack_id}));
            }
            let upgrade = ui.button("Upgrade pack");
            self.record_widget(ui, &upgrade, "Upgrade pack");
            if upgrade.clicked() {
                let _ = self.runtime.command(
                    "pack.upgrade",
                    &json!({"pack_id": self.phase7.pack_id, "confirm": true}),
                );
            }
            let uninstall = ui.button("Uninstall pack");
            self.record_widget(ui, &uninstall, "Uninstall pack");
            if uninstall.clicked() {
                let _ = self.runtime.command(
                    "pack.uninstall",
                    &json!({"pack_id": self.phase7.pack_id, "confirm": true}),
                );
            }
            let export = ui.button("Export configuration");
            self.record_widget(ui, &export, "Export configuration");
            if export.clicked() {
                let _ = self.runtime.command("pack.export", &json!({}));
            }
        });
        let installed = rows(self.runtime.query("pack.installed", &json!({})));
        let table: Vec<Vec<String>> = installed
            .iter()
            .map(|row| vec![text(&row["pack_id"]), text(&row["version"]), text(&row["installed_at"])])
            .collect();
        self.draw_phase7_table(ui, &["Pack", "Version", "Installed"], &table, &[false, false, false]);
    }

    pub(crate) fn draw_workspace(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Workspace");
        self.record_widget(ui, &heading, "Workspace");
        egui::Grid::new("workspace-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Workspace name");
                let name = ui.add(egui::TextEdit::singleline(&mut self.phase7.workspace_name).desired_width(240.0));
                self.record_widget(ui, &name, "Workspace name");
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let save = ui.button("Save workspace");
            self.record_widget(ui, &save, "Save workspace");
            if save.clicked() {
                let _ = self.runtime.command(
                    "workspace.save",
                    &json!({"name": self.phase7.workspace_name, "layout": {"panels": ["nav", "main"], "monitors": 1}}),
                );
            }
            let hide = ui.checkbox(&mut self.phase7.hide_jobs, "Hide Jobs");
            self.record_widget(ui, &hide, "Hide Jobs");
            let nav = ui.button("Save navigation");
            self.record_widget(ui, &nav, "Save navigation");
            if nav.clicked() {
                let items = if self.phase7.hide_jobs {
                    json!(["Dashboard", "Custom entities", "Trade packs"])
                } else {
                    json!(["Dashboard", "Jobs", "Custom entities", "Trade packs"])
                };
                let _ = self.runtime.command("nav.save", &json!({"items": items}));
            }
        });
        let spaces = rows(self.runtime.query("workspace.list", &json!({})));
        ui.label(count_label(spaces.len(), "workspace", "workspaces"));
        let table: Vec<Vec<String>> = spaces.iter().map(|row| vec![text(&row["name"])]).collect();
        self.draw_phase7_table(ui, &["Name"], &table, &[false]);
    }

    fn draw_entities(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("entity-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("API name");
                let api = ui.add(egui::TextEdit::singleline(&mut self.phase7.entity_api).desired_width(240.0));
                self.record_widget(ui, &api, "API name");
                ui.end_row();
                ui.label("Label");
                let label = ui.add(egui::TextEdit::singleline(&mut self.phase7.entity_label).desired_width(240.0));
                self.record_widget(ui, &label, "Label");
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let create = ui.button("Create entity");
            self.record_widget(ui, &create, "Create entity");
            if create.clicked() {
                let _ = self.runtime.command(
                    "meta.entity_create",
                    &json!({"api_name": self.phase7.entity_api, "label_singular": self.phase7.entity_label, "label_plural": format!("{}s", self.phase7.entity_label)}),
                );
            }
        });
        let entities = rows(self.runtime.query("meta.list_entities", &json!({})));
        ui.label(count_label(entities.len(), "entity", "entities"));
        let table: Vec<Vec<String>> = entities
            .iter()
            .map(|row| {
                vec![
                    text(&row["label_singular"]),
                    text(&row["api_name"]),
                    if row["is_builtin"].as_i64().unwrap_or(0) == 1 {
                        "Built-in".into()
                    } else {
                        "Custom".into()
                    },
                ]
            })
            .collect();
        self.draw_phase7_table(ui, &["Label", "API name", "Kind"], &table, &[false, false, false]);
        selected_row(ui, entities.len(), self.phase7.selected);
    }

    fn draw_fields(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("field-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Field API name");
                let api = ui.add(egui::TextEdit::singleline(&mut self.phase7.field_api).desired_width(240.0));
                self.record_widget(ui, &api, "Field API name");
                ui.end_row();
                ui.label("Field label");
                let label = ui.add(egui::TextEdit::singleline(&mut self.phase7.field_label).desired_width(240.0));
                self.record_widget(ui, &label, "Field label");
                ui.end_row();
                ui.label("Field type");
                let kind = ui.add(egui::TextEdit::singleline(&mut self.phase7.field_type).desired_width(240.0));
                self.record_widget(ui, &kind, "Field type");
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let add = ui.button("Add field");
            self.record_widget(ui, &add, "Add field");
            if add.clicked() && !self.phase7.entity_id.is_empty() {
                let _ = self.runtime.command(
                    "meta.field_create",
                    &json!({"entity_id": self.phase7.entity_id, "api_name": self.phase7.field_api, "label": self.phase7.field_label, "field_type": self.phase7.field_type}),
                );
            }
            let rollup = ui.button("Add rollup");
            self.record_widget(ui, &rollup, "Add rollup");
            if rollup.clicked() && !self.phase7.entity_id.is_empty() {
                let _ = self.runtime.command(
                    "meta.field_create",
                    &json!({"entity_id": self.phase7.entity_id, "api_name": "room_count", "label": "Room count", "field_type": "rollup", "rollup_config": {"aggregate": "count", "related_entity_id": self.phase7.entity_id, "lookup_field": "parent_id"}}),
                );
            }
        });
        let fields = rows(
            self.runtime
                .query("meta.list_fields", &json!({"entity_id": self.phase7.entity_id})),
        );
        let table: Vec<Vec<String>> = fields
            .iter()
            .map(|row| {
                vec![
                    text(&row["label"]),
                    human(&text(&row["field_type"])),
                    text(&row["api_name"]),
                ]
            })
            .collect();
        self.draw_phase7_table(ui, &["Label", "Type", "API name"], &table, &[false, false, false]);
    }

    fn draw_form_preview(&mut self, ui: &mut egui::Ui) {
        ui.label("Preview form");
        let fields = rows(
            self.runtime
                .query("meta.list_fields", &json!({"entity_id": self.phase7.entity_id})),
        );
        egui::Grid::new("preview-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                for field in fields {
                    ui.label(text(&field["label"]));
                    ui.label(" ");
                    ui.end_row();
                }
            });
    }

    fn draw_automation_list(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("automation-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Automation name");
                let name = ui.add(egui::TextEdit::singleline(&mut self.phase7.automation_name).desired_width(240.0));
                self.record_widget(ui, &name, "Automation name");
                ui.end_row();
            });
        ui.label("Condition: AND / OR groups compile to formula expressions.");
        ui.horizontal(|ui| {
            let create = ui.button("Create automation");
            self.record_widget(ui, &create, "Create automation");
            if create.clicked() {
                let _ = self.runtime.command(
                    "automation.create",
                    &json!({"name": self.phase7.automation_name, "trigger_kind": "record_created", "condition": {"op": "and", "rules": []}}),
                );
            }
            let test = ui.button("Test run");
            self.record_widget(ui, &test, "Test run");
            if test.clicked()
                && let Some(row) = rows(self.runtime.query("automation.list", &json!({}))).first()
            {
                let _ = self.runtime.command("automation.test", &json!({"id": row["id"]}));
            }
        });
        let autos = rows(self.runtime.query("automation.list", &json!({})));
        let table: Vec<Vec<String>> = autos
            .iter()
            .map(|row| vec![text(&row["name"]), human(&text(&row["trigger_kind"]))])
            .collect();
        self.draw_phase7_table(ui, &["Name", "Trigger"], &table, &[false, false]);
    }

    fn draw_automation_history(&mut self, ui: &mut egui::Ui) {
        let runs = rows(self.runtime.query("automation.runs", &json!({})));
        ui.label(count_label(runs.len(), "run", "runs"));
        let table: Vec<Vec<String>> = runs
            .iter()
            .map(|row| {
                vec![
                    human(&text(&row["status"])),
                    text(&row["trigger_event"]),
                    text(&row["last_error"]),
                    text(&row["input_json"]),
                ]
            })
            .collect();
        self.draw_phase7_table(
            ui,
            &["Status", "Trigger", "Error", "Input"],
            &table,
            &[false, false, true, true],
        );
    }

    fn draw_approvals(&mut self, ui: &mut egui::Ui) {
        let rows_v = rows(self.runtime.query("approval.list", &json!({})));
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| {
                vec![
                    text(&row["subject_table"]),
                    human(&text(&row["status"])),
                    text(&row["comment"]),
                ]
            })
            .collect();
        self.draw_phase7_table(ui, &["Subject", "Status", "Comment"], &table, &[false, false, true]);
    }

    fn draw_formula_editor(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("formula-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Expression");
                let expr = ui.add(egui::TextEdit::singleline(&mut self.phase7.formula).desired_width(420.0));
                self.record_widget(ui, &expr, "Expression");
                ui.end_row();
                ui.label("Wall sq ft");
                let sample = ui.add(egui::TextEdit::singleline(&mut self.phase7.sample).desired_width(160.0));
                self.record_widget(ui, &sample, "Wall sq ft");
                ui.end_row();
            });
        ui.label("Functions: ceil, lookup, tier, convert");
        if let Ok(result) = self.runtime.query(
            "formula.eval",
            &json!({"expression": self.phase7.formula, "vars": {"WallSqFt": self.phase7.sample.parse::<f64>().unwrap_or(350.0), "Coats": 2, "SpreadRate": 350, "WastePct": 0.1}}),
        ) {
            if result["ok"] == true {
                ui.label(format!("Result {}", text(&result["display"])));
            } else {
                let color = warning_color(self.runtime.settings.theme == "dark");
                ui.colored_label(color, format!("Error {}", text(&result["error"])));
            }
        }
        ui.horizontal(|ui| {
            let save = ui.button("Save formula");
            self.record_widget(ui, &save, "Save formula");
            if save.clicked() {
                let _ = self.runtime.command(
                    "formula.library_save",
                    &json!({"name": "Gallons", "expression": self.phase7.formula, "description": "Paint gallons"}),
                );
            }
        });
    }

    fn draw_formula_library(&mut self, ui: &mut egui::Ui) {
        let rows_v = rows(self.runtime.query("formula.library", &json!({})));
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| {
                vec![
                    text(&row["name"]),
                    text(&row["expression"]),
                    text(&row["trade_pack_source"]),
                ]
            })
            .collect();
        self.draw_phase7_table(ui, &["Name", "Expression", "Pack"], &table, &[false, true, false]);
    }

    fn draw_rate_cards(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let save = ui.button("Save rate card");
            self.record_widget(ui, &save, "Save rate card");
            if save.clicked() {
                let _ = self.runtime.command(
                    "rate_card.save",
                    &json!({"name": "Company standard", "scope_kind": "company", "version": 1, "rates": {"labor": 6500}}),
                );
            }
        });
        let cards = rows(self.runtime.query("rate_cards.list", &json!({})));
        let table: Vec<Vec<String>> = cards
            .iter()
            .map(|row| {
                vec![
                    text(&row["name"]),
                    human(&text(&row["scope_kind"])),
                    format!("{}", row["version"].as_i64().unwrap_or(1)),
                ]
            })
            .collect();
        self.draw_phase7_table(ui, &["Name", "Scope", "Version"], &table, &[false, false, false]);
    }

    fn draw_parametric(&mut self, ui: &mut egui::Ui) {
        ui.label("Parametric assembly preview");
        ui.label("Labor | Materials | Sub pay recalculate from parameters.");
        if let Ok(result) = self.runtime.query(
            "formula.eval",
            &json!({"expression": "WallSqFt * 1.5 * 1.2", "vars": {"WallSqFt": self.phase7.sample.parse::<f64>().unwrap_or(350.0)}}),
        ) {
            ui.label(format!("Sub pay {}", text(&result["display"])));
        }
    }

    fn draw_phase7_tabs(&mut self, ui: &mut egui::Ui, screen: &str, tabs: &[(&str, &str)]) {
        ui.horizontal(|ui| {
            for (id, label) in tabs {
                let active = match screen {
                    "automations" => self.phase7.automations_tab == *id,
                    "views" => self.phase7.views_tab == *id,
                    "formulas" => self.phase7.formulas_tab == *id,
                    _ => self.phase7.customize_tab == *id,
                };
                let response = ui.selectable_label(active, *label);
                self.record_widget(ui, &response, label);
                if response.clicked() {
                    match screen {
                        "automations" => self.phase7.automations_tab = (*id).into(),
                        "views" => self.phase7.views_tab = (*id).into(),
                        "formulas" => self.phase7.formulas_tab = (*id).into(),
                        _ => self.phase7.customize_tab = (*id).into(),
                    }
                }
            }
        });
    }

    fn draw_phase7_table(&mut self, ui: &mut egui::Ui, headers: &[&str], rows: &[Vec<String>], truncatable: &[bool]) {
        let gap = 8.0;
        let avail = ui.available_width();
        let widths = compute_column_widths(ui, headers, rows, avail, gap, truncatable);
        let footer_h = 56.0;
        let height = (ui.available_height() - footer_h).max(72.0);
        egui::ScrollArea::horizontal()
            .id_salt(headers.join("-"))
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
                                self.phase7.selected = index;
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
        Value::Number(n) if n.as_i64() == Some(0) => "No".into(),
        Value::String(text) if text == "1" || text.eq_ignore_ascii_case("true") => "Yes".into(),
        Value::String(text) if text == "0" || text.eq_ignore_ascii_case("false") => "No".into(),
        other => human(&text(other)),
    }
}

fn human(status: &str) -> String {
    match status {
        "pm" => "PM".into(),
        "api" => "API".into(),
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

fn warning_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(245, 166, 35)
    } else {
        Color32::from_rgb(154, 72, 0)
    }
}
