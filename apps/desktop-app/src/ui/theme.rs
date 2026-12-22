//! Desktop design system: surfaces, type, buttons, inputs, tables, and empty states.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Sense, Stroke, TextStyle, Ui, Vec2,
};

/// Light body text. Contrast against `LIGHT_BG` is at least 4.5:1.
pub const LIGHT_TEXT: Color32 = Color32::from_rgb(24, 32, 44);
/// Light canvas.
pub const LIGHT_BG: Color32 = Color32::from_rgb(245, 247, 250);
/// Dark body text.
pub const DARK_TEXT: Color32 = Color32::from_rgb(232, 236, 242);
/// Dark canvas.
pub const DARK_BG: Color32 = Color32::from_rgb(18, 21, 26);

/// Resolved palette for the active theme.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// True when the dark theme is active.
    #[allow(dead_code)]
    pub dark: bool,
    /// Main canvas.
    pub bg_canvas: Color32,
    /// Sidebar surface.
    pub bg_sidebar: Color32,
    /// Card / table surface.
    pub bg_card: Color32,
    /// Table header row.
    pub bg_header: Color32,
    /// Hairline border.
    pub border: Color32,
    /// Primary text.
    pub text: Color32,
    /// Secondary text, still WCAG AA on canvas and card.
    pub muted: Color32,
    /// Accent fill.
    pub accent: Color32,
    /// Accent text and icon strokes on canvas, card, sidebar, and accent_soft.
    pub accent_text: Color32,
    /// Soft accent wash for active nav.
    pub accent_soft: Color32,
    /// Destructive fill.
    pub danger: Color32,
    /// Input fill.
    pub input_fill: Color32,
    /// Hover wash.
    pub hover: Color32,
    /// Zebra row.
    #[allow(dead_code)]
    pub zebra: Color32,
    /// Today highlight.
    pub today: Color32,
}

impl Palette {
    /// Build the palette for light or dark mode.
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg_canvas: DARK_BG,
                bg_sidebar: Color32::from_rgb(23, 27, 34),
                bg_card: Color32::from_rgb(29, 34, 43),
                bg_header: Color32::from_rgb(36, 43, 54),
                border: Color32::from_rgb(45, 53, 66),
                text: DARK_TEXT,
                muted: Color32::from_rgb(168, 176, 188),
                accent: Color32::from_rgb(29, 78, 216),
                accent_text: Color32::from_rgb(0x93, 0xC5, 0xFD),
                accent_soft: Color32::from_rgb(30, 58, 95),
                danger: Color32::from_rgb(220, 38, 38),
                input_fill: Color32::from_rgb(24, 29, 37),
                hover: Color32::from_rgb(38, 45, 56),
                zebra: Color32::from_rgb(33, 39, 49),
                today: Color32::from_rgb(37, 64, 104),
            }
        } else {
            Self {
                dark: false,
                bg_canvas: LIGHT_BG,
                bg_sidebar: Color32::from_rgb(236, 239, 244),
                bg_card: Color32::from_rgb(255, 255, 255),
                bg_header: Color32::from_rgb(241, 244, 248),
                border: Color32::from_rgb(220, 225, 232),
                text: LIGHT_TEXT,
                muted: Color32::from_rgb(71, 85, 105),
                accent: Color32::from_rgb(37, 99, 235),
                accent_text: Color32::from_rgb(0x1D, 0x4E, 0xD8),
                accent_soft: Color32::from_rgb(219, 234, 254),
                danger: Color32::from_rgb(220, 38, 38),
                input_fill: Color32::from_rgb(255, 255, 255),
                hover: Color32::from_rgb(226, 232, 240),
                zebra: Color32::from_rgb(248, 250, 252),
                today: Color32::from_rgb(219, 234, 254),
            }
        }
    }
}

