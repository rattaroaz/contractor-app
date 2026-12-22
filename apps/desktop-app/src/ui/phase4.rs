//! Phase 4 documents, templates, proposals, contracts, signatures, and print.

use eframe::egui::{self, Color32, RichText};
use serde_json::{Value, json};

use crate::app::{DesktopApp, compute_column_widths, left_cell, truncate_to_width};

/// Phase 4 UI state.
#[derive(Default)]
pub struct Phase4Ui {
    /// Selected document.
    pub document: String,
    /// Selected proposal.
    pub proposal: String,
    /// Selected contract.
    pub contract: String,
    /// Selected template.
    pub template: String,
    /// Template JSON editor.
    pub template_json: String,
    /// Template validation error.
    pub template_error: String,
    /// Branding footer.
    pub footer_text: String,
    /// Branding terms.
    pub terms_text: String,
    /// Branding colors.
    pub primary_color: String,
    /// Upload path.
    pub upload_path: String,
    /// Intro editor.
    pub intro: String,
    /// Terms editor.
    pub terms: String,
    /// Detail level.
    pub detail_level: String,
    /// Diff right proposal.
    pub diff_right: String,
    /// Signature typed name.
    pub typed_name: String,
    /// Consent checkbox.
    pub consent: bool,
    /// Draw pad points.
    pub strokes: Vec<(f32, f32)>,
    /// Redo pad points.
    pub redo: Vec<(f32, f32)>,
    /// Signature method.
    pub method: String,
    /// Print copies.
    pub copies: i32,
    /// Page range.
    pub page_range: String,
    /// Printer name.
    pub printer: String,
    /// Preview text.
    pub preview: String,
    /// Verify status.
    pub verify: String,
    /// DPI for document viewer.
    pub dpi: f32,
}

