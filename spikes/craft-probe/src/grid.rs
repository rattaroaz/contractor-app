//! Business-list grid used by the Phase 0 UI spikes on upstream egui 0.38.1.

use eframe::egui::{self, Align2, Color32, FontId, Key, Pos2, Rect, Role, Sense, Vec2, WidgetInfo};
use serde::Serialize;

/// One measured column.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ColumnSnap {
    pub header: String,
    pub width: f32,
    pub gap_to_next: f32,
    pub header_left: f32,
    pub cell_left: f32,
    pub align_delta: f32,
}

/// Layout snapshot written by the spike.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct LayoutSnap {
    pub width: f32,
    pub height: f32,
    pub theme: String,
    pub state: String,
    pub fit_scale: f32,
    pub overflow_count: u32,
    pub columns: Vec<ColumnSnap>,
    pub horizontal_scrollbar_visible: bool,
    pub horizontal_scrollbar_solid: bool,
    pub content_width: f32,
    pub viewport_width: f32,
    pub selected_row: usize,
    pub selected_col: usize,
    pub edit_text: String,
    pub ime_commits: u32,
    pub second_viewport: String,
    pub second_viewport_fps: f32,
}

/// Interaction state for keyboard, clipboard, and IME.
#[derive(Clone, Debug)]
pub struct GridSession {
    pub rows: Vec<Vec<String>>,
    pub headers: Vec<String>,
    pub widths: Vec<f32>,
    pub selected_row: usize,
    pub selected_col: usize,
    pub editing: bool,
    pub edit_text: String,
    pub ime_commits: u32,
    pub clipboard: String,
}

impl GridSession {
    pub fn sample(wide: bool) -> Self {
        let mut headers = vec!["Job".into(), "Description".into(), "Date".into(), "Amount".into()];
        if wide {
            headers.extend([
                "Site".into(),
                "Crew".into(),
                "Status".into(),
                "Notes".into(),
                "Contact".into(),
                "Phone".into(),
            ]);
        }
        let mut rows = Vec::new();
        for i in 0..40 {
            let mut row = vec![
                format!("J-{i:05}"),
                "Replace flashing at north parapet and reseal coping".into(),
                "2026-12-19".into(),
                "$1,250.00".into(),
            ];
            if wide {
                row.extend([
                    "North warehouse roof".into(),
                    "Crew B".into(),
                    "Scheduled".into(),
                    "Bring lift and sealant".into(),
                    "Site supervisor".into(),
                    "602-555-0148".into(),
                ]);
            }
            rows.push(row);
        }
        let widths = content_widths(&headers, &rows);
        Self {
            rows,
            headers,
            widths,
            selected_row: 0,
            selected_col: 0,
            editing: false,
            edit_text: String::new(),
            ime_commits: 0,
            clipboard: String::new(),
        }
    }

    pub fn move_sel(&mut self, d_row: isize, d_col: isize) {
        let rows = self.rows.len() as isize;
        let cols = self.headers.len() as isize;
        self.selected_row = (self.selected_row as isize + d_row).clamp(0, rows - 1) as usize;
        self.selected_col = (self.selected_col as isize + d_col).clamp(0, cols - 1) as usize;
    }

    pub fn begin_edit(&mut self) {
        self.editing = true;
        self.edit_text = self.rows[self.selected_row][self.selected_col].clone();
    }

    pub fn commit_edit(&mut self) {
        if self.editing {
            self.rows[self.selected_row][self.selected_col] = self.edit_text.clone();
            self.editing = false;
        }
    }

    pub fn cancel_edit(&mut self) {
        self.editing = false;
        self.edit_text.clear();
    }

    pub fn copy_tsv(&mut self) -> String {
        let row = &self.rows[self.selected_row];
        self.clipboard = row.join("\t");
        self.clipboard.clone()
    }

    pub fn paste_tsv(&mut self, text: &str) {
        let parts: Vec<&str> = text.split('\t').collect();
        for (offset, part) in parts.iter().enumerate() {
            let col = self.selected_col + offset;
            if col < self.headers.len() {
                self.rows[self.selected_row][col] = (*part).to_string();
            }
        }
    }

