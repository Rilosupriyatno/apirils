//! Look and feel: one quiet palette for light and dark mode, plus the few custom widgets
//! (tabs, primary/danger buttons, notices) the screens share.
use crate::model::Method;
use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, RichText, Stroke, TextStyle, Vec2};

const ACCENT: Color32 = Color32::from_rgb(47, 111, 235);
const DANGER: Color32 = Color32::from_rgb(200, 58, 58);

pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        // A steady cursor: blinking repaints the whole window twice a second while a text
        // field is focused, which is most of the time in an API client.
        style.visuals.text_cursor.blink = false;

        style.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
        style.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
        style.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));
        style.text_styles.insert(TextStyle::Small, FontId::proportional(11.5));
        style.text_styles.insert(TextStyle::Heading, FontId::proportional(18.0));

        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(8.0, 6.0);
        s.button_padding = Vec2::new(10.0, 4.0);
        s.interact_size.y = 24.0;
        s.window_margin = Margin::same(16);
        s.menu_margin = Margin::same(6);

        let v = &mut style.visuals;
        let dark = v.dark_mode;
        let (panel, field, line, hover, text) = if dark {
            (rgb(30, 31, 34), rgb(22, 23, 25), rgb(52, 54, 59), rgb(44, 46, 51), rgb(222, 223, 226))
        } else {
            (rgb(247, 247, 245), rgb(255, 255, 255), rgb(218, 218, 214), rgb(234, 234, 230), rgb(36, 37, 40))
        };
        v.panel_fill = panel;
        v.window_fill = panel;
        v.extreme_bg_color = field;
        v.text_edit_bg_color = Some(field);
        v.faint_bg_color = if dark { rgb(34, 35, 39) } else { rgb(241, 241, 238) };
        v.window_stroke = Stroke::new(1.0, line);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.selection.bg_fill = if dark { rgb(38, 72, 130) } else { rgb(205, 222, 250) };
        v.selection.stroke = Stroke::new(1.0, if dark { rgb(150, 185, 245) } else { ACCENT });
        v.hyperlink_color = ACCENT;
        v.warn_fg_color = rgb(214, 140, 30);
        v.error_fg_color = DANGER;

        let w = &mut v.widgets;
        for wv in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            wv.corner_radius = CornerRadius::same(6);
            wv.expansion = 0.0;
        }
        w.noninteractive.bg_fill = panel;
        w.noninteractive.bg_stroke = Stroke::new(1.0, line);
        w.noninteractive.fg_stroke = Stroke::new(1.0, text);
        w.inactive.weak_bg_fill = if dark { rgb(40, 42, 46) } else { rgb(236, 236, 232) };
        w.inactive.bg_fill = w.inactive.weak_bg_fill;
        w.inactive.bg_stroke = Stroke::new(1.0, line);
        w.inactive.fg_stroke = Stroke::new(1.0, text);
        w.hovered.weak_bg_fill = hover;
        w.hovered.bg_fill = hover;
        w.hovered.bg_stroke = Stroke::new(1.0, if dark { rgb(80, 83, 90) } else { rgb(190, 190, 185) });
        w.hovered.fg_stroke = Stroke::new(1.0, text);
        w.active.weak_bg_fill = hover;
        w.active.bg_fill = hover;
        w.active.bg_stroke = Stroke::new(1.0, ACCENT);
        w.active.fg_stroke = Stroke::new(1.0, text);
        w.open.weak_bg_fill = hover;
        w.open.bg_stroke = Stroke::new(1.0, line);
    });
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Text color for each HTTP method, the convention most API tools share.
pub fn method_color(m: Method, dark: bool) -> Color32 {
    let (d, l) = match m {
        Method::Get => (rgb(92, 190, 120), rgb(30, 135, 70)),
        Method::Post => (rgb(232, 170, 70), rgb(180, 110, 0)),
        Method::Put => (rgb(100, 160, 240), rgb(30, 100, 200)),
        Method::Patch => (rgb(180, 140, 230), rgb(120, 70, 190)),
        Method::Delete => (rgb(235, 100, 100), rgb(190, 40, 40)),
        Method::Head | Method::Options => (rgb(150, 155, 165), rgb(100, 105, 115)),
    };
    if dark { d } else { l }
}

pub fn method_text(ui: &egui::Ui, m: Method) -> RichText {
    RichText::new(m.as_str()).monospace().strong().color(method_color(m, ui.visuals().dark_mode))
}

/// The one button per screen that does the main thing (Send, Simpan).
pub fn primary_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).strong().color(Color32::WHITE)).fill(ACCENT).stroke(Stroke::NONE)
}

pub fn danger_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).strong().color(Color32::WHITE)).fill(DANGER).stroke(Stroke::NONE)
}

/// A flat tab with an underline when active. Returns true when clicked.
pub fn tab(ui: &mut egui::Ui, selected: bool, label: &str) -> bool {
    let color = if selected { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() };
    let text = RichText::new(label).color(color);
    let r = ui.add(egui::Button::new(text).frame(false).selected(selected));
    if selected {
        let rect = r.rect;
        let y = rect.bottom() + 3.0;
        ui.painter().line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], Stroke::new(2.0, ACCENT));
    } else if r.hovered() {
        let rect = r.rect;
        let y = rect.bottom() + 3.0;
        ui.painter().line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], Stroke::new(2.0, ui.visuals().widgets.hovered.bg_stroke.color));
    }
    r.clicked()
}

/// A row of tabs bound to `value`, followed by a hairline.
pub fn tab_bar<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, String)], right: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for (v, label) in items {
            if tab(ui, *value == *v, label) {
                *value = *v;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    ui.add_space(2.0);
    ui.separator();
}

#[derive(Clone, Copy)]
pub enum Tone {
    Warn,
    Error,
    Info,
}

/// A tinted box with a colored left edge, for messages the user should not miss.
pub fn notice<R>(ui: &mut egui::Ui, tone: Tone, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let dark = ui.visuals().dark_mode;
    let edge = match tone {
        Tone::Warn => ui.visuals().warn_fg_color,
        Tone::Error => ui.visuals().error_fg_color,
        Tone::Info => ACCENT,
    };
    let fill = edge.gamma_multiply(if dark { 0.14 } else { 0.10 });
    let inner = egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin { left: 12, right: 10, top: 7, bottom: 7 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    let r = inner.response.rect;
    ui.painter().line_segment([r.left_top() + egui::vec2(1.5, 3.0), r.left_bottom() + egui::vec2(1.5, -3.0)], Stroke::new(3.0, edge));
    inner.inner
}

/// A small rounded label with a solid background (status codes).
pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.18))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).strong().color(color));
        });
}

/// Centered hint for a pane with nothing in it yet.
pub fn empty_state(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.3).max(16.0));
        ui.label(RichText::new(title).size(15.0).color(ui.visuals().text_color()));
        ui.add_space(2.0);
        ui.weak(hint);
    });
}
