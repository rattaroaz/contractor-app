//! Phase 3 plan takeoff viewer and measurement tools.

use eframe::egui::{self, Color32, ColorImage, Pos2, RichText, Sense, Stroke, TextureHandle, Vec2};
use serde_json::{Value, json};

use crate::app::{DesktopApp, compute_column_widths, left_cell, truncate_to_width};

/// Takeoff UI state.
#[derive(Default)]
pub struct TakeoffUi {
    /// Selected document.
    pub document: String,
    /// Selected sheet.
    pub sheet: String,
    /// Active tool.
    pub tool: String,
    /// Zoom.
    pub zoom: f32,
    /// Pan.
    pub pan: Vec2,
    /// Draft points.
    pub draft: Vec<(f64, f64)>,
    /// Known length text.
    pub known_length: String,
    /// DPI.
    pub dpi: f32,
    /// Snap toggle.
    pub snap: bool,
    /// Hidden layers.
    pub hidden_layers: Vec<String>,
    /// Status / warning.
    pub warning: String,
    /// Cached raster size.
    pub raster: Option<(u32, u32)>,
    /// Raster pixels for the current PDF sheet.
    pub raster_rgba: Vec<u8>,
    /// Cached plan texture.
    pub texture: Option<TextureHandle>,
    /// Loaded CAD drawing for DXF/DWG.
    pub drawing: Option<ca_doc_engine::DrawingModel>,
    /// Source format of the open plan.
    pub format: String,
}