    pub fn ime_commit(&mut self, text: &str) {
        if !self.editing {
            self.begin_edit();
        }
        self.edit_text.push_str(text);
        self.ime_commits += 1;
    }
}

/// Content-sized widths: header and cell text, 8px padding, dates kept fully visible.
pub fn content_widths(headers: &[String], rows: &[Vec<String>]) -> Vec<f32> {
    let mut widths: Vec<f32> = headers.iter().map(|h| text_width(h) + 16.0).collect();
    for row in rows.iter().take(40) {
        for (i, cell) in row.iter().enumerate() {
            let shown = display_cell(i, cell);
            widths[i] = widths[i].max(text_width(&shown) + 16.0);
        }
    }
    for w in &mut widths {
        *w = w.max(48.0);
        // Snap to the 8px grid.
        *w = (*w / 8.0).ceil() * 8.0;
    }
    widths
}

const PAD: f32 = 8.0;

/// Measure proportional 14pt text width.
pub fn measure_text(ctx: &egui::Context, text: &str) -> f32 {
    ctx.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(text.to_owned(), FontId::proportional(14.0), Color32::WHITE)
            .size()
            .x
    })
}

/// Size columns from real glyph widths plus padding.
pub fn measure_columns(ctx: &egui::Context, headers: &[String], rows: &[Vec<String>]) -> Vec<f32> {
    let mut widths: Vec<f32> = headers.iter().map(|h| measure_text(ctx, h) + PAD * 2.0).collect();
    for row in rows.iter().take(40) {
        for (i, cell) in row.iter().enumerate() {
            widths[i] = widths[i].max(measure_text(ctx, cell) + PAD * 2.0);
        }
    }
    for w in &mut widths {
        *w = ((*w).max(48.0) / 8.0).ceil() * 8.0;
    }
    widths
}

/// Truncate with an ellipsis only when the text would overflow the column.
pub fn fit_text(ctx: &egui::Context, text: &str, width: f32) -> (String, bool) {
    let inner = (width - PAD * 2.0).max(8.0);
    if measure_text(ctx, text) <= inner {
        return (text.to_string(), false);
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let mut shown: String = chars.iter().collect();
        shown.push('…');
        if measure_text(ctx, &shown) <= inner {
            return (shown, true);
        }
    }
    ("…".into(), true)
}

fn text_width(text: &str) -> f32 {
    text.chars().count() as f32 * 8.0
}

pub fn display_cell(_col: usize, text: &str) -> String {
    text.to_string()
}

pub fn apply_keys(session: &mut GridSession, ctx: &egui::Context) {
    let events = ctx.input(|i| i.events.clone());
    for event in events {
        match event {
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                if session.editing {
                    match key {
                        Key::Enter => session.commit_edit(),
                        Key::Escape => session.cancel_edit(),
                        _ => {}
                    }
                    continue;
                }
                match key {
                    Key::ArrowDown => session.move_sel(1, 0),
                    Key::ArrowUp => session.move_sel(-1, 0),
                    Key::ArrowRight | Key::Tab if !modifiers.shift => session.move_sel(0, 1),
                    Key::Tab if modifiers.shift => session.move_sel(0, -1),
                    Key::ArrowLeft => session.move_sel(0, -1),
                    Key::Enter => session.begin_edit(),
                    Key::Escape => session.cancel_edit(),
                    Key::C if modifiers.command || modifiers.ctrl => {
                        let text = session.copy_tsv();
                        ctx.copy_text(text);
                    }
                    _ => {}
                }
            }
            egui::Event::Paste(text) if !session.editing => session.paste_tsv(&text),
            egui::Event::Ime(egui::ImeEvent::Commit(text)) => session.ime_commit(&text),
            egui::Event::Text(text) if session.editing => session.edit_text.push_str(&text),
            _ => {}
        }
    }
}

