//! Phase 3 estimating, catalog, and pricebook screens.

use eframe::egui::{self, Key, RichText};
use serde_json::{Value, json};

use crate::app::{DesktopApp, compute_column_widths, left_cell, truncate_to_width};

/// Estimating UI state.
#[derive(Default)]
pub struct EstimateUi {
    /// Selected estimate.
    pub selected: String,
    /// Catalog tab.
    pub catalog_tab: String,
    /// Filter / picker query.
    pub picker: String,
    /// Parameter value.
    pub param_value: String,
    /// Grid cursor row.
    pub row: usize,
    /// Grid cursor column.
    pub col: usize,
    /// Cell editor.
    pub editor: String,
    /// Editing flag.
    pub editing: bool,
    /// Undo stack.
    pub undo: Vec<Value>,
    /// Redo stack.
    pub redo: Vec<Value>,
    /// Clipboard TSV.
    pub clipboard: String,
    /// Save status.
    pub save_status: String,
    /// Hidden columns.
    pub hidden: Vec<String>,
    /// Import text.
    pub import_text: String,
    /// Last frame time ms for the 5,000-line sample.
    pub last_frame_ms: f32,
}

const COLUMNS: [&str; 13] = [
    "Code",
    "Description",
    "Qty",
    "Unit",
    "Waste",
    "Unit cost",
    "Extended cost",
    "Markup",
    "Unit price",
    "Extended price",
    "Cost code",
    "Taxable",
    "Option",
];