/// Apply visuals, type scale, and spacing for the shell.
pub fn apply(ctx: &egui::Context, dark: bool, ui_scale: f32) {
    let palette = Palette::new(dark);
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.widgets.hovered.expansion = 0.0;
    visuals.widgets.active.expansion = 0.0;
    visuals.widgets.open.expansion = 0.0;
    visuals.widgets.inactive.expansion = 0.0;
    visuals.override_text_color = Some(palette.text);
    visuals.panel_fill = palette.bg_canvas;
    visuals.window_fill = palette.bg_card;
    visuals.extreme_bg_color = palette.input_fill;
    visuals.faint_bg_color = palette.bg_header;
    visuals.widgets.inactive.bg_fill = palette.input_fill;
    visuals.widgets.inactive.weak_bg_fill = palette.bg_card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.hovered.bg_fill = palette.hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.active.bg_stroke = Stroke::new(2.0, palette.accent);
    visuals.widgets.open.bg_stroke = Stroke::new(2.0, palette.accent);
    visuals.selection.bg_fill = palette.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent_text);
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.interact_size = Vec2::new(40.0, 32.0);
    style.spacing.window_margin = Margin::same(12);
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(23.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(13.5, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::new(13.5, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace));
    ctx.set_global_style(style);
    ctx.enable_accesskit();
    ctx.set_zoom_factor(ui_scale.max(0.5));
}

/// Draw children inside a bordered card.
pub fn card<R>(ui: &mut Ui, palette: Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    card_frame(palette).show(ui, add).inner
}

/// Card frame used by tables, KPI tiles, and empty states.
pub fn card_frame(palette: Palette) -> Frame {
    Frame::new()
        .fill(palette.bg_card)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(16))
}

/// Page title, 22-24px.
pub fn page_title(ui: &mut Ui, text: &str) -> egui::Response {
    ui.label(RichText::new(text).size(23.0).strong().color(ui.visuals().text_color()))
}

/// Section or card title, 15-16px.
pub fn section_title(ui: &mut Ui, text: &str) -> egui::Response {
    ui.label(RichText::new(text).size(15.5).strong())
}

/// Muted metadata, 12px.
pub fn muted(ui: &mut Ui, palette: Palette, text: &str) -> egui::Response {
    ui.label(RichText::new(text).size(12.0).color(palette.muted))
}

/// Primary call to action.
pub fn primary_button(ui: &mut Ui, palette: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
            .fill(palette.accent)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

/// Secondary button with a visible border.
pub fn secondary_button(ui: &mut Ui, palette: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(palette.text))
            .fill(palette.bg_card)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

/// Ghost button with hover tint only.
pub fn ghost_button(ui: &mut Ui, palette: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(palette.text))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 32.0)),
    )
}

/// Destructive action.
pub fn destructive_button(ui: &mut Ui, palette: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
            .fill(palette.danger)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

/// Single-line field with a 32px height and visible border.
pub fn text_field(ui: &mut Ui, palette: Palette, value: &mut String, hint: &str) -> egui::Response {
    let focused = ui.memory(|m| m.focused().is_some());
    let _ = focused;
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(ui.available_width().clamp(160.0, 420.0))
            .min_size(Vec2::new(0.0, 32.0))
            .background_color(palette.input_fill)
            .margin(Margin::symmetric(10, 6)),
    )
}

/// Compact single-line field with an explicit width.
pub fn text_field_width(ui: &mut Ui, palette: Palette, value: &mut String, hint: &str, width: f32) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(width)
            .min_size(Vec2::new(width, 32.0))
            .background_color(palette.input_fill)
            .margin(Margin::symmetric(10, 6)),
    )
}

/// Centered empty-state card with one primary action.
pub fn empty_state(ui: &mut Ui, palette: Palette, title: &str, body: &str, cta: &str) -> bool {
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.add_space(24.0);
        card_frame(palette).show(ui, |ui| {
            ui.set_max_width(440.0);
            ui.vertical_centered(|ui| {
                section_title(ui, title);
                ui.add_space(6.0);
                muted(ui, palette, body);
                ui.add_space(12.0);
                if primary_button(ui, palette, cta).clicked() {
                    clicked = true;
                }
            });
        });
    });
    clicked
}

/// Semantic status colors.
pub fn status_colors(palette: Palette, status: &str) -> (Color32, Color32) {
    let key = status.to_ascii_lowercase();
    if key.contains("overdue") || key.contains("alert") || key.contains("cancel") {
        (Color32::from_rgb(254, 226, 226), Color32::from_rgb(153, 27, 27))
    } else if key.contains("complete") || key.contains("paid") || key.contains("approved") {
        (Color32::from_rgb(220, 252, 231), Color32::from_rgb(22, 101, 52))
    } else if key.contains("progress") || key.contains("pending") {
        (Color32::from_rgb(254, 243, 199), Color32::from_rgb(146, 64, 14))
    } else if key.contains("schedul") {
        (Color32::from_rgb(224, 231, 255), Color32::from_rgb(55, 48, 163))
    } else if key.contains("lead") || key.contains("draft") || key.contains("open") {
        (Color32::from_rgb(219, 234, 254), Color32::from_rgb(30, 64, 175))
    } else {
        (palette.bg_header, palette.text)
    }
}