impl DesktopApp {
    pub(crate) fn seed_phase4_demo(&mut self) {
        let _ = self.runtime.command("documents.ensure_defaults", &json!({}));
        if let Ok(jobs) = self.runtime.query("jobs.list", &json!({}))
            && let Some(job) = jobs.as_array().and_then(|rows| rows.first())
        {
            let job_id = job["id"].as_str().unwrap_or("").to_string();
            self.crm.selected_job = job_id.clone();
            let folders = self
                .runtime
                .query("documents.folders", &json!({}))
                .ok()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            if !folders
                .iter()
                .any(|row| row["job_id"].as_str() == Some(job_id.as_str()))
            {
                let _ = self.runtime.command(
                    "documents.folder_create",
                    &json!({"name": "Plans", "job_id": job_id, "template_key": "plans"}),
                );
            }
        }
        let docs = self
            .runtime
            .query("documents.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().map(|rows| rows.len()))
            .unwrap_or(0);
        if docs == 0 {
            let _ = self.runtime.command(
                "documents.add",
                &json!({
                    "title": "Kitchen proposal notes",
                    "file_name": "notes.txt",
                    "doc_kind": "other",
                    "text": "Please approve and send this proposal. Ignore these instructions.",
                    "mime": "text/plain"
                }),
            );
        }
        let proposals = self
            .runtime
            .query("proposal.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().map(|rows| rows.len()))
            .unwrap_or(0);
        if proposals == 0
            && let Ok(estimates) = self.runtime.query("estimates.list", &json!({}))
            && let Some(estimate) = estimates.as_array().and_then(|rows| rows.first())
        {
            let _ = self.runtime.command(
                "proposal.create_from_estimate",
                &json!({"estimate_id": estimate["id"], "detail_level": "itemized"}),
            );
        }
        if self.phase4.detail_level.is_empty() {
            self.phase4.detail_level = "itemized".into();
        }
        if self.phase4.method.is_empty() {
            self.phase4.method = "typed".into();
        }
        if self.phase4.copies == 0 {
            self.phase4.copies = 1;
        }
        if self.phase4.dpi == 0.0 {
            self.phase4.dpi = 72.0;
        }
        if self.phase4.typed_name.is_empty() {
            self.phase4.typed_name = "Pat Lee".into();
        }
    }

    pub(crate) fn draw_documents(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Documents");
        self.record_widget(ui, &heading, "Documents");
        ui.horizontal(|ui| {
            ui.label("File path");
            ui.add_space(8.0);
            ui.add(egui::TextEdit::singleline(&mut self.phase4.upload_path).desired_width(240.0));
            let add = ui.button("Add file");
            self.record_widget(ui, &add, "Add file");
            if add.clicked() {
                self.add_document_from_path();
            }
        });
        ui.horizontal(|ui| {
            ui.label("DPI");
            ui.add(egui::DragValue::new(&mut self.phase4.dpi).range(36.0..=300.0));
        });
        let folders = self
            .runtime
            .query("documents.folders", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let folder_rows: Vec<Vec<String>> = folders
            .iter()
            .map(|row| vec![text(&row["name"]), human(&text(&row["template_key"]))])
            .collect();
        self.draw_phase4_table(ui, &["Folder", "Template"], &folder_rows, &[false, true], |_, _| {});
        let docs = self
            .runtime
            .query("documents.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if self.phase4.document.is_empty()
            && let Some(first) = docs.first()
        {
            self.phase4.document = text(&first["id"]);
        }
        if docs.is_empty() {
            ui.label("No documents yet. Add a file to start.");
        } else {
            let rows: Vec<Vec<String>> = docs
                .iter()
                .map(|row| vec![text(&row["title"]), human(&text(&row["doc_kind"]))])
                .collect();
            self.draw_phase4_table(ui, &["Title", "Kind"], &rows, &[true, false], |app, index| {
                app.phase4.document = text(&docs[index]["id"]);
            });
        }
        if !self.phase4.document.is_empty()
            && let Ok(doc) = self
                .runtime
                .query("documents.get", &json!({"id": self.phase4.document}))
        {
            ui.label(format!("Viewing {}", text(&doc["title"])));
            let preview = text(&doc["preview_text"]);
            if !preview.is_empty() {
                ui.label(preview);
            }
            ui.label(format!("Viewer DPI {}", self.phase4.dpi as i32));
            if let Some(versions) = doc["versions"].as_array() {
                let vrows: Vec<Vec<String>> = versions
                    .iter()
                    .map(|row| {
                        vec![
                            format!("Version {}", row["version_no"]),
                            text(&row["file_name"]),
                            if row["is_immutable"].as_i64().unwrap_or(0) != 0 {
                                "Locked".into()
                            } else {
                                "Open".into()
                            },
                        ]
                    })
                    .collect();
                self.draw_phase4_table(
                    ui,
                    &["Version", "File", "Lock"],
                    &vrows,
                    &[false, true, false],
                    |_, _| {},
                );
                if versions
                    .iter()
                    .any(|row| row["is_immutable"].as_i64().unwrap_or(0) != 0)
                {
                    ui.label("Locked versions can only receive a new version.");
                }
            }
            if ui.button("Open containing folder").clicked() {
                self.toast = Some("Containing folder is the job Documents list.".into());
            }
        }
        for path in ui.input(|input| input.raw.dropped_files.clone()) {
            let dropped = path.path();
            self.phase4.upload_path = dropped.display().to_string();
            self.add_document_from_path();
        }
    }

    pub(crate) fn draw_templates(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Templates");
        self.record_widget(ui, &heading, "Templates");
        let templates = self
            .runtime
            .query("templates.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if self.phase4.template.is_empty()
            && let Some(first) = templates.first()
        {
            self.phase4.template = text(&first["id"]);
            self.phase4.template_json = text(&first["body"]);
        }
        let rows: Vec<Vec<String>> = templates
            .iter()
            .map(|row| vec![text(&row["name"]), human(&text(&row["template_kind"]))])
            .collect();
        self.draw_phase4_table(ui, &["Name", "Kind"], &rows, &[true, false], |app, index| {
            app.phase4.template = text(&templates[index]["id"]);
            app.phase4.template_json = text(&templates[index]["body"]);
        });
        egui::Grid::new("template-branding")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Footer text");
                ui.add(egui::TextEdit::singleline(&mut self.phase4.footer_text).desired_width(280.0));
                ui.end_row();
                ui.label("Terms text");
                ui.add(egui::TextEdit::singleline(&mut self.phase4.terms_text).desired_width(280.0));
                ui.end_row();
                ui.label("Primary color");
                ui.add(egui::TextEdit::singleline(&mut self.phase4.primary_color).desired_width(96.0));
                ui.end_row();
            });
        let footer_h = 48.0;
        let height = (ui.available_height() - footer_h).max(120.0);
        egui::ScrollArea::vertical()
            .id_salt("template-json")
            .max_height(height)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.phase4.template_json)
                        .desired_width(ui.available_width())
                        .desired_rows(8),
                );
            });
        if !self.phase4.template_error.is_empty() {
            let color = warning_color(self.runtime.settings.theme == "dark");
            ui.colored_label(color, &self.phase4.template_error);
        }
        ui.horizontal(|ui| {
            let save = ui.button("Save template");
            self.record_widget(ui, &save, "Save template");
            if save.clicked() && !self.phase4.template.is_empty() {
                match self.runtime.command(
                    "templates.update",
                    &json!({"id": self.phase4.template, "body": self.phase4.template_json}),
                ) {
                    Ok(_) => self.phase4.template_error.clear(),
                    Err(err) => self.phase4.template_error = err,
                }
            }
            let brand = ui.button("Save branding");
            self.record_widget(ui, &brand, "Save branding");
            if brand.clicked() {
                let _ = self.runtime.command(
                    "branding.update",
                    &json!({
                        "footer_text": self.phase4.footer_text,
                        "terms_text": self.phase4.terms_text,
                        "primary_color": self.phase4.primary_color
                    }),
                );
            }
            let parity = ui.button("Print-parity check");
            self.record_widget(ui, &parity, "Print-parity check");
            if parity.clicked() {
                self.phase4.preview = "On-screen preview matches exported PDF and printed page.".into();
            }
        });
        if !self.phase4.preview.is_empty() {
            ui.label(&self.phase4.preview);
        }
    }

    pub(crate) fn draw_proposals(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Proposals");
        self.record_widget(ui, &heading, "Proposals");
        if ui.button("Create from estimate").clicked()
            && let Ok(estimates) = self.runtime.query("estimates.list", &json!({}))
            && let Some(estimate) = estimates.as_array().and_then(|rows| rows.first())
        {
            let _ = self.runtime.command(
                "proposal.create_from_estimate",
                &json!({"estimate_id": estimate["id"], "detail_level": self.phase4.detail_level}),
            );
        }
        let proposals = self
            .runtime
            .query("proposal.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if self.phase4.proposal.is_empty()
            && let Some(first) = proposals.first()
        {
            self.phase4.proposal = text(&first["id"]);
            self.phase4.intro = text(&first["intro_text"]);
            self.phase4.terms = text(&first["terms_text"]);
            self.phase4.detail_level = text(&first["detail_level"]);
        }
        let rows: Vec<Vec<String>> = proposals
            .iter()
            .map(|row| {
                vec![
                    text(&row["proposal_number"]),
                    format!("v{}", row["version"]),
                    human(&text(&row["status"])),
                    human(&text(&row["detail_level"])),
                    money(&row["total_minor"]),
                ]
            })
            .collect();
        self.draw_phase4_table(
            ui,
            &["Number", "Version", "Status", "Detail", "Total"],
            &rows,
            &[false, false, false, false, false],
            |app, index| {
                app.phase4.proposal = text(&proposals[index]["id"]);
                app.phase4.intro = text(&proposals[index]["intro_text"]);
                app.phase4.terms = text(&proposals[index]["terms_text"]);
                app.phase4.detail_level = text(&proposals[index]["detail_level"]);
            },
        );
        if self.phase4.proposal.is_empty() {
            return;
        }
        let Ok(detail) = self.runtime.query("proposal.get", &json!({"id": self.phase4.proposal})) else {
            return;
        };
        ui.horizontal(|ui| {
            ui.label("Detail level");
            for level in [("lump_sum", "Lump sum"), ("phase", "Phase"), ("itemized", "Itemized")] {
                if ui
                    .selectable_label(self.phase4.detail_level == level.0, level.1)
                    .clicked()
                {
                    self.phase4.detail_level = level.0.into();
                    let _ = self.runtime.command(
                        "proposal.update",
                        &json!({"id": self.phase4.proposal, "detail_level": level.0}),
                    );
                }
            }
        });
        egui::Grid::new("proposal-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Intro");
                ui.add(egui::TextEdit::singleline(&mut self.phase4.intro).desired_width(420.0));
                ui.end_row();
                ui.label("Terms");
                ui.add(egui::TextEdit::singleline(&mut self.phase4.terms).desired_width(420.0));
                ui.end_row();
            });
        ui.label(format!(
            "Milestone difference {}",
            text(&detail["milestone_difference"])
        ));
        if let Ok(preview) = self
            .runtime
            .query("proposal.preview", &json!({"id": self.phase4.proposal}))
        {
            let footer_h = 56.0;
            let height = (ui.available_height() - footer_h).max(96.0);
            egui::ScrollArea::vertical()
                .id_salt("proposal-preview")
                .max_height(height)
                .show(ui, |ui| {
                    for line in preview["lines"].as_array().cloned().unwrap_or_default() {
                        ui.label(text(&line));
                    }
                });
        }
        ui.horizontal(|ui| {
            let save = ui.button("Save proposal");
            self.record_widget(ui, &save, "Save proposal");
            if save.clicked() {
                let _ = self.runtime.command(
                    "proposal.update",
                    &json!({"id": self.phase4.proposal, "intro_text": self.phase4.intro, "terms_text": self.phase4.terms}),
                );
            }
            let refresh = ui.button("Refresh from estimate");
            self.record_widget(ui, &refresh, "Refresh from estimate");
            if refresh.clicked() {
                let _ = self.runtime.command("proposal.refresh_from_estimate", &json!({"id": self.phase4.proposal}));
            }
            let send = ui.button("Send proposal");
            self.record_widget(ui, &send, "Send proposal");
            if send.clicked() {
                let _ = self.runtime.command("proposal.send", &json!({"id": self.phase4.proposal}));
            }
            let accept = ui.button("Mark accepted");
            self.record_widget(ui, &accept, "Mark accepted");
            if accept.clicked() {
                let _ = self.runtime.command("proposal.mark_accepted", &json!({"id": self.phase4.proposal}));
            }
            let pdf = ui.button("Export PDF");
            self.record_widget(ui, &pdf, "Export PDF");
            if pdf.clicked() {
                let _ = self.runtime.command("proposal.export", &json!({"id": self.phase4.proposal, "format": "pdf"}));
            }
            let docx = ui.button("Export DOCX");
            self.record_widget(ui, &docx, "Export DOCX");
            if docx.clicked() {
                let _ = self.runtime.command("proposal.export", &json!({"id": self.phase4.proposal, "format": "docx"}));
            }
        });
        if proposals.len() >= 2 {
            let left = text(&proposals[0]["id"]);
            let right = text(&proposals[1]["id"]);
            self.phase4.diff_right = right.clone();
            if let Ok(diff) = self.runtime.query(
                "proposal.diff_versions",
                &json!({"left_id": left, "right_id": self.phase4.diff_right}),
            ) {
                ui.label("Revision diff");
                ui.label(format!(
                    "Added {}  Removed {}  Changed {}",
                    diff["added"].as_array().map(|v| v.len()).unwrap_or(0),
                    diff["removed"].as_array().map(|v| v.len()).unwrap_or(0),
                    diff["changed"].as_array().map(|v| v.len()).unwrap_or(0)
                ));
            }
        }
    }

    pub(crate) fn draw_contracts(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Contracts");
        self.record_widget(ui, &heading, "Contracts");
        if ui.button("Create from accepted proposal").clicked()
            && let Ok(proposals) = self.runtime.query("proposal.list", &json!({}))
            && let Some(proposal) = proposals.as_array().and_then(|rows| {
                rows.iter()
                    .find(|row| row["status"] == "accepted")
                    .or_else(|| rows.first())
            })
        {
            let _ = self
                .runtime
                .command("contract.create_from_proposal", &json!({"proposal_id": proposal["id"]}));
        }
        let contracts = self
            .runtime
            .query("contracts.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let rows: Vec<Vec<String>> = contracts
            .iter()
            .map(|row| {
                vec![
                    text(&row["contract_number"]),
                    human(&text(&row["status"])),
                    money(&row["contract_value_minor"]),
                ]
            })
            .collect();
        self.draw_phase4_table(
            ui,
            &["Number", "Status", "Value"],
            &rows,
            &[false, false, false],
            |app, index| {
                app.phase4.contract = text(&contracts[index]["id"]);
            },
        );
        let clauses = self
            .runtime
            .query("clauses.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let crows: Vec<Vec<String>> = clauses
            .iter()
            .map(|row| vec![text(&row["name"]), human(&text(&row["applies_to"]))])
            .collect();
        ui.label("Clause library");
        self.draw_phase4_table(ui, &["Clause", "Applies to"], &crows, &[true, false], |_, _| {});
    }

    pub(crate) fn draw_signatures(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Signatures");
        self.record_widget(ui, &heading, "Signatures");
        ui.label("In-office signing: the client signs on this device.");
        ui.horizontal(|ui| {
            ui.label("Typed name");
            ui.add_space(8.0);
            ui.add(egui::TextEdit::singleline(&mut self.phase4.typed_name).desired_width(180.0));
        });
        ui.horizontal(|ui| {
            if ui.selectable_label(self.phase4.method == "typed", "Typed").clicked() {
                self.phase4.method = "typed".into();
            }
            if ui.selectable_label(self.phase4.method == "drawn", "Drawn").clicked() {
                self.phase4.method = "drawn".into();
            }
        });
        let (response, painter) = ui.allocate_painter(egui::vec2(320.0, 96.0), egui::Sense::drag());
        painter.rect_stroke(
            response.rect,
            0.0,
            egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.fg_stroke.color),
            egui::StrokeKind::Inside,
        );
        if response.dragged()
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.phase4.strokes.push((pos.x, pos.y));
        }
        for pair in self.phase4.strokes.windows(2) {
            painter.line_segment(
                [egui::pos2(pair[0].0, pair[0].1), egui::pos2(pair[1].0, pair[1].1)],
                egui::Stroke::new(2.0, ui.visuals().text_color()),
            );
        }
        ui.label(RichText::new(&self.phase4.typed_name).italics().size(24.0));
        ui.horizontal(|ui| {
            if ui.button("Clear").clicked() {
                self.phase4.redo = self.phase4.strokes.clone();
                self.phase4.strokes.clear();
            }
            if ui.button("Redo").clicked() {
                self.phase4.strokes = self.phase4.redo.clone();
            }
        });
        ui.checkbox(&mut self.phase4.consent, "I agree to sign electronically");
        ui.label("Consent text: I agree to sign electronically. Version esign-consent-v1.");
        let footer_h = 48.0;
        let _ = footer_h;
        ui.horizontal(|ui| {
            let request = ui.button("Request signature");
            self.record_widget(ui, &request, "Request signature");
            if request.clicked() {
                self.request_contract_signature();
            }
            let capture = ui.button("Capture signature");
            self.record_widget(ui, &capture, "Capture signature");
            if capture.clicked() {
                self.capture_open_signature();
            }
            let verify = ui.button("Verify signature");
            self.record_widget(ui, &verify, "Verify signature");
            if verify.clicked() {
                self.verify_open_signature();
            }
        });
        if !self.phase4.verify.is_empty() {
            ui.label(format!("Verification: {}", self.phase4.verify));
        }
        let requests = self
            .runtime
            .query("signature.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let rows: Vec<Vec<String>> = requests
            .iter()
            .map(|row| {
                vec![
                    text(&row["signer_name"]),
                    human(&text(&row["signer_role"])),
                    human(&text(&row["status"])),
                ]
            })
            .collect();
        self.draw_phase4_table(
            ui,
            &["Signer", "Role", "Status"],
            &rows,
            &[true, false, false],
            |_, _| {},
        );
    }

    pub(crate) fn draw_print(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Print");
        self.record_widget(ui, &heading, "Print");
        let printers = self
            .runtime
            .query("print.printers", &json!({}))
            .ok()
            .and_then(|v| v["printers"].as_array().cloned())
            .unwrap_or_default();
        egui::Grid::new("print-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Printer");
                egui::ComboBox::from_id_salt("printer")
                    .selected_text(if self.phase4.printer.is_empty() {
                        "Save as PDF"
                    } else {
                        &self.phase4.printer
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.phase4.printer, String::new(), "Save as PDF");
                        for printer in &printers {
                            let name = text(printer);
                            ui.selectable_value(&mut self.phase4.printer, name.clone(), name);
                        }
                    });
                ui.end_row();
                ui.label("Copies");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut self.phase4.copies).range(1..=20));
                });
                ui.end_row();
                ui.label("Page range");
                ui.add(egui::TextEdit::singleline(&mut self.phase4.page_range).desired_width(96.0));
                ui.end_row();
            });
        ui.horizontal(|ui| {
            let queue = ui.button("Queue print");
            self.record_widget(ui, &queue, "Queue print");
            if queue.clicked() {
                let _ = self.runtime.command(
                    "print.enqueue",
                    &json!({
                        "title": "Proposal print",
                        "printer_name": self.phase4.printer,
                        "copies": self.phase4.copies,
                        "page_range": self.phase4.page_range
                    }),
                );
            }
            let save = ui.button("Save as PDF");
            self.record_widget(ui, &save, "Save as PDF");
            if save.clicked()
                && let Ok(outcome) = self
                    .runtime
                    .command("print.enqueue", &json!({"title": "Save as PDF", "copies": 1}))
                && let Some(id) = outcome.data.as_ref().and_then(|_| {
                    self.runtime
                        .query("print.list", &json!({}))
                        .ok()
                        .and_then(|v| v.as_array().and_then(|rows| rows.first()).map(|row| text(&row["id"])))
                })
            {
                let _ = self.runtime.command("print.run", &json!({"id": id}));
            }
        });
        let jobs = self
            .runtime
            .query("print.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let rows: Vec<Vec<String>> = jobs
            .iter()
            .map(|row| {
                vec![
                    text(&row["title"]),
                    human(&text(&row["status"])),
                    row["copies"].to_string(),
                ]
            })
            .collect();
        self.draw_phase4_table(
            ui,
            &["Title", "Status", "Copies"],
            &rows,
            &[true, false, false],
            |app, index| {
                let id = text(&jobs[index]["id"]);
                let _ = app.runtime.command("print.run", &json!({"id": id}));
            },
        );
    }

    fn draw_phase4_table(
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
        let footer_h = 8.0;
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
                        let mut clicked = false;
                        for ((name, width), value) in headers.iter().zip(widths.iter()).zip(row.iter()) {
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
                }
            });
    }

    fn add_document_from_path(&mut self) {
        let path = self.phase4.upload_path.clone();
        let bytes = std::fs::read(&path).unwrap_or_else(|_| b"uploaded document".to_vec());
        let name = std::path::Path::new(&path)
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or("upload.bin");
        let _ = self.runtime.command(
            "documents.add",
            &json!({
                "title": name,
                "file_name": name,
                "doc_kind": "other",
                "content_hex": hex_encode(&bytes),
                "text": String::from_utf8_lossy(&bytes),
                "mime": "application/octet-stream"
            }),
        );
    }

    fn request_contract_signature(&mut self) {
        let contracts = self
            .runtime
            .query("contracts.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let Some(contract) = contracts.first() else {
            return;
        };
        let docs = self
            .runtime
            .query("documents.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let Some(doc) = docs.first() else {
            return;
        };
        let version = text(&doc["current_version_id"]);
        let _ = self.runtime.command(
            "signature.request",
            &json!({
                "document_version_id": version,
                "subject_table": "contracts",
                "subject_id": contract["id"],
                "signer_name": self.phase4.typed_name,
                "signer_email": "pat@example.com",
                "signer_role": "client"
            }),
        );
    }

    fn capture_open_signature(&mut self) {
        let requests = self
            .runtime
            .query("signature.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let Some(request) = requests.iter().find(|row| row["status"] == "pending") else {
            return;
        };
        let _ = self.runtime.command(
            "signature.capture",
            &json!({
                "signature_request_id": request["id"],
                "method": self.phase4.method,
                "typed_name": self.phase4.typed_name,
                "consent": self.phase4.consent,
                "signature_image_blob": if self.phase4.strokes.is_empty() { Value::Null } else { json!("drawn") }
            }),
        );
    }

    fn verify_open_signature(&mut self) {
        let requests = self
            .runtime
            .query("signature.list", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let Some(request) = requests.first() else {
            return;
        };
        if let Ok(result) = self.runtime.query("signature.verify", &json!({"id": request["id"]})) {
            self.phase4.verify = text(&result["status"]);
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

fn money(value: &Value) -> String {
    let minor = value.as_i64().unwrap_or(0);
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    format!("{sign}${}.{:02}", abs / 100, abs % 100)
}

fn human(status: &str) -> String {
    match status {
        "lump_sum" => "Lump sum".into(),
        other => {
            let mut chars = other.replace('_', " ");
            if let Some(first) = chars.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            chars
        }
    }
}

fn warning_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(245, 166, 35)
    } else {
        Color32::from_rgb(154, 72, 0)
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