/// Draw the business grid and return measured column geometry.
pub fn show_grid(
    ui: &mut egui::Ui,
    session: &mut GridSession,
    hover_cell: bool,
    scroll_x: bool,
) -> (Vec<ColumnSnap>, bool, f32, f32, u32) {
    let gap = 8.0;
    let row_h = 24.0;
    let viewport_width = ui.available_width();
    let mut header_lefts = vec![0.0; session.headers.len()];
    let mut cell_lefts = vec![0.0; session.headers.len()];
    let mut overflow = 0u32;
    let clip = ui.clip_rect();

    session.widths = measure_columns(ui.ctx(), &session.headers, &session.rows);
    if session.widths.len() > 1 {
        session.widths[1] = session.widths[1].min(224.0);
    }
    let content_width: f32 = session.widths.iter().sum::<f32>() + gap * (session.widths.len().saturating_sub(1)) as f32;
    let dark = ui.visuals().dark_mode;
    ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
    ui.style_mut().spacing.scroll.bar_width = 16.0;
    if dark {
        ui.visuals_mut().widgets.inactive.bg_fill = Color32::from_rgb(90, 90, 90);
        ui.visuals_mut().extreme_bg_color = Color32::from_rgb(40, 40, 40);
    } else {
        ui.visuals_mut().widgets.inactive.bg_fill = Color32::from_rgb(70, 70, 70);
        ui.visuals_mut().extreme_bg_color = Color32::from_rgb(210, 210, 210);
    }
    let needs_hscroll = content_width > viewport_width + 1.0;
    let visibility = if needs_hscroll {
        egui::scroll_area::ScrollBarVisibility::AlwaysVisible
    } else {
        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
    };

    let mut frozen_header: Option<Rect> = None;
    let mut frozen_rows: Vec<FrozenCell> = Vec::new();
    let mut reveal: Option<(Rect, String)> = None;
    let mut area = egui::ScrollArea::both().id_salt("business-grid");
    if scroll_x {
        area = area.horizontal_scroll_offset(220.0);
    }
    let output = area
        .scroll_bar_visibility(visibility)
        .auto_shrink([false, false])
        .max_height((ui.available_height() - 16.0).max(120.0))
        .show(ui, |ui| {
            ui.set_min_width(content_width);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (c, header) in session.headers.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(Vec2::new(session.widths[c], row_h), Sense::hover());
                    header_lefts[c] = rect.left();
                    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, header));
                    if rect.intersects(clip) && measure_text(ui.ctx(), header) > session.widths[c] - PAD * 2.0 + 1.0 {
                        overflow += 1;
                    }
                    paint_header(ui, rect, header);
                    if c == 0 {
                        frozen_header = Some(rect);
                    }
                }
            });
            for r in 0..session.rows.len() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (c, cell_left) in cell_lefts.iter_mut().enumerate() {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(session.widths[c], row_h), Sense::click());
                        if r == 0 {
                            *cell_left = rect.left();
                        }
                        let full = session.rows[r][c].clone();
                        let (shown, _) = fit_text(ui.ctx(), &full, session.widths[c]);
                        if rect.intersects(clip) && measure_text(ui.ctx(), &shown) > session.widths[c] - PAD * 2.0 + 1.0
                        {
                            overflow += 1;
                        }
                        if c == 0 {
                            frozen_rows.push(FrozenCell {
                                rect,
                                text: full,
                                selected: session.selected_row == r && session.selected_col == 0,
                            });
                        }
                        let frozen_right = ui.clip_rect().left() + session.widths[0];
                        let pointer_x = ui.input(|i| i.pointer.hover_pos()).map(|p| p.x);
                        let allow_hover = hover_allowed(c, rect, frozen_right, pointer_x, scroll_x && needs_hscroll);
                        if let Some(target) = paint_cell(
                            ui,
                            rect,
                            response,
                            session,
                            r,
                            c,
                            hover_cell && allow_hover,
                            allow_hover,
                        ) {
                            reveal = Some(target);
                        }
                    }
                });
            }
        });
    if needs_hscroll && output.state.clamped_offset().x > 1.0 {
        let pin_x = frozen_header
            .map(|rect| rect.left() + output.state.clamped_offset().x)
            .unwrap_or(output.inner_rect.left());
        let painter = ui.painter().with_clip_rect(output.inner_rect);
        if let Some(header) = frozen_header {
            let pinned = Rect::from_min_size(Pos2::new(pin_x, header.top()), Vec2::new(session.widths[0], row_h));
            if pinned.bottom() <= output.inner_rect.bottom() + 0.5 {
                painter.rect_filled(pinned, 0.0, ui.visuals().panel_fill);
                painter.text(
                    Pos2::new(pinned.left() + PAD, pinned.center().y),
                    Align2::LEFT_CENTER,
                    &session.headers[0],
                    FontId::proportional(14.0),
                    ui.visuals().text_color(),
                );
                overflow += overflow_of(
                    pinned,
                    output.inner_rect,
                    measure_text(ui.ctx(), &session.headers[0]),
                    session.widths[0],
                );
            }
        }
        for cell in &frozen_rows {
            let pinned = Rect::from_min_size(Pos2::new(pin_x, cell.rect.top()), Vec2::new(session.widths[0], row_h));
            if pinned.top() >= output.inner_rect.bottom() || pinned.bottom() > output.inner_rect.bottom() + 0.5 {
                continue;
            }
            let pointer_over = ui
                .input(|i| i.pointer.hover_pos())
                .map(|p| pinned.contains(p))
                .unwrap_or(false);
            let fill = if cell.selected {
                ui.visuals().selection.bg_fill
            } else if pointer_over {
                ui.visuals().widgets.hovered.bg_fill
            } else {
                ui.visuals().panel_fill
            };
            painter.rect_filled(pinned, 0.0, fill);
            if cell.selected {
                painter.rect_stroke(pinned, 0.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
            }
            painter.text(
                Pos2::new(pinned.left() + PAD, pinned.center().y),
                Align2::LEFT_CENTER,
                &cell.text,
                FontId::proportional(14.0),
                ui.visuals().text_color(),
            );
            overflow += overflow_of(
                pinned,
                output.inner_rect,
                measure_text(ui.ctx(), &cell.text),
                session.widths[0],
            );
            debug_assert!(pinned.bottom() <= output.inner_rect.bottom() + 0.5);
        }
    }
    if let Some((rect, full)) = reveal {
        let has_frozen = needs_hscroll && output.state.clamped_offset().x > 1.0;
        let frozen_right = output.inner_rect.left() + session.widths[0];
        let tip = paint_reveal(ui, rect, &full, output.inner_rect, has_frozen, frozen_right);
        if tip.left() < output.inner_rect.left() - 1.0 || tip.right() > output.inner_rect.right() + 1.0 {
            overflow += 1;
        }
        let _ = overflow_of(tip, output.inner_rect, 0.0, tip.width());
        #[cfg(test)]
        LAST_REVEAL.with(|slot| *slot.borrow_mut() = Some(tip));
        #[cfg(not(test))]
        let _ = tip;
    } else {
        #[cfg(test)]
        LAST_REVEAL.with(|slot| *slot.borrow_mut() = None);
    }

    let mut columns = Vec::new();
    for c in 0..session.headers.len() {
        let next_gap = if c + 1 < session.headers.len() {
            (header_lefts[c + 1] - (header_lefts[c] + session.widths[c])).abs()
        } else {
            gap
        };
        columns.push(ColumnSnap {
            header: session.headers[c].clone(),
            width: session.widths[c],
            gap_to_next: next_gap,
            header_left: header_lefts[c],
            cell_left: cell_lefts[c],
            align_delta: (header_lefts[c] - cell_lefts[c]).abs(),
        });
    }
    let scrollbar_visible = needs_hscroll && output.content_size.x > output.inner_rect.width() + 1.0;
    (columns, scrollbar_visible, content_width, viewport_width, overflow)
}