impl DesktopApp {
    pub(crate) fn draw_estimates(&mut self, ui: &mut egui::Ui) {
        let heading = ui.heading("Estimates");
        self.record_widget(ui, &heading, "Estimates");
        ui.horizontal(|ui| {
            if ui.button("New estimate").clicked() {
                let job = self.crm.selected_job.clone();
                let mut input = json!({"title": "New estimate"});
                if !job.is_empty() {
                    input["job_id"] = json!(job);
                }
                let _ = self.runtime.command("estimate.create", &input);
            }
            if ui.button("Catalog").clicked() {
                self.section = crate::app::Section::Catalog;
            }
        });
        if !self.estimate_ui.selected.is_empty() {
            self.draw_estimate_editor(ui);
            return;
        }
        let rows = self
            .runtime
            .query("estimates.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if self.estimate_ui.selected.is_empty()
            && let Some(first) = rows.first()
        {
            self.estimate_ui.selected = first["id"].as_str().unwrap_or("").to_string();
            self.draw_estimate_editor(ui);
            return;
        }
        if rows.is_empty() {
            let palette = self.palette();
            if crate::ui::theme::empty_state(
                ui,
                palette,
                "No estimates yet",
                "Create an estimate, then convert it to a job when the client is ready.",
                "+ New Estimate",
            ) {
                let _ = self
                    .runtime
                    .command("estimate.create", &json!({"title": "New estimate"}));
            }
            return;
        }
        self.draw_estimate_table(
            ui,
            &["Number", "Title", "Version", "Status", "Total"],
            &rows
                .iter()
                .map(|row| {
                    vec![
                        text(&row["estimate_number"]),
                        text(&row["title"]),
                        row["version"].to_string(),
                        human(&text(&row["status"])),
                        money(&row["total_minor"]),
                    ]
                })
                .collect::<Vec<_>>(),
            &[false, true, false, false, false],
            |app, index| {
                app.estimate_ui.selected = rows[index]["id"].as_str().unwrap_or("").into();
            },
        );
    }

    pub(crate) fn draw_catalog(&mut self, ui: &mut egui::Ui) {
        let heading = ui.heading("Catalog");
        self.record_widget(ui, &heading, "Catalog");
        ui.horizontal(|ui| {
            for tab in ["Items", "Pricebooks", "Assemblies", "Vendors", "Labor"] {
                if ui
                    .selectable_label(
                        self.estimate_ui.catalog_tab == tab
                            || (tab == "Items" && self.estimate_ui.catalog_tab.is_empty()),
                        tab,
                    )
                    .clicked()
                {
                    self.estimate_ui.catalog_tab = tab.into();
                }
            }
        });
        match self.estimate_ui.catalog_tab.as_str() {
            "Pricebooks" => self.draw_named_table(ui, "pricebooks.list", &["Name", "Version", "Currency"], |row| {
                vec![text(&row["name"]), row["version"].to_string(), text(&row["currency"])]
            }),
            "Assemblies" => self.draw_named_table(ui, "assemblies.list", &["Code", "Name", "Unit"], |row| {
                vec![text(&row["code"]), text(&row["name"]), text(&row["unit"])]
            }),
            "Vendors" => self.draw_named_table(ui, "vendors.list", &["Name", "Contact"], |row| {
                vec![text(&row["name"]), text(&row["contact_name"])]
            }),
            "Labor" => self.draw_named_table(ui, "labor_rates.list", &["Trade", "Base", "Billable"], |row| {
                vec![
                    text(&row["trade"]),
                    money(&row["base_rate_minor"]),
                    money(&row["billable_rate_minor"]),
                ]
            }),
            _ => {
                ui.horizontal(|ui| {
                    ui.label("Search");
                    ui.add_space(8.0);
                    ui.text_edit_singleline(&mut self.estimate_ui.picker);
                    if ui.button("Add item").clicked() {
                        let _ = self.runtime.command(
                            "catalog.create",
                            &json!({"sku": "SKU-NEW", "name": "New item", "item_kind": "material", "unit": "ea"}),
                        );
                    }
                });
                let rows = self
                    .runtime
                    .query("catalog.search", &json!({"q": self.estimate_ui.picker}))
                    .ok()
                    .and_then(|v| v.as_array().cloned())
                    .unwrap_or_default();
                if rows.is_empty() {
                    ui.label("No catalog items yet.");
                    return;
                }
                self.draw_estimate_table(
                    ui,
                    &["SKU", "Name", "Kind", "Unit"],
                    &rows
                        .iter()
                        .map(|row| {
                            vec![
                                text(&row["sku"]),
                                text(&row["name"]),
                                human(&text(&row["item_kind"])),
                                text(&row["unit"]),
                            ]
                        })
                        .collect::<Vec<_>>(),
                    &[false, true, false, false],
                    |_, _| {},
                );
            }
        }
    }

    fn draw_estimate_editor(&mut self, ui: &mut egui::Ui) {
        let id = self.estimate_ui.selected.clone();
        let Ok(detail) = self.runtime.query("estimates.get", &json!({"id": id})) else {
            ui.label("Estimate could not be loaded.");
            return;
        };
        let estimate = &detail["estimate"];
        let palette = self.palette();
        ui.horizontal(|ui| {
            ui.label(format!(
                "{}  {}  v{}",
                text(&estimate["estimate_number"]),
                text(&estimate["title"]),
                estimate["version"]
            ));
            ui.label(human(&text(&estimate["status"])));
            if crate::ui::theme::secondary_button(ui, palette, "Back").clicked() {
                self.estimate_ui.selected.clear();
            }
            if crate::ui::theme::primary_button(ui, palette, "Convert to Job").clicked() {
                let title = text(&estimate["title"]);
                let account = text(&estimate["account_id"]);
                let mut input = json!({"name": title});
                if !account.is_empty() {
                    input["account_id"] = json!(account);
                } else if !self.crm.selected_account.is_empty() {
                    input["account_id"] = json!(self.crm.selected_account);
                } else if let Ok(accounts) = self.runtime.query("crm.list_accounts", &json!({}))
                    && let Some(first) = accounts.as_array().and_then(|rows| rows.first())
                {
                    input["account_id"] = first["id"].clone();
                }
                if input.get("account_id").is_some() {
                    let _ = self.runtime.command("jobs.propose_create", &input);
                    let _ = self.runtime.command("estimate.convert", &json!({"id": id}));
                    self.section = crate::app::Section::Jobs;
                    self.toast = Some("Estimate converted to a job".into());
                } else {
                    self.toast = Some("Add a client before converting this estimate.".into());
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            let add_section = crate::ui::theme::secondary_button(ui, palette, "Add section");
            self.record_widget(ui, &add_section, "Add section");
            if add_section.clicked() {
                let _ = self.runtime.command(
                    "estimate.add_section",
                    &json!({"estimate_id": id, "name": "General", "code": "01"}),
                );
            }
            let add_line = crate::ui::theme::secondary_button(ui, palette, "Add line");
            self.record_widget(ui, &add_line, "Add line");
            if add_line.clicked() {
                self.push_undo(&detail);
                let _ = self.runtime.command(
                    "estimate.add_line",
                    &json!({"estimate_id": id, "description": "New line", "quantity": "1", "unit": "ea", "unit_cost_minor": 0}),
                );
                self.estimate_ui.save_status = "Saved".into();
            }
            let approve = crate::ui::theme::secondary_button(ui, palette, "Approve estimate");
            self.record_widget(ui, &approve, "Approve estimate");
            if approve.clicked() {
                let _ = self.runtime.command("estimate.approve", &json!({"id": id}));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            let insert = crate::ui::theme::ghost_button(ui, palette, "Insert assembly");
            self.record_widget(ui, &insert, "Insert assembly");
            if insert.clicked() {
                self.insert_demo_assembly(&id);
            }
            let gbb = crate::ui::theme::ghost_button(ui, palette, "Good-Better-Best");
            self.record_widget(ui, &gbb, "Good-Better-Best");
            if gbb.clicked() {
                let _ = self.runtime.command(
                    "estimate.add_option_group",
                    &json!({
                        "estimate_id": id,
                        "name": "Finish",
                        "selection_mode": "single",
                        "options": [
                            {"name": "Good", "tier": "good", "is_selected": 1},
                            {"name": "Better", "tier": "better"},
                            {"name": "Best", "tier": "best"}
                        ]
                    }),
                );
            }
            let revise = crate::ui::theme::secondary_button(ui, palette, "Create revision");
            self.record_widget(ui, &revise, "Create revision");
            if revise.clicked() {
                let _ = self.runtime.command("estimate.revise", &json!({"id": id}));
            }
            let save_template = crate::ui::theme::ghost_button(ui, palette, "Save template");
            self.record_widget(ui, &save_template, "Save template");
            if save_template.clicked() {
                let _ = self.runtime.command(
                    "estimate.save_template",
                    &json!({"estimate_id": id, "name": "Standard"}),
                );
            }
        });
        ui.horizontal(|ui| {
            ui.label("Area sq ft");
            ui.add_space(8.0);
            ui.add(egui::TextEdit::singleline(&mut self.estimate_ui.param_value).desired_width(80.0));
            if ui.button("Apply parameter").clicked() {
                let _ = self.runtime.command(
                    "estimate.set_parameter",
                    &json!({"estimate_id": id, "name": "area_sqft", "value": self.estimate_ui.param_value, "unit": "sqft"}),
                );
            }
        });
        let picker_match = if self.estimate_ui.picker.is_empty() {
            None
        } else {
            self.runtime
                .query("catalog.search", &json!({"q": self.estimate_ui.picker}))
                .ok()
                .and_then(|items| items.as_array().and_then(|rows| rows.first()).cloned())
        };
        ui.horizontal(|ui| {
            ui.label("Item picker");
            ui.add_space(8.0);
            ui.add(egui::TextEdit::singleline(&mut self.estimate_ui.picker).desired_width(160.0));
            if let Some(item) = &picker_match {
                ui.add_space(8.0);
                ui.label(text(&item["name"]));
            }
            ui.add_space(8.0);
            ui.label("Description");
            ui.add_space(8.0);
            ui.label(
                detail["lines"]
                    .as_array()
                    .and_then(|rows| rows.get(self.estimate_ui.row))
                    .map(|line| text(&line["description"]))
                    .unwrap_or_default(),
            );
        });
        if let Some(first) = picker_match
            && ui.button(format!("Use {}", text(&first["name"]))).clicked()
        {
            let _ = self.runtime.command(
                "estimate.add_line",
                &json!({
                    "estimate_id": id,
                    "catalog_item_id": first["id"],
                    "description": first["name"],
                    "unit": first["unit"],
                    "quantity": "1"
                }),
            );
        }
        self.handle_grid_keys(ui, &id, &detail);
        let lines = detail["lines"].as_array().cloned().unwrap_or_default();
        let values: Vec<Vec<String>> = lines.iter().map(line_cells).collect();
        self.draw_totals(ui, &detail);
        let started = std::time::Instant::now();
        self.draw_estimate_grid(ui, &values, &lines);
        self.estimate_ui.last_frame_ms = started.elapsed().as_secs_f32() * 1000.0;
        ui.horizontal(|ui| {
            let hide = ui.button("Hide waste");
            self.record_widget(ui, &hide, "Hide waste");
            if hide.clicked() {
                if self.estimate_ui.hidden.iter().any(|c| c == "Waste") {
                    self.estimate_ui.hidden.retain(|c| c != "Waste");
                } else {
                    self.estimate_ui.hidden.push("Waste".into());
                }
            }
            let export = ui.button("Export CSV");
            self.record_widget(ui, &export, "Export CSV");
            if export.clicked() {
                self.export_estimate(&detail);
            }
            let import = ui.button("Import lines");
            self.record_widget(ui, &import, "Import lines");
            if import.clicked() {
                let _ = self.runtime.command(
                    "estimate.import_lines",
                    &json!({"estimate_id": id, "lines": parse_csv_lines(&self.estimate_ui.import_text)}),
                );
            }
            let import_text =
                ui.add(egui::TextEdit::singleline(&mut self.estimate_ui.import_text).desired_width(160.0));
            self.record_widget(ui, &import_text, "Import text");
            let saved = ui.label(if self.estimate_ui.save_status.is_empty() {
                "Saved"
            } else {
                self.estimate_ui.save_status.as_str()
            });
            self.record_widget(ui, &saved, "Saved");
        });
        if let Some(options) = detail["option_totals"].as_array() {
            let heading = ui.label("Option totals");
            self.record_widget(ui, &heading, "Option totals");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                for option in options {
                    let response = ui.label(format!(
                        "{} {}",
                        human(&text(&option["tier"])),
                        money(&option["total_minor"])
                    ));
                    self.record_widget(ui, &response, "Option total");
                }
            });
        }
        if lines.iter().any(|l| !text(&l["takeoff_measurement_id"]).is_empty()) {
            let linked = ui.label("Linked to takeoff");
            self.record_widget(ui, &linked, "Linked to takeoff");
        }
    }

    fn draw_estimate_grid(&mut self, ui: &mut egui::Ui, values: &[Vec<String>], lines: &[Value]) {
        let headers = COLUMNS;
        let truncatable = [
            false, true, false, false, false, false, false, false, false, false, false, false, false,
        ];
        let gap = 8.0;
        let avail = ui.available_width();
        let height = (ui.available_height() - 128.0).max(160.0);
        let widths = compute_column_widths(ui, &headers, values, f32::MAX / 4.0, gap, &truncatable);
        let table_w = 32.0 + gap + widths.iter().sum::<f32>() + gap * widths.len() as f32;
        let palette = self.palette();
        ui.set_max_width(avail);
        let card = crate::ui::theme::card_frame(palette).show(ui, |ui| {
            let inner_w = ui.available_width();
            let needs_hscroll = table_w > inner_w;
            if needs_hscroll {
                // Default bars float and hide until hover; solid handles use the
                // white input fill, which disappears on the light card.
                let mut scroll = egui::style::ScrollStyle::solid();
                scroll.bar_width = 8.0;
                scroll.foreground_color = true;
                ui.spacing_mut().scroll = scroll;
            }
            let visibility = if needs_hscroll {
                egui::scroll_area::ScrollBarVisibility::AlwaysVisible
            } else {
                egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
            };
            let scroll = egui::ScrollArea::horizontal()
                .id_salt("estimate_lines_hscroll")
                .scroll_bar_visibility(visibility)
                .max_width(inner_w)
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let content_w = table_w.max(ui.available_width());
                    let content_h = ui.available_height().max(32.0);
                    let (table_rect, _) =
                        ui.allocate_exact_size(egui::vec2(content_w, content_h), egui::Sense::hover());
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(table_rect)
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                        |ui| {
                            crate::ui::theme::paint_header_band(ui, palette, 32.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.set_min_height(32.0);
                                let row_no = left_cell(ui, 32.0, RichText::new("#").strong(), false);
                                self.record_widget(ui, &row_no, "row-number");
                                for (name, width) in headers.iter().zip(widths.iter()) {
                                    let response = left_cell(ui, *width, RichText::new(*name).strong(), false);
                                    self.record_widget(ui, &response, name);
                                }
                            });
                            ui.separator();
                            let visible = ((height / 24.0).ceil() as usize).saturating_add(4);
                            let start = self.estimate_ui.row.saturating_sub(visible / 2);
                            for (offset, row) in values.iter().enumerate().skip(start).take(visible) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let indent =
                                        lines.get(offset).and_then(|l| l["indent_level"].as_i64()).unwrap_or(0);
                                    let n = left_cell(ui, 32.0, format!("{}", offset + 1), false);
                                    self.record_widget(ui, &n, &format!("row {}", offset + 1));
                                    for (col, ((name, width), value)) in
                                        headers.iter().zip(widths.iter()).zip(row.iter()).enumerate()
                                    {
                                        let shown = if col == 1 && indent > 0 {
                                            format!(
                                                "{}{}",
                                                "  ".repeat(indent as usize),
                                                truncate_to_width(ui, value, *width)
                                            )
                                        } else {
                                            truncate_to_width(ui, value, *width)
                                        };
                                        let selected = self.estimate_ui.row == offset && self.estimate_ui.col == col;
                                        let response = left_cell(ui, *width, shown.as_str(), true);
                                        if selected {
                                            response.clone().highlight();
                                        }
                                        if shown != *value && (response.hovered() || response.has_focus()) {
                                            response.clone().on_hover_text(value);
                                        }
                                        if value.starts_with("#ERR") {
                                            response.clone().on_hover_text(value);
                                        }
                                        self.record_widget(ui, &response, &format!("{name} {value}"));
                                        if response.clicked() {
                                            self.estimate_ui.row = offset;
                                            self.estimate_ui.col = col;
                                        }
                                    }
                                });
                                ui.separator();
                            }
                        },
                    );
                });
            self.record_probe_rect(ui, scroll.inner_rect, "Estimate lines scroll");
            self.record_probe_content_size(scroll.content_size);
        });
        self.record_widget(ui, &card.response, "Estimate lines card");
        if self.estimate_ui.editing {
            ui.horizontal(|ui| {
                ui.label("Edit");
                ui.text_edit_singleline(&mut self.estimate_ui.editor);
            });
        }
    }

    fn handle_grid_keys(&mut self, ui: &mut egui::Ui, estimate_id: &str, detail: &Value) {
        let ctx = ui.ctx().clone();
        let lines = detail["lines"].as_array().cloned().unwrap_or_default();
        ctx.input(|input| {
            if input.key_pressed(Key::ArrowDown) || input.key_pressed(Key::Enter) {
                self.estimate_ui.row = (self.estimate_ui.row + 1).min(lines.len().saturating_sub(1));
                self.estimate_ui.editing = false;
            }
            if input.key_pressed(Key::ArrowUp) {
                self.estimate_ui.row = self.estimate_ui.row.saturating_sub(1);
            }
            if input.key_pressed(Key::Tab) {
                if input.modifiers.shift {
                    self.estimate_ui.col = self.estimate_ui.col.saturating_sub(1);
                } else {
                    self.estimate_ui.col = (self.estimate_ui.col + 1).min(COLUMNS.len() - 1);
                }
            }
            if input.key_pressed(Key::F2) {
                self.estimate_ui.editing = true;
            }
            if input.key_pressed(Key::Escape) {
                self.estimate_ui.editing = false;
            }
            if input.key_pressed(Key::Delete) {
                self.estimate_ui.editor.clear();
            }
            if input.modifiers.command || input.modifiers.ctrl {
                if input.key_pressed(Key::C) {
                    self.estimate_ui.clipboard = lines
                        .iter()
                        .map(|l| text(&l["description"]))
                        .collect::<Vec<_>>()
                        .join("\t");
                }
                if input.key_pressed(Key::X) {
                    self.estimate_ui.clipboard = lines
                        .iter()
                        .map(|l| text(&l["description"]))
                        .collect::<Vec<_>>()
                        .join("\t");
                }
                if input.key_pressed(Key::V) && !self.estimate_ui.clipboard.is_empty() {
                    for cell in self.estimate_ui.clipboard.split(['\t', '\n']) {
                        if cell.trim().is_empty() {
                            continue;
                        }
                        let _ = self.runtime.command(
                            "estimate.add_line",
                            &json!({"estimate_id": estimate_id, "description": cell.trim(), "quantity": "1"}),
                        );
                    }
                }
                if input.key_pressed(Key::D)
                    && let Some(line) = lines.get(self.estimate_ui.row)
                {
                    let _ = self.runtime.command(
                        "estimate.add_line",
                        &json!({
                            "estimate_id": estimate_id,
                            "description": line["description"],
                            "quantity": line["quantity"],
                            "unit": line["unit"]
                        }),
                    );
                }
                if input.key_pressed(Key::Z) {
                    self.undo_edit(estimate_id);
                }
                if input.key_pressed(Key::Y) {
                    self.redo_edit(estimate_id);
                }
            }
            if self.estimate_ui.editing {
                for event in &input.events {
                    if let egui::Event::Text(text) = event
                        && self.estimate_ui.editor.is_empty()
                        && !text.is_empty()
                    {
                        self.estimate_ui.editor = text.clone();
                    }
                }
            } else {
                for event in &input.events {
                    if let egui::Event::Text(text) = event
                        && !text.is_empty()
                        && !input.modifiers.command
                    {
                        self.estimate_ui.editing = true;
                        self.estimate_ui.editor = text.clone();
                    }
                }
            }
        });
        if self.estimate_ui.editing && ctx.input(|i| i.key_pressed(Key::Enter)) {
            self.commit_cell(estimate_id, &lines);
        }
    }

    fn commit_cell(&mut self, estimate_id: &str, lines: &[Value]) {
        let Some(line) = lines.get(self.estimate_ui.row) else {
            return;
        };
        let id = line["id"].as_str().unwrap_or("");
        let mut input = json!({"estimate_id": estimate_id, "id": id});
        match self.estimate_ui.col {
            1 => input["description"] = json!(self.estimate_ui.editor.clone()),
            2 => {
                if self.estimate_ui.editor.starts_with('=') {
                    input["quantity_formula"] = json!(self.estimate_ui.editor.clone());
                } else {
                    input["quantity"] = json!(self.estimate_ui.editor.clone());
                }
            }
            3 => input["unit"] = json!(self.estimate_ui.editor.clone()),
            _ => input["description"] = json!(self.estimate_ui.editor.clone()),
        }
        if let Ok(detail) = self.runtime.query("estimates.get", &json!({"id": estimate_id})) {
            self.push_undo(&detail);
        }
        let _ = self.runtime.command("estimate.update_line", &input);
        self.estimate_ui.editing = false;
        self.estimate_ui.save_status = "Saved".into();
    }

    fn draw_totals(&mut self, ui: &mut egui::Ui, detail: &Value) {
        let totals = &detail["totals"];
        let margin = totals["margin_bp"].as_i64().unwrap_or(0) as f64 / 100.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 6.0);
            for (label, value) in [
                ("Cost", money(&totals["cost_minor"])),
                ("Price", money(&totals["price_minor"])),
                ("Overhead", money(&totals["overhead_minor"])),
                ("Contingency", money(&totals["contingency_minor"])),
                ("Tax", money(&totals["tax_minor"])),
                ("Total", money(&totals["total_minor"])),
                ("Gross profit", money(&totals["gross_profit_minor"])),
                ("Margin", format!("{margin:.2}%")),
            ] {
                let response = ui.label(format!("{label} {value}"));
                self.record_widget(ui, &response, label);
            }
        });
    }

    fn draw_named_table(
        &mut self,
        ui: &mut egui::Ui,
        query: &str,
        headers: &[&str],
        map: impl Fn(&Value) -> Vec<String>,
    ) {
        let rows = self
            .runtime
            .query(query, &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if rows.is_empty() {
            ui.label("Nothing here yet.");
            return;
        }
        let trunc = vec![true; headers.len()];
        self.draw_estimate_table(
            ui,
            headers,
            &rows.iter().map(map).collect::<Vec<_>>(),
            &trunc,
            |_, _| {},
        );
    }

    fn draw_estimate_table(
        &mut self,
        ui: &mut egui::Ui,
        headers: &[&str],
        rows: &[Vec<String>],
        truncatable: &[bool],
        mut on_click: impl FnMut(&mut Self, usize),
    ) {
        let gap = 8.0;
        let avail = ui.available_width();
        let height = ui.available_height();
        let widths = compute_column_widths(ui, headers, rows, avail, gap, truncatable);
        let palette = self.palette();
        crate::ui::theme::card_frame(palette).show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("estimate-table")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .max_height(height)
                .auto_shrink([false, true])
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
                                let response = if crate::ui::theme::is_status_column(name) {
                                    crate::ui::theme::status_cell(ui, palette, *width, value)
                                } else {
                                    let shown = truncate_to_width(ui, value, *width);
                                    let response = left_cell(ui, *width, shown.as_str(), true);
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

    fn insert_demo_assembly(&mut self, estimate_id: &str) {
        let _ = self.runtime.command(
            "catalog.create",
            &json!({"sku": "PRIMER", "name": "Primer", "item_kind": "material", "unit": "sqft"}),
        );
        let created = self.runtime.command(
            "assembly.create",
            &json!({"code": "PAINT-INT", "name": "Interior repaint per sq ft", "unit": "sqft", "parameter_schema": "{\"area_sqft\":\"sqft\"}"}),
        );
        let _ = created;
        if let Ok(rows) = self.runtime.query("assemblies.list", &json!({}))
            && let Some(assembly) = rows
                .as_array()
                .and_then(|a| a.iter().find(|r| r["code"] == "PAINT-INT"))
        {
            let assembly_id = assembly["id"].as_str().unwrap_or("").to_string();
            if let Ok(items) = self.runtime.query("catalog.search", &json!({"q": "PRIMER"}))
                && let Some(item) = items.as_array().and_then(|a| a.first())
            {
                let _ = self.runtime.command(
                    "assembly.add_component",
                    &json!({
                        "assembly_id": assembly_id,
                        "catalog_item_id": item["id"],
                        "quantity_formula": "[area_sqft]",
                        "waste_pct": "0.05"
                    }),
                );
            }
            let _ = self.runtime.command(
                "estimate.add_line",
                &json!({
                    "estimate_id": estimate_id,
                    "line_kind": "assembly",
                    "assembly_id": assembly_id,
                    "description": "Interior repaint per sq ft",
                    "quantity": "1",
                    "unit": "sqft"
                }),
            );
        }
    }

    fn export_estimate(&mut self, detail: &Value) {
        let mut csv = String::from("description,quantity,unit,unit_cost,extended_price\n");
        if let Some(lines) = detail["lines"].as_array() {
            for line in lines {
                csv.push_str(&format!(
                    "{},{},{},{},{}\n",
                    text(&line["description"]),
                    text(&line["quantity"]),
                    text(&line["unit"]),
                    money(&line["unit_cost_minor"]),
                    money(&line["extended_price_minor"])
                ));
            }
        }
        let path = self.runtime.paths.data.join("estimate.csv");
        let _ = std::fs::write(&path, csv);
        if let Ok(detail_lines) = serde_json::to_vec(detail) {
            let _ = detail_lines;
        }
        self.toast = Some("Estimate exported".into());
    }

    fn push_undo(&mut self, detail: &Value) {
        self.estimate_ui.undo.push(detail.clone());
        if self.estimate_ui.undo.len() > 100 {
            self.estimate_ui.undo.remove(0);
        }
        self.estimate_ui.redo.clear();
    }

    fn undo_edit(&mut self, estimate_id: &str) {
        if let Ok(current) = self.runtime.query("estimates.get", &json!({"id": estimate_id})) {
            self.estimate_ui.redo.push(current);
        }
        if let Some(prev) = self.estimate_ui.undo.pop() {
            self.restore_estimate_lines(estimate_id, &prev);
        }
    }

    fn redo_edit(&mut self, estimate_id: &str) {
        if let Ok(current) = self.runtime.query("estimates.get", &json!({"id": estimate_id})) {
            self.estimate_ui.undo.push(current);
        }
        if let Some(next) = self.estimate_ui.redo.pop() {
            self.restore_estimate_lines(estimate_id, &next);
        }
    }

    fn restore_estimate_lines(&mut self, estimate_id: &str, detail: &Value) {
        let wanted = detail["lines"].as_array().cloned().unwrap_or_default();
        let current = self
            .runtime
            .query("estimates.get", &json!({"id": estimate_id}))
            .ok()
            .and_then(|value| value["lines"].as_array().cloned())
            .unwrap_or_default();
        let wanted_ids: Vec<String> = wanted
            .iter()
            .filter_map(|line| line["id"].as_str().map(str::to_string))
            .collect();
        for line in &current {
            if let Some(id) = line["id"].as_str()
                && !wanted_ids.iter().any(|wanted_id| wanted_id == id)
            {
                let _ = self
                    .runtime
                    .command("estimate.delete_line", &json!({"estimate_id": estimate_id, "id": id}));
            }
        }
        for line in wanted {
            let mut input = line.clone();
            input["estimate_id"] = json!(estimate_id);
            let _ = self.runtime.command("estimate.update_line", &input);
        }
        self.estimate_ui.save_status = "Saved".into();
    }
}

fn line_cells(line: &Value) -> Vec<String> {
    vec![
        if text(&line["sku"]).is_empty() {
            human(&text(&line["line_kind"]))
        } else {
            text(&line["sku"])
        },
        text(&line["description"]),
        text(&line["quantity"]),
        text(&line["unit"]),
        text(&line["waste_pct"]),
        money(&line["unit_cost_minor"]),
        money(&line["extended_cost_minor"]),
        text(&line["markup_pct"]),
        money(&line["unit_price_minor"]),
        money(&line["extended_price_minor"]),
        text(&line["cost_code"]),
        if line["taxable"].as_i64().unwrap_or(1) != 0 {
            "Yes".into()
        } else {
            "No".into()
        },
        if text(&line["option_group_id"]).is_empty() {
            String::new()
        } else {
            "Option".into()
        },
    ]
}

fn parse_csv_lines(text: &str) -> Vec<Value> {
    text.lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|line| {
            let cols: Vec<_> = line.split(',').collect();
            json!({
                "description": cols.first().copied().unwrap_or("Line"),
                "quantity": cols.get(1).copied().unwrap_or("1"),
                "unit": cols.get(2).copied().unwrap_or("ea")
            })
        })
        .collect()
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn money(value: &Value) -> String {
    let minor = value.as_i64().unwrap_or(0);
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    format!("{sign}${}.{:02}", abs / 100, abs % 100)
}

fn human(status: &str) -> String {
    match status {
        "in_progress" => "In progress".into(),
        other => {
            let mut chars = other.replace('_', " ");
            if let Some(first) = chars.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            chars
        }
    }
}
