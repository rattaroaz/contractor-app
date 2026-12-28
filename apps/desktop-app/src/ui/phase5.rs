//! Phase 5 execution, scheduling, subcontractors, pay runs, and markup screens.

use eframe::egui::{self, Color32, RichText};
use serde_json::{Value, json};

use crate::app::{DesktopApp, compute_column_widths, left_cell, truncate_to_width};

/// Phase 5 UI state.
#[derive(Default)]
pub struct Phase5Ui {
    /// Selected job.
    pub job: String,
    /// Execution tab.
    pub exec_tab: String,
    /// Schedule tab.
    pub sched_tab: String,
    /// Sub tab.
    pub sub_tab: String,
    /// Daily log date.
    pub log_date: String,
    /// Work completed.
    pub work_completed: String,
    /// Change order title.
    pub co_title: String,
    /// Punch description.
    pub punch_text: String,
    /// RFI subject.
    pub rfi_subject: String,
    /// Sub name.
    pub sub_name: String,
    /// TIN entry.
    pub tin: String,
    /// Task name.
    pub task_name: String,
    /// Task start.
    pub task_start: String,
    /// Selected task.
    pub task: String,
    /// Gantt zoom.
    pub zoom: String,
    /// Overlay opacity.
    pub overlay: f32,
    /// Older plan version for compare.
    pub compare_old: String,
    /// Newer plan version for compare.
    pub compare_new: String,
    /// Overlay or side-by-side compare.
    pub compare_mode: String,
    /// Pay run id.
    pub pay_run: String,
    /// Filter trade.
    pub trade: String,
    /// Docked side-by-side panels.
    pub docked: bool,
}