#[cfg(test)]
thread_local! {
    static LAST_REVEAL: std::cell::RefCell<Option<Rect>> = const { std::cell::RefCell::new(None) };
}

/// True when a cell may show hover highlight or a hover tooltip.
pub fn hover_allowed(col: usize, rect: Rect, frozen_right: f32, pointer_x: Option<f32>, frozen_active: bool) -> bool {
    if !frozen_active || col == 0 {
        return true;
    }
    if rect.right() <= frozen_right {
        return false;
    }
    if pointer_x.is_some_and(|x| x < frozen_right) {
        return false;
    }
    true
}

/// Clamp a tooltip x so the popup stays inside the visible viewport.
pub fn clamp_tooltip_x(desired: f32, tip_width: f32, min_x: f32, max_right: f32) -> f32 {
    let max_x = (max_right - tip_width).max(min_x);
    desired.clamp(min_x, max_x)
}

/// Count layout overflow for one painted cell.
pub fn overflow_of(rect: Rect, clip: Rect, text_width: f32, col_width: f32) -> u32 {
    let mut count = 0;
    if rect.left() < clip.left() - 1.0
        || rect.right() > clip.right() + 1.0
        || rect.top() < clip.top() - 1.0
        || rect.bottom() > clip.bottom() + 1.0
    {
        count += 1;
    }
    let inner = (col_width - PAD * 2.0).max(0.0);
    if text_width > inner + 1.0 {
        count += 1;
    }
    count
}

