//! Small reusable widgets.

use super::*;

pub(super) fn repo_tab(ui: &mut egui::Ui, name: &str, active: bool) -> (Response, bool) {
    let font = if active { bold_font(12.5) } else { FontId::proportional(12.5) };
    let galley = ui.painter().layout_no_wrap(name.to_string(), font, if active { pal().text } else { pal().muted });
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 64.0, 28.0), Sense::click());
    let p = ui.painter();
    if active {
        p.rect(rect, CornerRadius::ZERO, pal().bg, Stroke::new(1.0_f32, pal().border), StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::ZERO, pal().surface_hi);
    }
    let cy = rect.center().y;
    p.text(pos2(rect.left() + 12.0, cy), Align2::LEFT_CENTER, icon::FOLDER_SIMPLE, FontId::proportional(13.0), pal().faint);
    p.galley(pos2(rect.left() + 31.0, cy - galley.size().y / 2.0), galley, pal().text);
    let cr = Rect::from_center_size(pos2(rect.right() - 15.0, cy), vec2(18.0, 18.0));
    let close = ui.interact(cr, resp.id.with("close"), Sense::click()).on_hover_text("Close tab");
    if close.hovered() {
        p.rect_filled(cr, CornerRadius::ZERO, pal().border_strong);
    }
    if active || resp.hovered() || close.hovered() {
        p.text(cr.center(), Align2::CENTER_CENTER, icon::X, FontId::proportional(11.0), pal().muted);
    }
    (resp, close.clicked())
}

pub(super) fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        // Orange square marker, as on a printed section label.
        let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::ZERO, pal().accent);
        ui.label(RichText::new(text).monospace().size(10.5).color(pal().text));
    });
    ui.add_space(4.0);
}

pub(super) fn list_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).monospace().size(10.5).color(pal().text));
    ui.add_space(6.0);
}

/// Section title with an optional text action on the right; returns true when the action is clicked.
pub(super) fn list_title_action(ui: &mut egui::Ui, text: &str, action: Option<&str>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(text).monospace().size(10.5).color(pal().text));
        if let Some(a) = action {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clicked = ui.add(egui::Button::new(RichText::new(a).size(11.5).color(pal().accent)).frame(false)).clicked();
            });
        }
    });
    ui.add_space(4.0);
    clicked
}

/// File line with a status letter chip; returns (row response, action button clicked).
pub(super) fn file_row(ui: &mut egui::Ui, code: char, path: &str, selected: bool, action: Option<(&str, &str)>) -> (Response, bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::ZERO, pal().file_sel);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::ZERO, pal().row_hover);
    }
    let cy = rect.center().y;
    let shown = if code == '?' { 'A' } else { code };
    let color = code_color(code);
    let chip = Rect::from_center_size(pos2(rect.left() + 16.0, cy), vec2(16.0, 16.0));
    p.rect_filled(chip, CornerRadius::ZERO, mix(color, pal().bg, 0.85));
    p.text(chip.center(), Align2::CENTER_CENTER, shown.to_string(), bold_font(10.0), color);

    let mut right = rect.right() - 4.0;
    let mut btn_clicked = false;
    if let Some((ic, tip)) = action {
        let br = Rect::from_center_size(pos2(right - 11.0, cy), vec2(22.0, 22.0));
        let b = ui.interact(br, resp.id.with("btn"), Sense::click()).on_hover_text(tip);
        if b.hovered() {
            p.rect_filled(br, CornerRadius::ZERO, pal().surface_hi);
        }
        if resp.hovered() || b.hovered() || selected {
            p.text(br.center(), Align2::CENTER_CENTER, ic, FontId::proportional(13.0), pal().muted);
        }
        btn_clicked = b.clicked();
        right = br.left() - 4.0;
    }
    let tr = Rect::from_min_max(pos2(chip.right() + 8.0, rect.top()), pos2(right, rect.bottom()));
    ui.painter_at(tr).text(pos2(tr.left(), cy), Align2::LEFT_CENTER, path, FontId::proportional(13.0), pal().text);
    (resp.on_hover_text(path), btn_clicked)
}