/// True when a table column should render as a status pill.
pub fn is_status_column(header: &str) -> bool {
    header.eq_ignore_ascii_case("Status")
}

/// Paint a tinted table header band.
pub fn paint_header_band(ui: &mut Ui, palette: Palette, height: f32) {
    let rect = egui::Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), height));
    ui.painter().rect_filled(rect, 4.0, palette.bg_header);
}

/// Status pill sized to a table cell.
pub fn status_cell(ui: &mut Ui, palette: Palette, width: f32, status: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::click());
    let (bg, fg) = status_colors(palette, status);
    let pill_w = (text_width_approx(status) + 16.0).min(width - 4.0).max(48.0);
    let pill = egui::Rect::from_center_size(
        egui::pos2(rect.left() + pill_w / 2.0 + 2.0, rect.center().y),
        Vec2::new(pill_w, 22.0),
    );
    ui.painter().rect_filled(pill, 11.0, bg);
    ui.painter().text(
        pill.center(),
        egui::Align2::CENTER_CENTER,
        status,
        FontId::new(12.0, FontFamily::Proportional),
        fg,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, status));
    response
}

/// Rounded status pill.
pub fn status_pill(ui: &mut Ui, palette: Palette, status: &str) -> egui::Response {
    let (bg, fg) = status_colors(palette, status);
    let galley_w = text_width_approx(status) + 16.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(galley_w.max(48.0), 22.0), Sense::hover());
    ui.painter().rect_filled(rect, 11.0, bg);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        status,
        FontId::new(12.0, FontFamily::Proportional),
        fg,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, status));
    response
}

fn text_width_approx(text: &str) -> f32 {
    text.chars().count() as f32 * 7.0
}

/// Painter-drawn 16px nav icon. Avoids font glyphs that can render as tofu.
pub fn nav_icon(ui: &mut Ui, palette: Palette, kind: Icon, active: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    let color = if active { palette.accent_text } else { palette.muted };
    let painter = ui.painter();
    let c = rect.center();
    match kind {
        Icon::Dashboard => {
            painter.rect_stroke(
                egui::Rect::from_center_size(c, Vec2::splat(12.0)),
                2.0,
                Stroke::new(1.4, color),
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [egui::pos2(c.x - 6.0, c.y), egui::pos2(c.x + 6.0, c.y)],
                Stroke::new(1.4, color),
            );
            painter.line_segment(
                [egui::pos2(c.x, c.y - 6.0), egui::pos2(c.x, c.y + 6.0)],
                Stroke::new(1.4, color),
            );
        }
        Icon::Tasks => {
            painter.rect_stroke(
                egui::Rect::from_center_size(c, Vec2::new(11.0, 13.0)),
                2.0,
                Stroke::new(1.4, color),
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [egui::pos2(c.x - 3.0, c.y), egui::pos2(c.x - 1.0, c.y + 3.0)],
                Stroke::new(1.4, color),
            );
            painter.line_segment(
                [egui::pos2(c.x - 1.0, c.y + 3.0), egui::pos2(c.x + 4.0, c.y - 3.0)],
                Stroke::new(1.4, color),
            );
        }
        Icon::Inbox => {
            painter.rect_stroke(
                egui::Rect::from_center_size(c, Vec2::new(13.0, 10.0)),
                2.0,
                Stroke::new(1.4, color),
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [egui::pos2(c.x - 6.0, c.y - 1.0), egui::pos2(c.x, c.y + 3.0)],
                Stroke::new(1.4, color),
            );
            painter.line_segment(
                [egui::pos2(c.x + 6.0, c.y - 1.0), egui::pos2(c.x, c.y + 3.0)],
                Stroke::new(1.4, color),
            );
        }
        Icon::People => {
            painter.circle_stroke(egui::pos2(c.x, c.y - 3.0), 3.0, Stroke::new(1.4, color));
            painter.line_segment(
                [egui::pos2(c.x - 5.0, c.y + 6.0), egui::pos2(c.x + 5.0, c.y + 6.0)],
                Stroke::new(1.4, color),
            );
        }
        Icon::Doc => {
            painter.rect_stroke(
                egui::Rect::from_center_size(c, Vec2::new(10.0, 13.0)),
                1.5,
                Stroke::new(1.4, color),
                egui::StrokeKind::Middle,
            );
        }
        Icon::Jobs => {
            painter.rect_stroke(
                egui::Rect::from_center_size(egui::pos2(c.x, c.y + 1.0), Vec2::new(13.0, 9.0)),
                1.5,
                Stroke::new(1.4, color),
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [egui::pos2(c.x - 3.0, c.y - 4.0), egui::pos2(c.x + 3.0, c.y - 4.0)],
                Stroke::new(1.4, color),
            );
        }
        Icon::Calendar => {
            painter.rect_stroke(
                egui::Rect::from_center_size(c, Vec2::splat(12.0)),
                2.0,
                Stroke::new(1.4, color),
                egui::StrokeKind::Middle,
            );
            painter.line_segment(
                [egui::pos2(c.x - 6.0, c.y - 2.0), egui::pos2(c.x + 6.0, c.y - 2.0)],
                Stroke::new(1.4, color),
            );
        }
        Icon::Money => {
            painter.circle_stroke(c, 6.0, Stroke::new(1.4, color));
            painter.line_segment(
                [egui::pos2(c.x, c.y - 3.5), egui::pos2(c.x, c.y + 3.5)],
                Stroke::new(1.4, color),
            );
        }
        Icon::Tools => {
            painter.circle_stroke(c, 3.0, Stroke::new(1.4, color));
            painter.circle_stroke(c, 6.5, Stroke::new(1.4, color));
        }
        Icon::Settings => {
            painter.circle_stroke(c, 3.2, Stroke::new(1.4, color));
            painter.circle_stroke(c, 6.2, Stroke::new(1.4, color));
        }
    }
}