fn paint_header(ui: &egui::Ui, rect: Rect, header: &str) {
    ui.painter().text(
        Pos2::new(rect.left() + PAD, rect.center().y),
        Align2::LEFT_CENTER,
        header,
        FontId::proportional(14.0),
        ui.visuals().text_color(),
    );
}

struct FrozenCell {
    rect: Rect,
    text: String,
    selected: bool,
}

fn paint_reveal(ui: &egui::Ui, rect: Rect, full: &str, viewport: Rect, has_frozen: bool, frozen_right: f32) -> Rect {
    let width = measure_text(ui.ctx(), full) + PAD * 2.0;
    let min_x = if has_frozen { frozen_right } else { viewport.left() };
    let x = clamp_tooltip_x(rect.left(), width, min_x, viewport.right());
    let tip = Rect::from_min_size(Pos2::new(x, rect.bottom() + 4.0), Vec2::new(width, 24.0));
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        ui.scope_id().with("cell_reveal_tooltip"),
    ));
    painter.rect_filled(tip, 0.0, ui.visuals().window_fill);
    painter.rect_stroke(
        tip,
        0.0,
        ui.visuals().widgets.active.fg_stroke,
        egui::StrokeKind::Inside,
    );
    painter.text(
        Pos2::new(tip.left() + PAD, tip.center().y),
        Align2::LEFT_CENTER,
        full,
        FontId::proportional(14.0),
        ui.visuals().text_color(),
    );
    tip
}

#[allow(clippy::too_many_arguments)]
fn paint_cell(
    ui: &egui::Ui,
    rect: Rect,
    response: egui::Response,
    session: &mut GridSession,
    r: usize,
    c: usize,
    hover_cell: bool,
    allow_hover: bool,
) -> Option<(Rect, String)> {
    if response.clicked() {
        session.selected_row = r;
        session.selected_col = c;
    }
    let selected = r == session.selected_row && c == session.selected_col;
    let fill = if selected {
        ui.visuals().selection.bg_fill
    } else if allow_hover && (response.hovered() || (hover_cell && r == 0 && c == 1)) {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    if selected {
        ui.painter()
            .rect_stroke(rect, 0.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
    }
    let full = if session.editing && selected {
        session.edit_text.clone()
    } else {
        session.rows[r][c].clone()
    };
    let (shown, truncated) = fit_text(ui.ctx(), &full, rect.width());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &full));
    ui.painter().text(
        Pos2::new(rect.left() + PAD, rect.center().y),
        Align2::LEFT_CENTER,
        &shown,
        FontId::proportional(14.0),
        ui.visuals().text_color(),
    );
    let reveal = truncated && allow_hover && (response.hovered() || selected || (hover_cell && r == 0 && c == 1));
    if reveal { Some((rect, full)) } else { None }
}