impl DesktopApp {
    pub(crate) fn draw_takeoff(&mut self, ui: &mut egui::Ui) {
        let heading = ui.heading("Takeoff");
        self.record_widget(ui, &heading, "Takeoff");
        if self.takeoff_ui.zoom == 0.0 {
            self.takeoff_ui.zoom = 1.0;
        }
        if self.takeoff_ui.dpi == 0.0 {
            self.takeoff_ui.dpi = 72.0;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            if ui.button("Open sample PDF").clicked() {
                self.open_sample_plan("pdf");
            }
            if ui.button("Open sample DXF").clicked() {
                self.open_sample_plan("dxf");
            }
            if ui.button("Open sample DWG").clicked() {
                self.open_sample_plan("dwg");
            }
            for tool in ["Pan", "Calibrate", "Linear", "Area", "Count", "Perimeter"] {
                if ui.selectable_label(self.takeoff_ui.tool == tool, tool).clicked() {
                    self.takeoff_ui.tool = tool.into();
                    self.takeoff_ui.draft.clear();
                }
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label("DPI");
                ui.add(egui::DragValue::new(&mut self.takeoff_ui.dpi).range(36.0..=300.0));
            });
            ui.checkbox(&mut self.takeoff_ui.snap, "Snap");
            if ui.button("Toggle WALLS").clicked() {
                if self.takeoff_ui.hidden_layers.iter().any(|l| l == "WALLS") {
                    self.takeoff_ui.hidden_layers.retain(|l| l != "WALLS");
                } else {
                    self.takeoff_ui.hidden_layers.push("WALLS".into());
                }
            }
        });
        if !self.takeoff_ui.hidden_layers.is_empty() {
            ui.label(format!("Hidden layers: {}", self.takeoff_ui.hidden_layers.join(", ")));
        }
        if let Some((w, h)) = self.takeoff_ui.raster {
            ui.label(format!("Raster {w}×{h}"));
        }
        if !self.takeoff_ui.warning.is_empty() {
            ui.label(&self.takeoff_ui.warning);
        }
        let docs = self
            .runtime
            .query("takeoff.list_documents", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if self.takeoff_ui.document.is_empty()
            && let Some(doc) = docs.first()
        {
            self.takeoff_ui.document = text(&doc["id"]);
        }
        if docs.is_empty() {
            ui.label("No plans yet. Open a sample PDF or DXF to start.");
        } else {
            self.draw_takeoff_table(
                ui,
                &["File", "Format", "Pages"],
                &docs
                    .iter()
                    .map(|row| {
                        vec![
                            text(&row["file_name"]),
                            text(&row["source_format"]).to_uppercase(),
                            row["page_count"].to_string(),
                        ]
                    })
                    .collect::<Vec<_>>(),
                |app, index| {
                    app.takeoff_ui.document = docs[index]["id"].as_str().unwrap_or("").into();
                },
            );
        }
        if !self.takeoff_ui.document.is_empty() {
            let sheets = self
                .runtime
                .query(
                    "takeoff.list_sheets",
                    &json!({"plan_document_id": self.takeoff_ui.document}),
                )
                .ok()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            if self.takeoff_ui.sheet.is_empty()
                && let Some(sheet) = sheets.first()
            {
                self.takeoff_ui.sheet = text(&sheet["id"]);
            }
            ui.horizontal(|ui| {
                for sheet in &sheets {
                    let name = text(&sheet["name"]);
                    if ui
                        .selectable_label(self.takeoff_ui.sheet == text(&sheet["id"]), name)
                        .clicked()
                    {
                        self.takeoff_ui.sheet = text(&sheet["id"]);
                    }
                }
            });
        }
        self.draw_viewer(ui);
        self.draw_measurement_panel(ui);
        ui.horizontal(|ui| {
            ui.label("Known length");
            ui.text_edit_singleline(&mut self.takeoff_ui.known_length);
            if ui.button("Finish measurement").clicked() {
                self.finish_measurement();
            }
            if ui.button("Export summary").clicked() {
                self.export_takeoff();
            }
        });
    }

    fn open_sample_plan(&mut self, format: &str) {
        let (name, pages, unit) = match format {
            "pdf" => ("sample-plan.pdf", 1, None),
            "dwg" => ("sample-plan.dwg", 1, Some("ft")),
            _ => ("sample-plan.dxf", 1, Some("ft")),
        };
        let _ = self.runtime.command(
            "takeoff.add_document",
            &json!({
                "source_format": format,
                "page_count": pages,
                "file_name": name,
                "drawing_unit": unit,
                "job_id": self.crm.selected_job
            }),
        );
        if let Ok(docs) = self.runtime.query("takeoff.list_documents", &json!({}))
            && let Some(doc) = docs.as_array().and_then(|a| a.last())
        {
            self.takeoff_ui.document = text(&doc["id"]);
            if let Ok(sheets) = self.runtime.query(
                "takeoff.list_sheets",
                &json!({"plan_document_id": self.takeoff_ui.document}),
            ) && let Some(sheet) = sheets.as_array().and_then(|a| a.first())
            {
                self.takeoff_ui.sheet = text(&sheet["id"]);
            }
        }
        self.takeoff_ui.format = format.into();
        self.takeoff_ui.texture = None;
        self.takeoff_ui.drawing = None;
        self.takeoff_ui.raster = None;
        self.takeoff_ui.raster_rgba.clear();
        match format {
            "pdf" => {
                self.takeoff_ui.warning = "Calibrate the sheet before measuring.".into();
                if let Ok(pdf) = ca_doc_engine::PdfWriter::write_table_page(
                    &ca_doc_engine::CraftPdf,
                    "Sample plan",
                    &[
                        vec!["WALLS".into(), "10 ft × 8 ft room".into()],
                        vec!["Scale".into(), "1/4 in = 1 ft".into()],
                    ],
                ) && let Ok(raster) =
                    ca_doc_engine::PdfReader::rasterize_page(&ca_doc_engine::CraftPdf, &pdf, 0, self.takeoff_ui.dpi)
                {
                    self.takeoff_ui.raster = Some((raster.width, raster.height));
                    self.takeoff_ui.raster_rgba = raster.rgba;
                }
            }
            "dxf" | "dwg" => {
                let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/plans/sample.dxf");
                match std::fs::read(&fixture) {
                    Ok(dxf) => {
                        let loaded = if format == "dwg" {
                            ca_doc_engine::dxf_to_dwg(&dxf).and_then(|dwg| {
                                ca_doc_engine::CadLoader::load_dwg(&ca_doc_engine::CraftCadLoader, &dwg)
                                    .map(|(_, model)| model)
                            })
                        } else {
                            ca_doc_engine::CadLoader::load_dxf(&ca_doc_engine::CraftCadLoader, &dxf)
                        };
                        match loaded {
                            Ok(model) => {
                                self.takeoff_ui.drawing = Some(model);
                                self.takeoff_ui.warning.clear();
                            }
                            Err(err) => {
                                self.takeoff_ui.warning =
                                    format!("{err}. Export the plan to DXF or PDF and open that file.");
                            }
                        }
                    }
                    Err(err) => self.takeoff_ui.warning = format!("Could not read sample plan: {err}"),
                }
            }
            _ => {}
        }
    }

    fn draw_viewer(&mut self, ui: &mut egui::Ui) {
        let size = Vec2::new(ui.available_width(), 240.0);
        let (response, painter) = ui.allocate_painter(size, Sense::click_and_drag());
        self.record_widget(ui, &response, "Plan viewer");
        painter.rect_filled(response.rect, 0.0, Color32::from_rgb(250, 250, 250));
        painter.rect_stroke(
            response.rect,
            0.0,
            Stroke::new(1.0, Color32::from_rgb(80, 80, 80)),
            egui::StrokeKind::Inside,
        );
        if response.dragged() && (self.takeoff_ui.tool == "Pan" || self.takeoff_ui.tool.is_empty()) {
            self.takeoff_ui.pan += response.drag_delta();
        }
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let local = pos - response.rect.min - self.takeoff_ui.pan;
            let x = (local.x / self.takeoff_ui.zoom) as f64;
            let y = (local.y / self.takeoff_ui.zoom) as f64;
            self.takeoff_ui.draft.push((x, y));
        }
        ui.input(|input| {
            if input.key_pressed(egui::Key::Equals) || input.key_pressed(egui::Key::Plus) {
                self.takeoff_ui.zoom = (self.takeoff_ui.zoom * 1.1).min(8.0);
            }
            if input.key_pressed(egui::Key::Minus) {
                self.takeoff_ui.zoom = (self.takeoff_ui.zoom / 1.1).max(0.25);
            }
            if input.key_pressed(egui::Key::ArrowLeft) {
                self.takeoff_ui.pan.x += 8.0;
            }
            if input.key_pressed(egui::Key::ArrowRight) {
                self.takeoff_ui.pan.x -= 8.0;
            }
        });
        let origin = response.rect.min + self.takeoff_ui.pan;
        let dark = self.runtime.settings.theme == "dark";
        let ink = if dark {
            Color32::from_rgb(236, 236, 236)
        } else {
            Color32::from_rgb(20, 20, 20)
        };
        painter.rect_filled(
            response.rect,
            0.0,
            if dark {
                Color32::from_rgb(27, 27, 27)
            } else {
                Color32::from_rgb(250, 250, 250)
            },
        );
        if self.takeoff_ui.document.is_empty() {
            painter.text(
                response.rect.center(),
                egui::Align2::CENTER_CENTER,
                "Open a plan to measure",
                egui::FontId::proportional(16.0),
                ink,
            );
        } else if let Some((w, h)) = self.takeoff_ui.raster
            && !self.takeoff_ui.raster_rgba.is_empty()
        {
            if self.takeoff_ui.texture.is_none() {
                let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &self.takeoff_ui.raster_rgba);
                self.takeoff_ui.texture = Some(ui.ctx().load_texture("takeoff-plan", image, Default::default()));
            }
            if let Some(texture) = &self.takeoff_ui.texture {
                let size = Vec2::new(w as f32, h as f32) * self.takeoff_ui.zoom * 0.35;
                let rect = egui::Rect::from_min_size(origin, size);
                painter.image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        } else if let Some(drawing) = &self.takeoff_ui.drawing {
            let hidden = self.takeoff_ui.hidden_layers.clone();
            for entity in &drawing.entities {
                if hidden.iter().any(|layer| layer == &entity.layer) {
                    continue;
                }
                if entity.points.len() >= 2 {
                    painter.line_segment(
                        [
                            origin
                                + Vec2::new(entity.points[0].0 as f32, entity.points[0].1 as f32)
                                    * 16.0
                                    * self.takeoff_ui.zoom,
                            origin
                                + Vec2::new(entity.points[1].0 as f32, entity.points[1].1 as f32)
                                    * 16.0
                                    * self.takeoff_ui.zoom,
                        ],
                        Stroke::new(2.0, ink),
                    );
                }
            }
        }
        for window in self.takeoff_ui.draft.windows(2) {
            painter.line_segment(
                [
                    origin + Vec2::new(window[0].0 as f32, window[0].1 as f32) * self.takeoff_ui.zoom,
                    origin + Vec2::new(window[1].0 as f32, window[1].1 as f32) * self.takeoff_ui.zoom,
                ],
                Stroke::new(2.0, Color32::from_rgb(30, 90, 180)),
            );
        }
        for point in &self.takeoff_ui.draft {
            painter.circle_filled(
                origin + Vec2::new(point.0 as f32, point.1 as f32) * self.takeoff_ui.zoom,
                3.0,
                Color32::from_rgb(180, 40, 40),
            );
        }
        let _ = Pos2::ZERO;
    }

    fn finish_measurement(&mut self) {
        if self.takeoff_ui.sheet.is_empty() {
            self.takeoff_ui.warning = "Open a sheet first.".into();
            return;
        }
        if self.takeoff_ui.tool == "Calibrate" {
            if self.takeoff_ui.draft.len() < 2 {
                self.takeoff_ui.warning = "Draw a line over a known dimension.".into();
                return;
            }
            let a = self.takeoff_ui.draft[0];
            let b = self.takeoff_ui.draft[1];
            let known = self.takeoff_ui.known_length.parse::<f64>().unwrap_or(10.0);
            let _ = self.runtime.command(
                "takeoff.calibrate",
                &json!({
                    "sheet_id": self.takeoff_ui.sheet,
                    "point_a_x": a.0, "point_a_y": a.1,
                    "point_b_x": b.0, "point_b_y": b.1,
                    "known_length": known,
                    "known_unit": "ft"
                }),
            );
            self.takeoff_ui.warning = "Scale 1/4\" = 1'-0\"".into();
            self.takeoff_ui.draft.clear();
            return;
        }
        let kind = match self.takeoff_ui.tool.as_str() {
            "Area" => "area",
            "Count" => "count",
            "Perimeter" => "perimeter",
            _ => "linear",
        };
        let points: Vec<Value> = self
            .takeoff_ui
            .draft
            .iter()
            .map(|(x, y)| json!({"x": x, "y": y}))
            .collect();
        match self.runtime.command(
            "takeoff.add_measurement",
            &json!({
                "sheet_id": self.takeoff_ui.sheet,
                "kind": kind,
                "points": points,
                "label": self.takeoff_ui.tool,
                "layer": "WALLS"
            }),
        ) {
            Ok(_) => {
                self.takeoff_ui.warning.clear();
                self.takeoff_ui.draft.clear();
            }
            Err(err) => self.takeoff_ui.warning = err,
        }
    }

    fn draw_measurement_panel(&mut self, ui: &mut egui::Ui) {
        ui.label("Measurements");
        let rows = self
            .runtime
            .query("takeoff.list_measurements", &json!({"sheet_id": self.takeoff_ui.sheet}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if rows.is_empty() {
            ui.label("No measurements on this sheet.");
            return;
        }
        self.draw_takeoff_table(
            ui,
            &["Label", "Kind", "Value", "Unit", "Layer"],
            &rows
                .iter()
                .map(|row| {
                    vec![
                        text(&row["label"]),
                        human(&text(&row["kind"])),
                        text(&row["computed_value"]),
                        text(&row["unit"]),
                        text(&row["layer"]),
                    ]
                })
                .collect::<Vec<_>>(),
            |app, index| {
                if !app.estimate_ui.selected.is_empty()
                    && let Ok(detail) = app
                        .runtime
                        .query("estimates.get", &json!({"id": app.estimate_ui.selected}))
                    && let Some(line) = detail["lines"].as_array().and_then(|a| a.first())
                {
                    let _ = app.runtime.command(
                        "takeoff.bind_area",
                        &json!({
                            "measurement_id": rows[index]["id"],
                            "estimate_line_id": line["id"]
                        }),
                    );
                }
            },
        );
        if let Ok(summary) = self
            .runtime
            .query("takeoff.summary", &json!({"sheet_id": self.takeoff_ui.sheet}))
        {
            ui.label(format!("Totals by label: {}", summary["totals_by_label"]));
        }
    }

    fn draw_takeoff_table(
        &mut self,
        ui: &mut egui::Ui,
        headers: &[&str],
        rows: &[Vec<String>],
        mut on_click: impl FnMut(&mut Self, usize),
    ) {
        let trunc = vec![true; headers.len()];
        let widths = compute_column_widths(ui, headers, rows, ui.available_width(), 8.0, &trunc);
        egui::ScrollArea::horizontal()
            .id_salt("takeoff-table")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .max_height(ui.available_height().min(180.0))
            .auto_shrink([false, true])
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
                        let mut clicked = false;
                        for ((name, width), value) in headers.iter().zip(widths.iter()).zip(row.iter()) {
                            let shown = truncate_to_width(ui, value, *width);
                            let response = left_cell(ui, *width, shown.as_str(), true);
                            self.record_widget(ui, &response, &format!("{name} {value}"));
                            if response.clicked() {
                                clicked = true;
                            }
                        }
                        if clicked {
                            on_click(self, index);
                        }
                    });
                }
            });
    }

    fn export_takeoff(&mut self) {
        if let Ok(summary) = self
            .runtime
            .query("takeoff.summary", &json!({"sheet_id": self.takeoff_ui.sheet}))
        {
            let mut csv = String::from("label,kind,value,unit\n");
            if let Some(rows) = summary["measurements"].as_array() {
                for row in rows {
                    csv.push_str(&format!(
                        "{},{},{},{}\n",
                        text(&row["label"]),
                        text(&row["kind"]),
                        text(&row["computed_value"]),
                        text(&row["unit"])
                    ));
                }
            }
            let _ = std::fs::write(self.runtime.paths.data.join("takeoff.csv"), csv);
            self.toast = Some("Takeoff exported".into());
        }
    }
}

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn human(status: &str) -> String {
    let mut chars = status.replace('_', " ");
    if let Some(first) = chars.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    chars
}