/// Sidebar icon kind.
#[derive(Clone, Copy, Debug)]
pub enum Icon {
    /// Overview.
    Dashboard,
    /// Tasks.
    Tasks,
    /// Inbox.
    Inbox,
    /// People.
    People,
    /// Documents.
    Doc,
    /// Jobs.
    Jobs,
    /// Calendar.
    Calendar,
    /// Money.
    Money,
    /// Tools.
    Tools,
    /// Settings.
    Settings,
}

/// Contrast helper used by tests.
#[cfg(test)]
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let l1 = rel_lum(a);
    let l2 = rel_lum(b);
    let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
fn rel_lum(color: Color32) -> f32 {
    fn chan(v: u8) -> f32 {
        let c = f32::from(v) / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * chan(color.r()) + 0.7152 * chan(color.g()) + 0.0722 * chan(color.b())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_contrast_meets_wcag_aa() {
        for dark in [false, true] {
            let p = Palette::new(dark);
            assert!(contrast_ratio(p.text, p.bg_canvas) >= 4.5, "canvas {dark}");
            assert!(contrast_ratio(p.text, p.bg_card) >= 4.5, "card {dark}");
            assert!(contrast_ratio(p.text, p.bg_sidebar) >= 4.5, "sidebar {dark}");
            assert!(contrast_ratio(p.muted, p.bg_canvas) >= 4.5, "muted canvas {dark}");
            assert!(contrast_ratio(p.muted, p.bg_card) >= 4.5, "muted card {dark}");
            assert!(contrast_ratio(Color32::WHITE, p.accent) >= 4.5, "cta {dark}");
            assert!(
                contrast_ratio(p.accent_text, p.accent_soft) >= 4.5,
                "accent text on soft {dark}"
            );
            assert!(
                contrast_ratio(p.accent_text, p.bg_canvas) >= 4.5,
                "accent text on canvas {dark}"
            );
            assert!(
                contrast_ratio(p.accent_text, p.bg_card) >= 4.5,
                "accent text on card {dark}"
            );
            assert!(
                contrast_ratio(p.accent_text, p.bg_sidebar) >= 4.5,
                "accent text on sidebar {dark}"
            );
            assert!(contrast_ratio(p.border, p.bg_canvas) >= 1.2, "border visible {dark}");
        }
    }
}