#[allow(dead_code)]
fn _rect_marker(_: Rect) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_clipboard_and_ime_edit_the_selected_cell() {
        let mut grid = GridSession::sample(false);
        grid.move_sel(1, 0);
        assert_eq!(grid.selected_row, 1);
        grid.move_sel(0, 1);
        assert_eq!(grid.selected_col, 1);
        grid.begin_edit();
        grid.ime_commit("屋根");
        grid.commit_edit();
        assert!(grid.rows[1][1].contains("屋根"));
        assert_eq!(grid.ime_commits, 1);
        let copied = grid.copy_tsv();
        assert!(copied.contains('\t'));
        grid.rows[1][1] = "old".into();
        grid.paste_tsv("pasted\t2026-12-20");
        assert_eq!(grid.rows[1][1], "pasted");
        assert_eq!(grid.rows[1][2], "2026-12-20");
        grid.begin_edit();
        grid.edit_text = "changed".into();
        grid.cancel_edit();
        assert_eq!(grid.rows[1][1], "pasted");
    }

    #[test]
    fn overflow_of_flags_bounds_and_wide_text() {
        let clip = Rect::from_min_max(Pos2::new(8.0, 8.0), Pos2::new(200.0, 100.0));
        let inside = Rect::from_min_max(Pos2::new(8.0, 8.0), Pos2::new(80.0, 32.0));
        assert_eq!(overflow_of(inside, clip, 40.0, 72.0), 0);
        let outside = Rect::from_min_max(Pos2::new(0.0, 8.0), Pos2::new(80.0, 32.0));
        assert!(overflow_of(outside, clip, 40.0, 72.0) > 0);
        let below = Rect::from_min_max(Pos2::new(8.0, 90.0), Pos2::new(80.0, 120.0));
        assert!(overflow_of(below, clip, 40.0, 72.0) > 0);
        assert!(overflow_of(inside, clip, 80.0, 72.0) > 0);
        let tip = Rect::from_min_size(Pos2::new(-40.0, 40.0), Vec2::new(180.0, 24.0));
        assert!(overflow_of(tip, clip, 0.0, tip.width()) > 0);
    }

    #[test]
    fn frozen_column_hover_does_not_reveal_hidden_cell() {
        let frozen_right = 80.0;
        let hidden = Rect::from_min_max(Pos2::new(-40.0, 40.0), Pos2::new(70.0, 64.0));
        assert!(!hover_allowed(1, hidden, frozen_right, Some(40.0), true));
        let visible = Rect::from_min_max(Pos2::new(40.0, 40.0), Pos2::new(200.0, 64.0));
        assert!(!hover_allowed(1, visible, frozen_right, Some(40.0), true));
        assert!(hover_allowed(1, visible, frozen_right, Some(120.0), true));
        let x = clamp_tooltip_x(-40.0, 180.0, frozen_right, 400.0);
        assert!(x >= frozen_right);
        assert!(x + 180.0 <= 400.0 + 0.1);

        let ctx = egui::Context::default();
        let mut session = GridSession::sample(true);
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1024.0, 768.0))),
            ..Default::default()
        };
        // Two frames so the scroll offset and pointer hover settle.
        for _ in 0..2 {
            input.events = vec![egui::Event::PointerMoved(Pos2::new(40.0, 150.0))];
            let output = ctx.run_ui(input.clone(), |ui| {
                show_grid(ui, &mut session, false, true);
            });
            output.drop_without_applying_deltas();
        }
        let tip = LAST_REVEAL.with(|slot| *slot.borrow());
        assert!(
            tip.is_none(),
            "hovering the frozen Job column must not reveal a hidden description tooltip: {tip:?}"
        );
    }

    #[test]
    fn cell_accesskit_name_is_the_full_text() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let full = "Replace flashing at north parapet and reseal coping";
        let mut session = GridSession::sample(false);
        session.selected_row = 0;
        session.selected_col = 1;
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            show_grid(ui, &mut session, false, false);
        });
        let update = output
            .platform_output
            .accesskit_update
            .clone()
            .expect("accesskit update");
        output.drop_without_applying_deltas();
        let found = update.nodes.iter().any(|(_, node)| node.label() == Some(full));
        assert!(found, "truncated cell must expose the full description");
    }

    #[test]
    fn content_widths_are_not_equal_and_snap_to_8px() {
        let grid = GridSession::sample(false);
        assert!(grid.widths[1] > grid.widths[0]);
        assert!(grid.widths[1] > grid.widths[3]);
        for w in &grid.widths {
            assert_eq!(*w % 8.0, 0.0);
        }
    }
}