impl DesktopApp {
    pub(crate) fn seed_phase5_demo(&mut self) {
        self.seed_crm_demo();
        self.seed_phase4_demo();
        let _ = self.runtime.command("execution.ensure_defaults", &json!({}));
        if self.phase5.job.is_empty()
            && let Ok(jobs) = self.runtime.query("jobs.list", &json!({}))
            && let Some(job) = jobs.as_array().and_then(|rows| rows.first())
        {
            self.phase5.job = text(&job["id"]);
        }
        if self.phase5.log_date.is_empty() {
            self.phase5.log_date = "2026-12-20".into();
        }
        if self.phase5.task_start.is_empty() {
            self.phase5.task_start = "2026-12-21".into();
        }
        if self.phase5.zoom.is_empty() {
            self.phase5.zoom = "week".into();
        }
        if self.phase5.exec_tab.is_empty() {
            self.phase5.exec_tab = "phases".into();
        }
        if self.phase5.sched_tab.is_empty() {
            self.phase5.sched_tab = "calendar".into();
        }
        if self.phase5.sub_tab.is_empty() {
            self.phase5.sub_tab = "directory".into();
        }
        if self.phase5.overlay == 0.0 {
            self.phase5.overlay = 0.5;
        }
        if self.phase5.compare_mode.is_empty() {
            self.phase5.compare_mode = "overlay".into();
        }
        let phases = self
            .runtime
            .query("phases.list", &json!({"job_id": self.phase5.job}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if phases.is_empty() && !self.phase5.job.is_empty() {
            let _ = self.runtime.command(
                "phase.create",
                &json!({"job_id": self.phase5.job, "name": "Prep", "sort_order": 1, "planned_start": "2026-12-21", "planned_end": "2026-12-22"}),
            );
            let _ = self.runtime.command(
                "checklist.item_create",
                &json!({"job_id": self.phase5.job, "text": "Protect floors", "sort_order": 1}),
            );
            let _ = self.runtime.command(
                "schedule.task_create",
                &json!({"job_id": self.phase5.job, "name": "Prep", "start_date": "2026-12-21", "duration_days": 2}),
            );
            let _ = self.runtime.command(
                "schedule.task_create",
                &json!({"job_id": self.phase5.job, "name": "Paint", "start_date": "2026-12-23", "duration_days": 3}),
            );
            let tasks = self
                .runtime
                .query("schedule.tasks", &json!({}))
                .ok()
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default();
            if tasks.len() >= 2 {
                let _ = self.runtime.command(
                    "schedule.dependency_create",
                    &json!({"predecessor_task_id": tasks[0]["id"], "successor_task_id": tasks[1]["id"], "dep_type": "FS", "lag_days": 0}),
                );
            }
            let _ = self.runtime.command(
                "resource.create",
                &json!({"name": "Crew A", "resource_kind": "crew", "trade": "Paint", "capacity_hours_per_day": "8", "color": "#1F4E79"}),
            );
        }
    }

    pub(crate) fn draw_execution(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Job execution");
        self.record_widget(ui, &heading, "Job execution");
        ui.horizontal(|ui| {
            for (id, label) in [
                ("phases", "Phases"),
                ("logs", "Daily logs"),
                ("orders", "Change orders"),
                ("punch", "Punch"),
                ("rfis", "RFIs"),
                ("notes", "Notes"),
            ] {
                if ui.selectable_label(self.phase5.exec_tab == id, label).clicked() {
                    self.phase5.exec_tab = id.into();
                }
            }
            if ui.button("Side by side").clicked() {
                self.phase5.docked = !self.phase5.docked;
            }
        });
        if self.phase5.docked {
            ui.columns(3, |cols| {
                cols[0].label("Budget");
                if let Ok(rows) = self.runtime.query("job_budgets.list", &json!({})) {
                    cols[0].label(format!("{} budget rows", rows.as_array().map(|a| a.len()).unwrap_or(0)));
                }
                cols[1].label("Change orders");
                cols[2].label("Daily logs");
            });
        }
        match self.phase5.exec_tab.as_str() {
            "logs" => self.draw_daily_logs(ui),
            "orders" => self.draw_change_orders(ui),
            "punch" => self.draw_punch(ui),
            "rfis" => self.draw_rfis(ui),
            "notes" => self.draw_notes(ui),
            _ => self.draw_phases(ui),
        }
    }

    fn draw_phases(&mut self, ui: &mut egui::Ui) {
        let phases = rows(self.runtime.query("phases.list", &json!({"job_id": self.phase5.job})));
        let checks = rows(
            self.runtime
                .query("checklists.list", &json!({"job_id": self.phase5.job})),
        );
        let phase_rows: Vec<Vec<String>> = phases
            .iter()
            .map(|row| {
                vec![
                    text(&row["name"]),
                    human(&text(&row["status"])),
                    text(&row["planned_start"]),
                    text(&row["planned_end"]),
                    format!("{}%", row["percent_complete"].as_i64().unwrap_or(0)),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Phase", "Status", "Start", "End", "Complete"],
            &phase_rows,
            &[true, false, false, false, false],
            |_, _| {},
        );
        let check_rows: Vec<Vec<String>> = checks
            .iter()
            .map(|row| {
                vec![
                    text(&row["text"]),
                    if row["is_done"].as_i64() == Some(1) {
                        "Done".into()
                    } else {
                        "Open".into()
                    },
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Checklist", "Status"],
            &check_rows,
            &[true, false],
            |app, index| {
                let id = text(&checks[index]["id"]);
                let _ = app.runtime.command("checklist.item_toggle", &json!({"id": id}));
            },
        );
        let footer_h = 48.0;
        let _ = (ui.available_height() - footer_h).max(72.0);
        ui.horizontal(|ui| {
            let add = ui.button("Add phase");
            self.record_widget(ui, &add, "Add phase");
            if add.clicked() {
                let _ = self.runtime.command(
                    "phase.create",
                    &json!({"job_id": self.phase5.job, "name": "Finish", "sort_order": 2}),
                );
            }
        });
    }

    fn draw_daily_logs(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("daily-log-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Date");
                ui.add(egui::TextEdit::singleline(&mut self.phase5.log_date).desired_width(160.0));
                ui.end_row();
                ui.label("Work completed");
                ui.add(egui::TextEdit::singleline(&mut self.phase5.work_completed).desired_width(420.0));
                ui.end_row();
            });
        let logs = rows(
            self.runtime
                .query("daily_logs.list", &json!({"job_id": self.phase5.job})),
        );
        let table: Vec<Vec<String>> = logs
            .iter()
            .map(|row| {
                vec![
                    text(&row["log_date"]),
                    text(&row["weather_summary"]),
                    row["crew_headcount"].to_string(),
                    text(&row["work_completed"]),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Date", "Weather", "Crew", "Work"],
            &table,
            &[false, true, false, true],
            |_, _| {},
        );
        ui.horizontal(|ui| {
            let save = ui.button("Save daily log");
            self.record_widget(ui, &save, "Save daily log");
            if save.clicked() {
                let _ = self.runtime.command(
                    "daily_log.create",
                    &json!({
                        "job_id": self.phase5.job,
                        "log_date": self.phase5.log_date,
                        "work_completed": self.phase5.work_completed,
                        "crew_headcount": 3,
                        "weather_summary": "Manual entry"
                    }),
                );
            }
            let photo = ui.button("Attach photo");
            self.record_widget(ui, &photo, "Attach photo");
            if photo.clicked()
                && let Some(log) = logs.first()
            {
                let _ = self.runtime.command(
                    "daily_log.attach_photo",
                    &json!({"daily_log_id": log["id"], "caption": "Site photo", "blob_sha256": "demo-photo"}),
                );
            }
        });
    }

    fn draw_change_orders(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("co-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Title");
                ui.add(egui::TextEdit::singleline(&mut self.phase5.co_title).desired_width(420.0));
                ui.end_row();
            });
        let orders = rows(
            self.runtime
                .query("change_orders.list", &json!({"job_id": self.phase5.job})),
        );
        let table: Vec<Vec<String>> = orders
            .iter()
            .map(|row| {
                vec![
                    text(&row["co_number"]),
                    human(&text(&row["co_kind"])),
                    human(&text(&row["status"])),
                    text(&row["title"]),
                    money(&row["price_impact_minor"]),
                    money(&row["cost_impact_minor"]),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Number", "Kind", "Status", "Title", "Price", "Cost"],
            &table,
            &[false, false, false, true, false, false],
            |_, _| {},
        );
        ui.horizontal(|ui| {
            let create = ui.button("Create change order");
            self.record_widget(ui, &create, "Create change order");
            if create.clicked() {
                let title = if self.phase5.co_title.is_empty() {
                    "Added outlets"
                } else {
                    &self.phase5.co_title
                };
                let _ = self.runtime.command(
                    "change_order.create",
                    &json!({
                        "job_id": self.phase5.job,
                        "title": title,
                        "co_kind": "client",
                        "price_impact_minor": 25000,
                        "cost_impact_minor": 15000,
                        "schedule_impact_days": 2,
                        "shift_schedule": 1
                    }),
                );
            }
            let approve = ui.button("Approve change order");
            self.record_widget(ui, &approve, "Approve change order");
            if approve.clicked()
                && let Some(order) = orders.iter().find(|row| row["status"] != "approved")
            {
                let _ = self
                    .runtime
                    .command("change_order.approve", &json!({"id": order["id"]}));
            }
        });
    }

    fn draw_punch(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("punch-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Description");
                ui.add(egui::TextEdit::singleline(&mut self.phase5.punch_text).desired_width(420.0));
                ui.end_row();
            });
        let items = rows(self.runtime.query("punch.list", &json!({"job_id": self.phase5.job})));
        let table: Vec<Vec<String>> = items
            .iter()
            .map(|row| {
                vec![
                    text(&row["location"]),
                    text(&row["description"]),
                    human(&text(&row["assigned_to_kind"])),
                    text(&row["due_date"]),
                    human(&text(&row["status"])),
                    overdue_label(self, &text(&row["due_date"]), &text(&row["status"]), "closed"),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Location", "Description", "Assigned", "Due", "Status", "Overdue"],
            &table,
            &[true, true, false, false, false, false],
            |_, _| {},
        );
        let add = ui.button("Add punch item");
        self.record_widget(ui, &add, "Add punch item");
        if add.clicked() {
            let _ = self.runtime.command(
                "punch.create",
                &json!({"job_id": self.phase5.job, "location": "Kitchen", "description": if self.phase5.punch_text.is_empty() { "Touch up trim" } else { &self.phase5.punch_text }, "due_date": "2026-12-18", "assigned_to_kind": "user"}),
            );
        }
    }

    fn draw_rfis(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("rfi-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Subject");
                ui.add(egui::TextEdit::singleline(&mut self.phase5.rfi_subject).desired_width(420.0));
                ui.end_row();
            });
        let rfis = rows(self.runtime.query("rfis.list", &json!({"job_id": self.phase5.job})));
        let subs = rows(
            self.runtime
                .query("submittals.list", &json!({"job_id": self.phase5.job})),
        );
        let rfi_rows: Vec<Vec<String>> = rfis
            .iter()
            .map(|row| {
                vec![
                    text(&row["rfi_number"]),
                    text(&row["subject"]),
                    text(&row["due_date"]),
                    human(&text(&row["status"])),
                    overdue_label(self, &text(&row["due_date"]), &text(&row["status"]), "answered"),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["RFI", "Subject", "Due", "Status", "Overdue"],
            &rfi_rows,
            &[false, true, false, false, false],
            |_, _| {},
        );
        let sub_rows: Vec<Vec<String>> = subs
            .iter()
            .map(|row| {
                vec![
                    text(&row["submittal_number"]),
                    text(&row["description"]),
                    human(&text(&row["status"])),
                    text(&row["due_date"]),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Submittal", "Description", "Status", "Due"],
            &sub_rows,
            &[false, true, false, false],
            |_, _| {},
        );
        ui.horizontal(|ui| {
            let add = ui.button("Add RFI");
            self.record_widget(ui, &add, "Add RFI");
            if add.clicked() {
                let _ = self.runtime.command(
                    "rfi.create",
                    &json!({"job_id": self.phase5.job, "subject": if self.phase5.rfi_subject.is_empty() { "Cabinet finish" } else { &self.phase5.rfi_subject }, "question": "Which sheen?", "due_date": "2026-12-18"}),
                );
            }
            let sub = ui.button("Add submittal");
            self.record_widget(ui, &sub, "Add submittal");
            if sub.clicked() {
                let _ = self.runtime.command(
                    "submittal.create",
                    &json!({"job_id": self.phase5.job, "description": "Paint samples", "spec_section": "09 91 00", "due_date": "2026-12-22"}),
                );
            }
        });
    }

    fn draw_notes(&mut self, ui: &mut egui::Ui) {
        let notes = rows(self.runtime.query("notes.list", &json!({"job_id": self.phase5.job})));
        let colors = rows(self.runtime.query("colors.list", &json!({"job_id": self.phase5.job})));
        let note_rows: Vec<Vec<String>> = notes
            .iter()
            .map(|row| {
                vec![
                    text(&row["title"]),
                    text(&row["body"]),
                    if row["is_pinned"].as_i64() == Some(1) {
                        "Pinned".into()
                    } else {
                        "Note".into()
                    },
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Title", "Body", "Pin"],
            &note_rows,
            &[true, true, false],
            |_, _| {},
        );
        let color_rows: Vec<Vec<String>> = colors
            .iter()
            .map(|row| {
                vec![
                    text(&row["area"]),
                    text(&row["color_name"]),
                    text(&row["sheen"]),
                    row["coats"].to_string(),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Area", "Color", "Sheen", "Coats"],
            &color_rows,
            &[true, true, false, false],
            |_, _| {},
        );
        ui.horizontal(|ui| {
            let note = ui.button("Pin spec");
            self.record_widget(ui, &note, "Pin spec");
            if note.clicked() {
                let _ = self.runtime.command(
                    "note.create",
                    &json!({"job_id": self.phase5.job, "title": "Finish spec", "body": "Use washable paint", "is_pinned": 1}),
                );
            }
            let color = ui.button("Add color");
            self.record_widget(ui, &color, "Add color");
            if color.clicked() {
                let _ = self.runtime.command(
                    "color.create",
                    &json!({"job_id": self.phase5.job, "area": "Kitchen", "surface": "Walls", "manufacturer": "Sample", "color_name": "Alabaster", "sheen": "Eggshell", "coats": 2}),
                );
            }
            let close = ui.button("Closeout packet");
            self.record_widget(ui, &close, "Closeout packet");
            if close.clicked() {
                let _ = self.runtime.command("closeout.generate", &json!({"job_id": self.phase5.job}));
            }
        });
    }

    pub(crate) fn draw_schedule(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let palette = self.palette();
        let heading = crate::ui::theme::page_title(ui, "Schedule");
        self.record_widget(ui, &heading, "Schedule");
        ui.horizontal(|ui| {
            for zoom in ["day", "week", "month"] {
                if ui.selectable_label(self.phase5.zoom == zoom, human(zoom)).clicked() {
                    self.phase5.zoom = zoom.into();
                    self.phase5.sched_tab = "calendar".into();
                }
            }
            ui.menu_button("More", |ui| {
                for (id, label) in [
                    ("gantt", "Gantt"),
                    ("dispatch", "Dispatch"),
                    ("calendar", "Calendar"),
                    ("heatmap", "Capacity"),
                ] {
                    if ui.button(label).clicked() {
                        self.phase5.sched_tab = id.into();
                        ui.close();
                    }
                }
                if ui.button("Add task").clicked() {
                    let _ = self.runtime.command(
                        "schedule.task_create",
                        &json!({"job_id": self.phase5.job, "name": if self.phase5.task_name.is_empty() { "Inspect" } else { &self.phase5.task_name }, "start_date": self.phase5.task_start, "duration_days": 1}),
                    );
                    ui.close();
                }
                if ui.button("Move selected").clicked() && !self.phase5.task.is_empty() {
                    let _ = self.runtime.command(
                        "schedule.task_move",
                        &json!({"id": self.phase5.task, "start_date": "2026-12-22"}),
                    );
                    ui.close();
                }
                if ui.button("Save baseline").clicked() {
                    let _ = self.runtime.command("schedule.save_baseline", &json!({"name": "Original", "job_id": self.phase5.job}));
                    ui.close();
                }
                if ui.button("Export calendar").clicked() {
                    let _ = self.runtime.command("schedule.export_ics", &json!({}));
                    ui.close();
                }
            });
        });
        self.draw_schedule_grid(ui, palette);
        match self.phase5.sched_tab.as_str() {
            "dispatch" => self.draw_dispatch(ui),
            "heatmap" => self.draw_heatmap(ui),
            "gantt" => self.draw_gantt(ui),
            "calendar" => self.draw_calendar(ui),
            _ => {}
        }
    }

    fn draw_schedule_grid(&mut self, ui: &mut egui::Ui, palette: crate::ui::theme::Palette) {
        let tasks = self
            .runtime
            .query("schedule.tasks", &json!({}))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let days: usize = match self.phase5.zoom.as_str() {
            "day" => 1,
            "month" => 28,
            _ => 7,
        };
        crate::ui::theme::card_frame(palette).show(ui, |ui| {
            let gaps = ui.spacing().item_spacing.x * days.saturating_sub(1) as f32;
            let cell_w = ((ui.available_width() - gaps) / days as f32).clamp(8.0, 120.0);
            ui.horizontal(|ui| {
                for day in 0..days {
                    let label = match self.phase5.zoom.as_str() {
                        "day" => "Today".to_string(),
                        "month" => format!("{}", day + 1),
                        _ => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][day % 7].to_string(),
                    };
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(cell_w, 28.0), egui::Sense::hover());
                    let fill = if day == 0 { palette.today } else { palette.bg_header };
                    ui.painter().rect_filled(rect, 0.0, fill);
                    ui.painter().rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.0, palette.border),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(12.0),
                        palette.text,
                    );
                }
            });
            ui.horizontal(|ui| {
                for day in 0..days {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(cell_w, 88.0), egui::Sense::hover());
                    let fill = if day == 0 { palette.today } else { palette.bg_card };
                    ui.painter().rect_filled(rect, 0.0, fill);
                    ui.painter().rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.0, palette.border),
                        egui::StrokeKind::Inside,
                    );
                }
            });
            if tasks.is_empty() {
                crate::ui::theme::muted(
                    ui,
                    palette,
                    "No work scheduled yet. Add a task or schedule a job to fill this calendar.",
                );
            } else {
                for (index, task) in tasks.iter().take(4).enumerate() {
                    let name = text(&task["name"]);
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2((cell_w * 2.0).min(ui.available_width()), 22.0),
                        egui::Sense::click(),
                    );
                    let color = if index % 2 == 0 {
                        palette.accent
                    } else {
                        palette.accent_soft
                    };
                    ui.painter().rect_filled(rect, 4.0, color);
                    ui.painter().text(
                        rect.left_center() + egui::vec2(8.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        &name,
                        egui::FontId::proportional(12.0),
                        if index % 2 == 0 { Color32::WHITE } else { palette.text },
                    );
                    self.record_widget(ui, &response, &format!("bar {name}"));
                }
            }
        });
        if tasks.is_empty()
            && crate::ui::theme::empty_state(
                ui,
                palette,
                "Nothing on the schedule",
                "Schedule a job to see work on the calendar.",
                "Schedule Work",
            )
        {
            self.section = crate::app::Section::Jobs;
        }
    }

    fn draw_gantt(&mut self, ui: &mut egui::Ui) {
        let schedule = self
            .runtime
            .query("schedule.get", &json!({"job_id": self.phase5.job}))
            .unwrap_or(json!({}));
        let tasks = schedule["tasks"].as_array().cloned().unwrap_or_default();
        let conflicts = schedule["conflicts"].as_array().cloned().unwrap_or_default();
        let table: Vec<Vec<String>> = tasks
            .iter()
            .map(|row| {
                let variance = match (row["baseline_start"].as_str(), row["start_date"].as_str()) {
                    (Some(base), Some(cur)) if !base.is_empty() && base != cur => "Shifted".into(),
                    _ => "On baseline".into(),
                };
                vec![
                    text(&row["name"]),
                    text(&row["start_date"]),
                    text(&row["end_date"]),
                    format!("{}%", row["percent_complete"].as_i64().unwrap_or(0)),
                    if row["is_milestone"].as_i64() == Some(1) {
                        "Milestone".into()
                    } else {
                        "Task".into()
                    },
                    variance,
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Task", "Start", "End", "Complete", "Kind", "Baseline"],
            &table,
            &[true, false, false, false, false, false],
            |app, index| {
                app.phase5.task = text(&tasks[index]["id"]);
            },
        );
        let footer_h = 88.0;
        let height = (ui.available_height() - footer_h).max(96.0);
        egui::ScrollArea::horizontal()
            .id_salt("gantt-bars")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .max_height(height)
            .show(ui, |ui| {
                let day_w = match self.phase5.zoom.as_str() {
                    "day" => 32.0,
                    "month" => 8.0,
                    _ => 16.0,
                };
                let names: Vec<String> = tasks.iter().map(|task| text(&task["name"])).collect();
                let name_w = gantt_name_column_width(ui, &names);
                let min_start = tasks
                    .iter()
                    .filter_map(|task| task["start_date"].as_str())
                    .min()
                    .unwrap_or("2026-12-21")
                    .to_string();
                for task in &tasks {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let name = text(&task["name"]);
                        let response = left_cell(ui, name_w, name.as_str(), false);
                        self.record_widget(ui, &response, &format!("task {name}"));
                        let offset = gantt_bar_offset(task["start_date"].as_str().unwrap_or(""), &min_start, day_w);
                        ui.add_space(offset);
                        let width = day_w * task["duration_days"].as_i64().unwrap_or(1) as f32;
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(width.max(16.0), 16.0), egui::Sense::click_and_drag());
                        let color = if task["is_milestone"].as_i64() == Some(1) {
                            Color32::from_rgb(196, 89, 17)
                        } else {
                            Color32::from_rgb(31, 78, 121)
                        };
                        ui.painter().rect_filled(rect, 0.0, color);
                        self.record_widget(ui, &response, &format!("bar {}", text(&task["name"])));
                        if response.dragged() {
                            self.phase5.task = text(&task["id"]);
                        }
                    });
                }
                ui.label("Today");
            });
        if !conflicts.is_empty() {
            let color = warning_color(self.runtime.settings.theme == "dark");
            ui.colored_label(color, format!("{} schedule conflicts", conflicts.len()));
        }
        ui.horizontal(|ui| {
            let add = ui.button("Add task");
            self.record_widget(ui, &add, "Add task");
            if add.clicked() {
                let _ = self.runtime.command(
                    "schedule.task_create",
                    &json!({"job_id": self.phase5.job, "name": if self.phase5.task_name.is_empty() { "Inspect" } else { &self.phase5.task_name }, "start_date": self.phase5.task_start, "duration_days": 1}),
                );
            }
            let drag = ui.button("Move selected");
            self.record_widget(ui, &drag, "Move selected");
            if drag.clicked() && !self.phase5.task.is_empty() {
                let _ = self.runtime.command(
                    "schedule.task_move",
                    &json!({"id": self.phase5.task, "start_date": "2026-12-22"}),
                );
            }
            let base = ui.button("Save baseline");
            self.record_widget(ui, &base, "Save baseline");
            if base.clicked() {
                let _ = self.runtime.command("schedule.save_baseline", &json!({"name": "Original", "job_id": self.phase5.job}));
            }
            let ics = ui.button("Export calendar");
            self.record_widget(ui, &ics, "Export calendar");
            if ics.clicked() {
                let _ = self.runtime.command("schedule.export_ics", &json!({}));
            }
        });
    }

    fn draw_dispatch(&mut self, ui: &mut egui::Ui) {
        let board = self.runtime.query("schedule.dispatch", &json!({})).unwrap_or(json!({}));
        let resources = board["resources"].as_array().cloned().unwrap_or_default();
        let table: Vec<Vec<String>> = resources
            .iter()
            .map(|row| {
                vec![
                    text(&row["name"]),
                    human(&text(&row["resource_kind"])),
                    text(&row["trade"]),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Resource", "Kind", "Trade"],
            &table,
            &[true, false, true],
            |_, _| {},
        );
        let assign = ui.button("Assign crew");
        self.record_widget(ui, &assign, "Assign crew");
        if assign.clicked() {
            let tasks = rows(self.runtime.query("schedule.tasks", &json!({})));
            if let (Some(task), Some(resource)) = (tasks.first(), resources.first()) {
                let _ = self.runtime.command(
                    "schedule.assign",
                    &json!({"task_id": task["id"], "resource_id": resource["id"], "planned_hours": "8"}),
                );
            }
        }
    }

    fn draw_calendar(&mut self, ui: &mut egui::Ui) {
        let cal = self.runtime.query("schedule.calendar", &json!({})).unwrap_or(json!({}));
        let tasks = cal["tasks"].as_array().cloned().unwrap_or_default();
        let table: Vec<Vec<String>> = tasks
            .iter()
            .map(|row| {
                vec![
                    text(&row["start_date"]),
                    text(&row["name"]),
                    if row["is_milestone"].as_i64() == Some(1) {
                        "Milestone".into()
                    } else {
                        "Task".into()
                    },
                ]
            })
            .collect();
        if tasks.is_empty() {
            return;
        }
        let palette = self.palette();
        crate::ui::theme::card_frame(palette).show(ui, |ui| {
            self.draw_phase5_table(ui, &["Date", "Name", "Kind"], &table, &[false, true, false], |_, _| {});
        });
    }

    fn draw_heatmap(&mut self, ui: &mut egui::Ui) {
        let rows_v = rows(self.runtime.query("schedule.heatmap", &json!({})));
        let table: Vec<Vec<String>> = rows_v
            .iter()
            .map(|row| {
                vec![
                    text(&row["name"]),
                    text(&row["trade"]),
                    format!("{:.0}", row["assigned_hours"].as_f64().unwrap_or(0.0)),
                    format!("{:.0}", row["capacity_hours"].as_f64().unwrap_or(0.0)),
                    if row["over_allocated"].as_bool() == Some(true) {
                        "Over".into()
                    } else {
                        "OK".into()
                    },
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Crew", "Trade", "Assigned", "Capacity", "Load"],
            &table,
            &[true, true, false, false, false],
            |_, _| {},
        );
        let notices = rows(self.runtime.query("schedule.notices", &json!({})));
        if !notices.is_empty() {
            ui.label(format!("{} shift notice drafts", notices.len()));
        }
    }

    pub(crate) fn draw_subs(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Subcontractors");
        self.record_widget(ui, &heading, "Subcontractors");
        ui.horizontal(|ui| {
            for (id, label) in [
                ("directory", "Directory"),
                ("bids", "Bids"),
                ("pay", "Pay runs"),
                ("lien", "Lien waivers"),
                ("tax", "1099"),
            ] {
                if ui.selectable_label(self.phase5.sub_tab == id, label).clicked() {
                    self.phase5.sub_tab = id.into();
                }
            }
        });
        match self.phase5.sub_tab.as_str() {
            "bids" => self.draw_bids(ui),
            "pay" => self.draw_pay_runs(ui),
            "lien" => self.draw_liens(ui),
            "tax" => self.draw_1099(ui),
            _ => self.draw_directory(ui),
        }
    }

    fn draw_directory(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("sub-form")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                ui.label("Business");
                ui.add(egui::TextEdit::singleline(&mut self.phase5.sub_name).desired_width(320.0));
                ui.end_row();
                ui.label("TIN");
                ui.add(
                    egui::TextEdit::singleline(&mut self.phase5.tin)
                        .desired_width(160.0)
                        .password(true),
                );
                ui.end_row();
                ui.label("Trade");
                ui.add(egui::TextEdit::singleline(&mut self.phase5.trade).desired_width(160.0));
                ui.end_row();
            });
        let subs = rows(self.runtime.query("subs.list", &json!({"trade": self.phase5.trade})));
        let table: Vec<Vec<String>> = subs
            .iter()
            .map(|row| {
                vec![
                    text(&row["business_name"]),
                    text(&row["trades"]),
                    human(&text(&row["preferred_status"])),
                    human(&text(&row["compliance_status"])),
                    format!("***-**-{}", text(&row["tax_id_last4"])),
                    row["performance_rating"]
                        .as_i64()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "—".into()),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Name", "Trades", "Preferred", "Compliance", "TIN", "Rating"],
            &table,
            &[true, true, false, false, false, false],
            |_, _| {},
        );
        ui.horizontal(|ui| {
            let add = ui.button("Add subcontractor");
            self.record_widget(ui, &add, "Add subcontractor");
            if add.clicked() {
                let _ = self.runtime.command(
                    "sub.create",
                    &json!({
                        "business_name": if self.phase5.sub_name.is_empty() { "Desert Drywall" } else { &self.phase5.sub_name },
                        "trades": if self.phase5.trade.is_empty() { "Drywall" } else { &self.phase5.trade },
                        "tax_id": if self.phase5.tin.is_empty() { "12-3456789" } else { &self.phase5.tin },
                        "tax_classification": "individual_sole_prop",
                        "preferred_status": "preferred",
                        "performance_rating": 4
                    }),
                );
            }
            let coi = ui.button("Add expired COI");
            self.record_widget(ui, &coi, "Add expired COI");
            if coi.clicked()
                && let Some(sub) = subs.first()
            {
                let _ = self.runtime.command(
                    "compliance.upsert",
                    &json!({
                        "subcontractor_id": sub["id"],
                        "doc_kind": "coi_general_liability",
                        "expires_on": "2026-01-01",
                        "coverage_limit_minor": 100000000,
                        "endorsement_additional_insured_ongoing": 1,
                        "endorsement_additional_insured_completed_ops": 1,
                        "endorsement_waiver_of_subrogation": 1,
                        "endorsement_primary_noncontributory": 1
                    }),
                );
            }
        });
        if let Some(sub) = subs.first() {
            ui.label(format!("Detail: {}", text(&sub["business_name"])));
            ui.horizontal(|ui| {
                for tab in [
                    "Rate cards",
                    "Compliance",
                    "Work orders",
                    "Bids",
                    "Pay history",
                    "Documents",
                ] {
                    ui.label(tab);
                }
            });
        }
    }

    fn draw_bids(&mut self, ui: &mut egui::Ui) {
        let packages = rows(self.runtime.query("packages.list", &json!({})));
        let table: Vec<Vec<String>> = packages
            .iter()
            .map(|row| {
                vec![
                    text(&row["name"]),
                    text(&row["trade"]),
                    human(&text(&row["status"])),
                    text(&row["due_date"]),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Package", "Trade", "Status", "Due"],
            &table,
            &[true, true, false, false],
            |_, _| {},
        );
        if let Some(package) = packages.first()
            && let Ok(compare) = self
                .runtime
                .query("bids.compare", &json!({"package_id": package["id"]}))
        {
            let bids = compare["bids"].as_array().cloned().unwrap_or_default();
            let bid_rows: Vec<Vec<String>> = bids
                .iter()
                .map(|row| {
                    vec![
                        money(&row["amount_minor"]),
                        text(&row["inclusions"]),
                        text(&row["exclusions"]),
                        if row["is_lowest"].as_bool() == Some(true) {
                            "Lowest".into()
                        } else {
                            "".into()
                        },
                        if row["is_selected"].as_i64() == Some(1) {
                            "Selected".into()
                        } else {
                            "".into()
                        },
                    ]
                })
                .collect();
            self.draw_phase5_table(
                ui,
                &["Amount", "Inclusions", "Exclusions", "Lowest", "Selected"],
                &bid_rows,
                &[false, true, true, false, false],
                |_, _| {},
            );
        }
        ui.horizontal(|ui| {
            let add = ui.button("Add bid package");
            self.record_widget(ui, &add, "Add bid package");
            if add.clicked() {
                let _ = self.runtime.command(
                    "bid.package_create",
                    &json!({"job_id": self.phase5.job, "trade": "Drywall", "name": "Drywall package", "due_date": "2026-12-28"}),
                );
            }
            let award = ui.button("Award lowest");
            self.record_widget(ui, &award, "Award lowest");
            if award.clicked()
                && let Some(package) = packages.first()
                && let Ok(compare) = self.runtime.query("bids.compare", &json!({"package_id": package["id"]}))
                && let Some(bid) = compare["bids"].as_array().and_then(|b| b.first())
            {
                let _ = self.runtime.command("bid.award", &json!({"id": bid["id"]}));
            }
        });
    }

    fn draw_pay_runs(&mut self, ui: &mut egui::Ui) {
        let runs = rows(self.runtime.query("pay_runs.list", &json!({})));
        if self.phase5.pay_run.is_empty()
            && let Some(first) = runs.first()
        {
            self.phase5.pay_run = text(&first["id"]);
        }
        let mut payable = 0;
        let mut blocked = 0;
        if !self.phase5.pay_run.is_empty()
            && let Ok(detail) = self.runtime.query("pay_runs.get", &json!({"id": self.phase5.pay_run}))
        {
            payable = detail["run"]["payable_minor"].as_i64().unwrap_or(0);
            blocked = detail["run"]["blocked_minor"].as_i64().unwrap_or(0);
            let items = detail["items"].as_array().cloned().unwrap_or_default();
            let table: Vec<Vec<String>> = items
                .iter()
                .map(|row| {
                    vec![
                        money(&row["gross_minor"]),
                        money(&row["retainage_minor"]),
                        money(&row["net_minor"]),
                        text(&row["blocked_reason"]),
                    ]
                })
                .collect();
            self.draw_phase5_table(
                ui,
                &["Gross", "Retainage", "Net", "Block reason"],
                &table,
                &[false, false, false, true],
                |_, _| {},
            );
        }
        let footer_h = 80.0;
        let _ = (ui.available_height() - footer_h).max(48.0);
        ui.label(format!("Payable {}", money_i(payable)));
        ui.label(format!("Blocked {}", money_i(blocked)));
        ui.horizontal(|ui| {
            let build = ui.button("Build pay run");
            self.record_widget(ui, &build, "Build pay run");
            if build.clicked() {
                let _ = self
                    .runtime
                    .command("pay_run.create", &json!({"pay_date": "2026-12-20"}));
            }
            let approve = ui.button("Approve pay run");
            self.record_widget(ui, &approve, "Approve pay run");
            if approve.clicked() && !self.phase5.pay_run.is_empty() {
                let _ = self
                    .runtime
                    .command("pay_run.approve", &json!({"id": self.phase5.pay_run}));
            }
            let paid = ui.button("Mark paid");
            self.record_widget(ui, &paid, "Mark paid");
            if paid.clicked() && !self.phase5.pay_run.is_empty() {
                let _ = self
                    .runtime
                    .command("pay_run.mark_paid", &json!({"id": self.phase5.pay_run}));
            }
        });
    }

    fn draw_liens(&mut self, ui: &mut egui::Ui) {
        let waivers = rows(self.runtime.query("lien.list", &json!({})));
        let table: Vec<Vec<String>> = waivers
            .iter()
            .map(|row| {
                vec![
                    human(&text(&row["waiver_kind"])),
                    text(&row["jurisdiction_state"]),
                    text(&row["through_date"]),
                    money(&row["amount_minor"]),
                    human(&text(&row["status"])),
                    if row["requires_notarization"].as_i64() == Some(1) {
                        "Notary".into()
                    } else {
                        "Signature".into()
                    },
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Kind", "State", "Through", "Amount", "Status", "Notary"],
            &table,
            &[true, false, false, false, false, false],
            |_, _| {},
        );
        let notices = rows(self.runtime.query("notices.list", &json!({})));
        let notice_rows: Vec<Vec<String>> = notices
            .iter()
            .map(|row| {
                vec![
                    human(&text(&row["notice_kind"])),
                    text(&row["jurisdiction_state"]),
                    text(&row["deadline_on"]),
                    human(&text(&row["status"])),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Notice", "State", "Deadline", "Status"],
            &notice_rows,
            &[true, false, false, false],
            |_, _| {},
        );
        ui.horizontal(|ui| {
            let add = ui.button("Add waiver");
            self.record_widget(ui, &add, "Add waiver");
            if add.clicked() {
                let _ = self.runtime.command(
                    "lien.create",
                    &json!({"job_id": self.phase5.job, "waiver_kind": "conditional_progress", "through_date": "2026-12-20", "amount_minor": 100000, "jurisdiction_state": "AZ"}),
                );
            }
            let print = ui.button("Batch print");
            self.record_widget(ui, &print, "Batch print");
            if print.clicked() {
                let _ = self.runtime.command("lien.batch_print", &json!({"job_id": self.phase5.job}));
            }
            let notice = ui.button("Add preliminary notice");
            self.record_widget(ui, &notice, "Add preliminary notice");
            if notice.clicked() {
                let _ = self.runtime.command(
                    "notice.preliminary_create",
                    &json!({"job_id": self.phase5.job, "jurisdiction_state": "AZ", "recipient": "Owner"}),
                );
            }
        });
    }

    fn draw_1099(&mut self, ui: &mut egui::Ui) {
        if let Ok(report) = self.runtime.query("form1099.report", &json!({"year": 2026})) {
            ui.label(format!("Threshold {}", money(&report["threshold_minor"])));
            let rows_v = report["rows"].as_array().cloned().unwrap_or_default();
            let table: Vec<Vec<String>> = rows_v
                .iter()
                .map(|row| {
                    vec![
                        text(&row["business_name"]),
                        format!("***-**-{}", text(&row["tax_id_last4"])),
                        money(&row["amount_minor"]),
                        money(&row["backup_withholding_minor"]),
                    ]
                })
                .collect();
            self.draw_phase5_table(
                ui,
                &["Subcontractor", "TIN", "Amount", "Backup withholding"],
                &table,
                &[true, false, false, false],
                |_, _| {},
            );
        }
    }

    pub(crate) fn draw_plans(&mut self, ui: &mut egui::Ui) {
        self.prepare_screen_defaults();
        let heading = ui.heading("Plan markup");
        self.record_widget(ui, &heading, "Plan markup");
        let docs = rows(self.runtime.query("documents.list", &json!({})));
        let doc_id = docs.first().map(|d| text(&d["id"])).unwrap_or_default();
        let versions = if doc_id.is_empty() {
            Vec::new()
        } else {
            self.runtime
                .query("documents.get", &json!({"id": doc_id}))
                .ok()
                .and_then(|doc| doc["versions"].as_array().cloned())
                .unwrap_or_default()
        };
        if self.phase5.compare_old.is_empty()
            && let Some(first) = versions.first()
        {
            self.phase5.compare_old = text(&first["id"]);
        }
        if self.phase5.compare_new.is_empty() {
            self.phase5.compare_new = versions
                .last()
                .map(|row| text(&row["id"]))
                .unwrap_or_else(|| docs.first().map(|d| text(&d["current_version_id"])).unwrap_or_default());
        }
        ui.horizontal(|ui| {
            let old_label = ui.label("Old revision");
            self.record_widget(ui, &old_label, "Old revision");
            let old = egui::ComboBox::from_id_salt("plan-old")
                .selected_text(if self.phase5.compare_old.is_empty() {
                    "Choose".into()
                } else {
                    self.phase5.compare_old.clone()
                })
                .show_ui(ui, |ui| {
                    for version in &versions {
                        let id = text(&version["id"]);
                        ui.selectable_value(&mut self.phase5.compare_old, id.clone(), id);
                    }
                });
            self.record_widget(ui, &old.response, "Old revision picker");
            let new_label = ui.label("New revision");
            self.record_widget(ui, &new_label, "New revision");
            let new = egui::ComboBox::from_id_salt("plan-new")
                .selected_text(if self.phase5.compare_new.is_empty() {
                    "Choose".into()
                } else {
                    self.phase5.compare_new.clone()
                })
                .show_ui(ui, |ui| {
                    for version in &versions {
                        let id = text(&version["id"]);
                        ui.selectable_value(&mut self.phase5.compare_new, id.clone(), id);
                    }
                });
            self.record_widget(ui, &new.response, "New revision picker");
            let overlay = ui.selectable_value(&mut self.phase5.compare_mode, "overlay".into(), "Overlay");
            self.record_widget(ui, &overlay, "Overlay");
            let side = ui.selectable_value(&mut self.phase5.compare_mode, "side".into(), "Side by side");
            self.record_widget(ui, &side, "Side by side");
        });
        let version = if self.phase5.compare_new.is_empty() {
            docs.first().map(|d| text(&d["current_version_id"])).unwrap_or_default()
        } else {
            self.phase5.compare_new.clone()
        };
        let anns = if version.is_empty() {
            Vec::new()
        } else {
            rows(self.runtime.query("annotations.list", &json!({})))
                .into_iter()
                .filter(|row| text(&row["document_version_id"]) == version)
                .collect::<Vec<_>>()
        };
        let table: Vec<Vec<String>> = anns
            .iter()
            .map(|row| {
                vec![
                    human(&text(&row["kind"])),
                    text(&row["text"]),
                    human(&text(&row["status"])),
                ]
            })
            .collect();
        self.draw_phase5_table(
            ui,
            &["Kind", "Text", "Status"],
            &table,
            &[false, true, false],
            |_, _| {},
        );
        ui.horizontal(|ui| {
            let opacity_label = ui.label("Overlay opacity");
            self.record_widget(ui, &opacity_label, "Overlay opacity");
            let slider = ui.add(egui::Slider::new(&mut self.phase5.overlay, 0.0..=1.0));
            self.record_widget(ui, &slider, "Overlay opacity slider");
        });
        let footer_h = 48.0;
        let height = (ui.available_height() - footer_h).max(120.0);
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height.min(240.0)),
            egui::Sense::click_and_drag(),
        );
        ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(240, 240, 240));
        let opacity = (self.phase5.overlay * 180.0) as u8;
        if self.phase5.compare_mode == "side" {
            let mid = rect.center().x;
            let left = egui::Rect::from_min_max(rect.min, egui::pos2(mid - 4.0, rect.max.y));
            let right = egui::Rect::from_min_max(egui::pos2(mid + 4.0, rect.min.y), rect.max);
            ui.painter()
                .rect_filled(left.shrink(8.0), 0.0, Color32::from_rgba_unmultiplied(180, 40, 40, 160));
            ui.painter().rect_filled(
                right.shrink(8.0),
                0.0,
                Color32::from_rgba_unmultiplied(40, 80, 180, 160),
            );
            ui.painter().text(
                left.left_top() + egui::vec2(16.0, 16.0),
                egui::Align2::LEFT_TOP,
                format!("Old {}", self.phase5.compare_old),
                egui::FontId::proportional(14.0),
                Color32::from_rgb(20, 20, 20),
            );
            ui.painter().text(
                right.left_top() + egui::vec2(16.0, 16.0),
                egui::Align2::LEFT_TOP,
                format!("New {}", self.phase5.compare_new),
                egui::FontId::proportional(14.0),
                Color32::from_rgb(20, 20, 20),
            );
        } else {
            ui.painter().rect_filled(
                rect.shrink(16.0),
                0.0,
                Color32::from_rgba_unmultiplied(180, 40, 40, opacity),
            );
            ui.painter().rect_filled(
                rect.shrink(28.0),
                0.0,
                Color32::from_rgba_unmultiplied(40, 80, 180, 180u8.saturating_sub(opacity / 2)),
            );
            ui.painter().text(
                rect.left_top() + egui::vec2(16.0, 16.0),
                egui::Align2::LEFT_TOP,
                format!(
                    "Revision overlay: old {} red / new {} blue",
                    self.phase5.compare_old, self.phase5.compare_new
                ),
                egui::FontId::proportional(14.0),
                Color32::from_rgb(20, 20, 20),
            );
        }
        ui.painter().rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(2.0, Color32::from_rgb(180, 40, 40)),
            egui::StrokeKind::Inside,
        );
        self.record_widget(ui, &response, "Plan viewer");
        ui.horizontal(|ui| {
            let pin = ui.button("Drop pin");
            self.record_widget(ui, &pin, "Drop pin");
            if pin.clicked() && !version.is_empty() {
                let _ = self.runtime.command(
                    "annotation.create",
                    &json!({"document_version_id": version, "kind": "pin", "text": "Check corner", "page_index": 0}),
                );
            }
            let export = ui.button("Export markup");
            self.record_widget(ui, &export, "Export markup");
            if export.clicked() && !version.is_empty() {
                let _ = self
                    .runtime
                    .command("annotation.export", &json!({"document_version_id": version}));
            }
        });
    }

    fn draw_phase5_table(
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
        let palette = self.palette();
        egui::ScrollArea::horizontal()
            .id_salt(headers.join("-"))
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .max_height(height)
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
                            if crate::ui::theme::is_status_column(name) {
                                let response = crate::ui::theme::status_cell(ui, palette, *width, value);
                                self.record_widget(ui, &response, &format!("{name} {value}"));
                                if response.clicked() {
                                    clicked = true;
                                }
                                continue;
                            }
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
                    ui.separator();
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

fn money(value: &Value) -> String {
    money_i(value.as_i64().unwrap_or(0))
}

fn money_i(minor: i64) -> String {
    ca_core_domain::format_currency_minor(minor)
}

fn human(status: &str) -> String {
    let mut chars = status.replace('_', " ");
    if let Some(first) = chars.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    chars
}

/// Content-sized Gantt name column on the 8 px grid.
pub fn gantt_name_column_width(ui: &egui::Ui, names: &[String]) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut natural: f32 = 32.0;
    for name in names {
        natural = natural.max(ui.ctx().fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(name.clone(), font.clone(), Color32::WHITE)
                .size()
                .x
        }));
    }
    round_up_8((natural + 8.0).max(32.0))
}

/// Horizontal offset so every Gantt bar shares the same timeline origin.
pub fn gantt_bar_offset(start_date: &str, min_start_date: &str, day_w: f32) -> f32 {
    let days = match (
        chrono::NaiveDate::parse_from_str(start_date, "%Y-%m-%d"),
        chrono::NaiveDate::parse_from_str(min_start_date, "%Y-%m-%d"),
    ) {
        (Ok(start), Ok(min)) => (start - min).num_days().max(0) as f32,
        _ => 0.0,
    };
    days * day_w
}

fn round_up_8(value: f32) -> f32 {
    (value / 8.0).ceil() * 8.0
}

fn warning_color(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(245, 166, 35)
    } else {
        Color32::from_rgb(154, 72, 0)
    }
}

fn overdue_label(app: &DesktopApp, due: &str, status: &str, done: &str) -> String {
    let _ = app;
    if due.is_empty() || status == done {
        return String::new();
    }
    if due < "2026-12-20" {
        "Overdue".into()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{gantt_bar_offset, money_i};

    #[test]
    fn m1_gantt_bars_share_timeline_origin() {
        assert_eq!(gantt_bar_offset("2026-12-21", "2026-12-21", 16.0), 0.0);
        assert_eq!(gantt_bar_offset("2026-12-23", "2026-12-21", 16.0), 32.0);
        assert_eq!(gantt_bar_offset("2026-12-23", "2026-12-21", 32.0), 64.0);
    }

    #[test]
    fn m3_currency_groups_thousands() {
        assert_eq!(money_i(200_000), "$2,000.00");
        assert_eq!(money_i(123_456), "$1,234.56");
    }
}