/// Toolbar button: icon above a small label, optional count badge.
pub(super) fn tool_button(ui: &mut egui::Ui, rect: Rect, label: &str, ic: &str, badge: Option<u32>, enabled: bool, busy: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(rect, Id::new(("tool", label)), sense);
    let p = ui.painter();
    if enabled && resp.hovered() {
        p.rect_filled(rect.shrink(2.0), CornerRadius::ZERO, pal().surface);
    }
    let color = if enabled { pal().icon } else { pal().border_strong };
    let icon_pos = pos2(rect.center().x, rect.top() + 14.0);
    if busy {
        let t = ui.input(|i| i.time) as f32;
        let a = t * 6.0;
        let r = 6.0;
        p.circle_stroke(icon_pos, r, Stroke::new(1.6_f32, pal().border));
        let pts: Vec<_> = (0..12).map(|k| {
            let ang = a + k as f32 * 0.13;
            icon_pos + vec2(ang.cos(), ang.sin()) * r
        }).collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.6_f32, pal().accent)));
        ui.ctx().request_repaint();
    } else {
        p.text(icon_pos, Align2::CENTER_CENTER, ic, FontId::proportional(19.0), color);
    }
    p.text(pos2(rect.center().x, rect.bottom() - 8.0), Align2::CENTER_CENTER, label, FontId::proportional(11.5), if enabled { pal().muted } else { pal().border_strong });
    if let Some(n) = badge {
        let c = pos2(rect.center().x + 13.0, rect.top() + 6.0);
        p.circle_filled(c, 7.5, pal().faint);
        p.text(c, Align2::CENTER_CENTER, n.to_string(), bold_font(9.5), pal().on_accent);
    }
    resp
}

pub(super) fn icon_button_at(ui: &mut egui::Ui, rect: Rect, id: &str, ic: &str, active: bool) -> Response {
    let resp = ui.interact(rect, Id::new(id), Sense::click());
    let p = ui.painter();
    if resp.hovered() || active {
        p.rect_filled(rect, CornerRadius::ZERO, pal().surface_hi);
    }
    p.text(rect.center(), Align2::CENTER_CENTER, ic, FontId::proportional(16.0), pal().icon_soft);
    resp
}

pub(super) fn icon_button(ui: &mut egui::Ui, ic: &str, active: bool) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 26.0), Sense::hover());
    icon_button_at(ui, rect, &format!("icon_{ic}_{:?}", rect.min), ic, active)
}

pub(super) fn round_button(ui: &mut egui::Ui, ic: &str, fill: Color32, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    let fill = if enabled { fill } else { pal().surface_hi };
    let fill = if enabled && resp.hovered() { mix(fill, Color32::BLACK, 0.12) } else { fill };
    ui.painter().circle_filled(rect.center(), 14.0, fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, ic, bold_font(14.0), if enabled { pal().on_accent } else { pal().faint });
    resp
}

pub(super) fn tab_button(ui: &mut egui::Ui, label: &str, selected: bool) -> Response {
    let text = if selected { bold(label).color(pal().text) } else { RichText::new(label).color(pal().muted) };
    ui.add(egui::Button::new(text.size(13.5)).fill(if selected { pal().surface_hi } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).corner_radius(0))
}

/// Maps a saved value back to its option (unknown values fall back to the first option).
pub(super) fn pick(options: &[(&'static str, &'static str)], v: &str) -> &'static str {
    options.iter().find(|(k, _)| *k == v).unwrap_or(&options[0]).0
}

pub(super) fn combo(ui: &mut egui::Ui, id: &str, value: &mut &'static str, options: &[(&'static str, &'static str)]) {
    let current = options.iter().find(|(v, _)| v == value).map(|(_, l)| *l).unwrap_or("");
    egui::ComboBox::from_id_salt(id).selected_text(RichText::new(current).size(12.0).color(pal().muted)).icon(chevron).show_ui(ui, |ui| {
        for (v, label) in options {
            ui.selectable_value(value, *v, *label);
        }
    });
}

fn chevron(ui: &egui::Ui, rect: Rect, _: &egui::style::WidgetVisuals, _open: bool, _: egui::AboveOrBelow) {
    let c = rect.center();
    let pts = vec![pos2(c.x - 3.5, c.y - 1.5), pos2(c.x, c.y + 2.0), pos2(c.x + 3.5, c.y - 1.5)];
    ui.painter().add(egui::Shape::line(pts, Stroke::new(1.5_f32, pal().muted)));
}

/// Lets an empty strip of the window act as the (hidden) titlebar.
pub(super) fn drag_window(ui: &mut egui::Ui, rect: Rect, id: &str) {
    let r = ui.interact(rect, Id::new(id), Sense::click_and_drag());
    if r.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if r.double_clicked() {
        let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
    }
}

/// Toggle chip: bordered, filled when on.
pub(super) fn chip(ui: &mut egui::Ui, label: &str, on: bool) -> Response {
    let text = RichText::new(label).size(12.5).color(if on { pal().accent } else { pal().text });
    let stroke = Stroke::new(1.0_f32, if on { pal().accent } else { pal().border_strong });
    ui.add(egui::Button::new(text).fill(if on { pal().file_sel } else { pal().bg }).stroke(stroke).corner_radius(0))
}

/// Single-line text field with room around the text.
pub(super) fn field(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).margin(vec2(8.0, 5.0))
}
