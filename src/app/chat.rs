//! Claude Code chat panel.

use super::*;

pub(super) fn chat_item(ui: &mut egui::Ui, item: &Item) {
    match item {
        Item::User(t) => {
            egui::Frame::new().fill(pal().surface).corner_radius(10).inner_margin(Margin::symmetric(12, 9)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(t).color(pal().text));
            });
        }
        Item::Assistant(t) => markdownish(ui, t),
        Item::Tool { id, name, summary, result } => {
            let (ic, color) = match result {
                Some((_, true)) => (icon::WARNING, pal().red),
                Some(_) => (icon::CHECK, pal().muted),
                None => (icon::CIRCLE, pal().amber),
            };
            let header = RichText::new(format!("{ic}  {name}  {summary}")).size(12.0).color(color);
            match result {
                Some((out, _)) if !out.trim().is_empty() => {
                    egui::CollapsingHeader::new(header).id_salt(id).show(ui, |ui| {
                        egui::Frame::new().fill(pal().code_bg).corner_radius(6).inner_margin(8).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(out).monospace().size(11.5).color(pal().muted));
                        });
                    });
                }
                _ => {
                    ui.horizontal(|ui| {
                        if result.is_none() {
                            ui.spinner();
                        }
                        ui.label(header);
                    });
                }
            }
        }
        Item::Info(t) => {
            ui.label(RichText::new(t).italics().color(pal().faint));
        }
        Item::Error(t) => {
            egui::Frame::new().fill(pal().err_bg).corner_radius(8).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(t).color(pal().red));
            });
        }
    }
}

/// Plain text with fenced code blocks rendered as monospace boxes.
pub(super) fn markdownish(ui: &mut egui::Ui, text: &str) {
    let mut code = false;
    let mut buf = String::new();
    let flush = |ui: &mut egui::Ui, buf: &str, code: bool| {
        let t = buf.trim_matches('\n');
        if t.trim().is_empty() {
            return;
        }
        if code {
            egui::Frame::new().fill(pal().code_bg).stroke(Stroke::new(1.0_f32, pal().border)).corner_radius(8).inner_margin(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(t).monospace().size(12.0).color(pal().text));
            });
        } else {
            ui.label(RichText::new(t).color(pal().text));
        }
    };
    for line in text.split('\n') {
        if line.trim_start().starts_with("```") {
            flush(ui, &buf, code);
            buf.clear();
            code = !code;
            continue;
        }
        buf.push_str(line);
        buf.push('\n');
    }
    flush(ui, &buf, code);
}

impl App {
    pub(super) fn chat_panel(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        egui::SidePanel::right("chat")
            .resizable(true)
            .default_width(420.0)
            .min_width(320.0)
            .frame(egui::Frame::new().fill(pal().bg).stroke(Stroke::new(1.0_f32, pal().border)))
            .show(ctx, |ui| {
                egui::TopBottomPanel::top("chat_head")
                    .exact_height(TOOLBAR_H)
                    .frame(egui::Frame::new().inner_margin(Margin::symmetric(14, 0)).stroke(Stroke::new(1.0_f32, pal().border)))
                    .show_inside(ui, |ui| {
                        drag_window(ui, ui.max_rect(), "chat_drag");
                        ui.horizontal_centered(|ui| {
                            ui.label(RichText::new(icon::SPARKLE).size(16.0).color(pal().accent));
                            ui.label(bold("Claude Code").size(14.0).color(pal().text));
                            if let Some(s) = &self.session {
                                ui.label(RichText::new(&s[..8.min(s.len())]).monospace().size(11.0).color(pal().faint)).on_hover_text(s);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, icon::X, false).on_hover_text("Close").clicked() {
                                    acts.push(Act::ToggleChat);
                                }
                                if icon_button(ui, icon::PLUS, false).on_hover_text("New chat").clicked() {
                                    acts.push(Act::NewChat);
                                }
                                if self.cost > 0.0 {
                                    ui.label(RichText::new(format!("${:.3}", self.cost)).size(11.5).color(pal().faint));
                                }
                            });
                        });
                    });

                egui::TopBottomPanel::bottom("chat_input").frame(egui::Frame::new().inner_margin(12)).show_inside(ui, |ui| {
                    egui::Frame::new()
                        .fill(pal().bg)
                        .stroke(Stroke::new(1.0_f32, pal().border_strong))
                        .corner_radius(10)
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            let id = Id::new("chat_input");
                            // Enter sends, Shift+Enter inserts a newline.
                            let focused = ui.ctx().memory(|m| m.has_focus(id));
                            if focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                                acts.push(Act::Send);
                            }
                            ui.add(
                                egui::TextEdit::multiline(&mut self.input)
                                    .id(id)
                                    .frame(false)
                                    .hint_text("Ask Claude to change, explain or fix something…")
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY),
                            );
                            ui.horizontal(|ui| {
                                let (model, mode) = (self.model, self.mode);
                                combo(ui, "model", &mut self.model, &MODELS);
                                combo(ui, "mode", &mut self.mode, &MODES);
                                if (model, mode) != (self.model, self.mode) {
                                    // Remembered as the profile's default.
                                    let (model, mode) = (self.model.to_string(), self.mode.to_string());
                                    let c = &mut self.profile_mut().claude;
                                    (c.model, c.mode) = (model, mode);
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if self.running.is_some() {
                                        if round_button(ui, icon::STOP, pal().text, true).on_hover_text("Stop").clicked() {
                                            acts.push(Act::Stop);
                                        }
                                        ui.spinner();
                                    } else {
                                        let can = !self.input.trim().is_empty();
                                        if round_button(ui, icon::ARROW_UP, pal().accent, can).on_hover_text("Send (Enter)").clicked() && can {
                                            acts.push(Act::Send);
                                        }
                                    }
                                });
                            });
                        });
                });

                egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(Margin::symmetric(14, 10))).show_inside(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("chat_scroll").auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                        if self.chat.is_empty() {
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new(icon::SPARKLE).size(28.0).color(pal().border_strong));
                                ui.add_space(6.0);
                                ui.label(RichText::new("Claude Code works in the open repository.").color(pal().muted));
                                ui.label(RichText::new("The permission mode decides what it may do without asking.").size(12.0).color(pal().faint));
                            });
                        }
                        for item in &self.chat {
                            chat_item(ui, item);
                            ui.add_space(8.0);
                        }
                    });
                });
            });
    }
}
