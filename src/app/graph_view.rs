//! Commit graph: rows, lanes, ref badges.

use super::*;

/// Ref badge; returns the x where it ends.
#[allow(clippy::too_many_arguments)]
pub(super) fn badge(p: &egui::Painter, x: f32, cy: f32, label: &str, ic: Option<&str>, dot: bool, fill: Color32, stroke: Color32, fg: Color32) -> f32 {
    let g = p.layout_no_wrap(label.to_string(), bold_font(12.0), fg);
    let lead = if ic.is_some() { 24.0 } else if dot { 16.0 } else { 7.0 };
    let r = Rect::from_min_size(pos2(x, cy - 10.0), vec2(lead + g.size().x + 7.0, 20.0));
    p.rect(r, CornerRadius::same(5), fill, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
    if let Some(ic) = ic {
        p.text(pos2(r.left() + 10.0, cy), Align2::CENTER_CENTER, ic, FontId::proportional(12.0), fg);
        p.vline(r.left() + 19.5, r.y_range().shrink(3.0), Stroke::new(1.0_f32, stroke));
    } else if dot {
        p.circle_filled(pos2(r.left() + 8.5, cy), 3.5, pal().orange);
    }
    p.galley(pos2(r.left() + lead, cy - g.size().y / 2.0), g, fg);
    r.right()
}

pub(super) fn avatar(p: &egui::Painter, c: egui::Pos2, name: &str) {
    let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let color = mix(LANES[h as usize % LANES.len()], pal().bg, 0.15);
    p.circle_filled(c, 8.0, color);
    let initials: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect::<String>().to_uppercase();
    p.text(c, Align2::CENTER_CENTER, initials, bold_font(7.5), pal().on_accent);
}

pub(super) fn edge(p: &egui::Painter, a: egui::Pos2, b: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.8_f32, color);
    if (a.x - b.x).abs() < 0.5 {
        p.line_segment([a, b], stroke);
    } else {
        let mid = (a.y + b.y) / 2.0;
        let pts = [a, pos2(a.x, mid), pos2(b.x, mid), b];
        p.add(egui::epaint::CubicBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, stroke));
    }
}

impl App {
    pub(super) fn graph_panel(&self, ctx: &egui::Context, acts: &mut Vec<Act>, scroll_to: Option<usize>) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal().bg).inner_margin(Margin { left: 8, right: 8, top: 6, bottom: 0 }))
            .show(ctx, |ui| {
                if self.repo.is_none() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() * 0.38);
                        ui.label(RichText::new(icon::GIT_BRANCH).size(36.0).color(pal().border_strong));
                        ui.add_space(8.0);
                        ui.label(bold("Open a git repository").size(17.0).color(pal().text));
                        ui.label(RichText::new("or drop a folder onto this window").color(pal().muted));
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            let w = 150.0 * 3.0 + 16.0;
                            ui.add_space((ui.available_width() - w) / 2.0);
                            if ui.add_sized([150.0, 30.0], egui::Button::new("Open repository…")).clicked() {
                                acts.push(Act::Open);
                            }
                            if ui.add_sized([150.0, 30.0], egui::Button::new("Clone repository…")).clicked() {
                                acts.push(Act::OpenClone);
                            }
                            if ui.add_sized([150.0, 30.0], egui::Button::new("Create repository…")).clicked() {
                                acts.push(Act::OpenCreate);
                            }
                        });
                    });
                    return;
                }
                let q = self.filter.trim().to_lowercase();
                let filtered = !q.is_empty();
                let vis: Vec<usize> = if filtered {
                    (0..self.commits.len())
                        .filter(|&i| {
                            let c = &self.commits[i];
                            c.subject.to_lowercase().contains(&q) || c.author.to_lowercase().contains(&q) || c.hash.starts_with(&q)
                        })
                        .collect()
                } else {
                    (0..self.commits.len()).collect()
                };
                let working = !filtered && self.changes_count() > 0;
                let offset = working as usize;
                if vis.is_empty() && !working {
                    ui.add_space(20.0);
                    let msg = if filtered { "No matching commits" } else { "No commits yet" };
                    ui.label(RichText::new(format!("  {msg}")).color(pal().muted));
                    return;
                }

                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let mut area = egui::ScrollArea::vertical().id_salt("graph").auto_shrink(false);
                if let Some(pos) = scroll_to.and_then(|i| vis.iter().position(|&x| x == i)) {
                    let middle = (ui.available_height() - ROW_H) / 2.0;
                    area = area.vertical_scroll_offset(((pos + offset) as f32 * ROW_H - middle).max(0.0));
                }
                area.show_rows(ui, ROW_H, vis.len() + offset, |ui, range| {
                    for r in range {
                        if working && r == 0 {
                            self.working_row(ui, acts);
                        } else {
                            self.graph_row(ui, vis[r - offset], !filtered, acts);
                        }
                    }
                });
            });
    }

    pub(super) fn graph_width(&self) -> f32 {
        self.lanes.min(MAX_LANES) as f32 * LANE_W + 12.0
    }

    pub(super) fn working_row(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
        let p = ui.painter_at(rect);
        let selected = self.tab == Tab::Commit;
        let bg = rect.shrink2(vec2(0.0, 1.0));
        if selected {
            p.rect_filled(bg, CornerRadius::same(6), pal().row_sel);
        } else if resp.hovered() {
            p.rect_filled(bg, CornerRadius::same(6), pal().row_hover);
        }
        let cy = rect.center().y;
        let node = pos2(rect.left() + 6.0 + LANE_W * 0.5, cy);
        p.circle(node, 4.5, pal().bg, Stroke::new(1.8_f32, pal().accent));
        let n = self.changes_count();
        let text = format!("Working Changes ({n} modified)");
        p.text(pos2(rect.left() + self.graph_width() + 6.0, cy), Align2::LEFT_CENTER, text, bold_font(13.5), pal().text);
        if resp.clicked() {
            acts.push(Act::SelectWorking);
        }
    }

    pub(super) fn graph_row(&self, ui: &mut egui::Ui, i: usize, draw_graph: bool, acts: &mut Vec<Act>) {
        let c = &self.commits[i];
        let row = &self.rows[i];
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
        let painter = ui.painter_at(rect);
        let selected = if self.picked.is_empty() { self.selected == Some(i) && self.tab == Tab::Changes } else { self.picked.contains(&c.hash) };
        let bg = rect.shrink2(vec2(0.0, 1.0));
        if selected {
            painter.rect_filled(bg, CornerRadius::same(6), pal().row_sel);
        } else if resp.hovered() {
            painter.rect_filled(bg, CornerRadius::same(6), pal().row_hover);
        }
        // Fading accent highlight after jumping here from the sidebar.
        if let Some((fi, t0)) = self.flash {
            let age = (self.now - t0) as f32;
            if fi == i && age < 1.4 {
                let a = ((1.0 - age / 1.4) * 70.0) as u8;
                painter.rect_filled(bg, CornerRadius::same(6), Color32::from_rgba_unmultiplied(52, 120, 246, a));
                ui.ctx().request_repaint();
            }
        }

        let (top, cy, bot) = (rect.top(), rect.center().y, rect.bottom());
        let gw = if draw_graph { self.graph_width() } else { 8.0 };
        if draw_graph {
            let grect = Rect::from_min_size(rect.min, vec2(gw, ROW_H));
            let gp = ui.painter_at(grect);
            let x = |l: usize| grect.left() + 6.0 + LANE_W * (l as f32 + 0.5);
            for &(a, b) in &row.top {
                edge(&gp, pos2(x(a), top), pos2(x(b), cy), lane_color(a));
            }
            for &(a, b) in &row.bottom {
                edge(&gp, pos2(x(a), cy), pos2(x(b), bot), lane_color(b));
            }
            let node = pos2(x(row.col), cy);
            if c.stash.is_some() {
                let sq = Rect::from_center_size(node, vec2(9.0, 9.0));
                gp.rect(sq, CornerRadius::same(2), pal().bg, Stroke::new(1.6_f32, pal().faint), StrokeKind::Inside);
            } else if c.parents.len() > 1 {
                gp.circle(node, 3.5, pal().bg, Stroke::new(1.8_f32, lane_color(row.col)));
            } else {
                gp.circle(node, 4.5, lane_color(row.col), Stroke::new(1.5_f32, pal().bg));
            }
        }

        // Right-hand columns: author, hash, date.
        let wide = rect.width() > 760.0;
        let date_x = rect.right() - 190.0;
        let hash_x = date_x - 90.0;
        let author_x = hash_x - 180.0;
        let text_end = if wide { author_x - 12.0 } else { hash_x - 12.0 };
        let meta_color = if selected { pal().text } else { pal().muted };
        painter.text(pos2(date_x, cy), Align2::LEFT_CENTER, &c.date, FontId::proportional(12.5), meta_color);
        painter.text(pos2(hash_x, cy), Align2::LEFT_CENTER, &c.hash[..7.min(c.hash.len())], FontId::monospace(12.0), meta_color);
        if wide {
            avatar(&painter, pos2(author_x + 8.0, cy), &c.author);
            let ar = Rect::from_min_max(pos2(author_x + 20.0, top), pos2(hash_x - 10.0, bot));
            let font = if selected { bold_font(12.5) } else { FontId::proportional(12.5) };
            ui.painter_at(ar).text(pos2(ar.left(), cy), Align2::LEFT_CENTER, &c.author, font, meta_color);
        }

        // Ref badges and subject.
        let text_rect = Rect::from_min_max(pos2(rect.left() + gw + 4.0, top), pos2(text_end, bot));
        let tp = ui.painter_at(text_rect);
        let mut tx = text_rect.left();
        let lane = lane_color(row.col);
        if let Some(name) = &c.stash {
            tx = badge(&tp, tx, cy, name, Some(icon::ARCHIVE_BOX), false, pal().surface, pal().border_strong, pal().muted) + 6.0;
        }
        for r in &c.refs {
            let (label, ic, dot, tag) = if let Some(b) = r.strip_prefix("HEAD -> ") {
                (b, None, true, false)
            } else if let Some(t) = r.strip_prefix("tag: ") {
                (t, Some(icon::TAG), false, true)
            } else if self.branches.iter().any(|b| b.remote && b.name == *r) {
                (r.as_str(), Some(icon::CLOUD), false, false)
            } else {
                (r.as_str(), None, r == "HEAD", false)
            };
            let (fill, stroke, fg) = if tag {
                (pal().tag_bg, pal().tag_border, pal().tag_fg)
            } else {
                (mix(lane, pal().bg, 0.9), mix(lane, pal().bg, 0.5), mix(lane, pal().text, 0.25))
            };
            tx = badge(&tp, tx, cy, label, ic, dot, fill, stroke, fg) + 6.0;
        }
        let font = if selected { bold_font(13.5) } else { FontId::proportional(13.5) };
        let subject_color = if c.stash.is_some() { pal().muted } else { pal().text };
        let mut job = egui::text::LayoutJob::simple_singleline(c.subject.clone(), font, subject_color);
        job.wrap = egui::text::TextWrapping::truncate_at_width((text_rect.right() - tx - 12.0).max(0.0));
        let galley = ui.fonts(|f| f.layout_job(job));
        tp.galley(pos2(tx, cy - galley.size().y / 2.0), galley, subject_color);

        if resp.clicked() {
            let m = ui.input(|inp| inp.modifiers);
            acts.push(if (m.ctrl || m.command) && c.stash.is_none() { Act::TogglePick(i) } else { Act::Select(i) });
        }
        resp.context_menu(|ui| {
            if let Some(name) = &c.stash {
                stash_menu(ui, name, acts);
                return;
            }
            if self.picked.len() > 1 && self.picked.contains(&c.hash) {
                let label = format!("Squash {} commits…", self.picked.len());
                if ui.add_enabled(!self.rebasing, egui::Button::new(label)).clicked() {
                    acts.push(Act::OpenSquash);
                    ui.close_menu();
                }
                ui.separator();
            }
            if ui.button("Copy hash").clicked() {
                acts.push(Act::Copy(c.hash.clone()));
                ui.close_menu();
            }
            if ui.button("Checkout (detached)").clicked() {
                acts.push(git_act(&["switch", "--detach", &c.hash]));
                ui.close_menu();
            }
            if ui.button("Cherry-pick onto current branch").clicked() {
                acts.push(git_act(&["cherry-pick", &c.hash]));
                ui.close_menu();
            }
            if ui.add_enabled(!self.rebasing, egui::Button::new("Interactive rebase from here…")).clicked() {
                acts.push(Act::OpenRebase(c.hash.clone()));
                ui.close_menu();
            }
            if ui.button("Revert").clicked() {
                acts.push(git_act(&["revert", "--no-edit", &c.hash]));
                ui.close_menu();
            }
            if ui.button("Create release…").clicked() {
                acts.push(Act::NewRelease(c.hash.clone()));
                ui.close_menu();
            }
            ui.separator();
            if ui.add_enabled(self.running.is_none(), egui::Button::new("Explain with Claude")).clicked() {
                acts.push(Act::Select(i));
                acts.push(Act::Ask(format!("Explain commit {} (\"{}\"). Use git show.", c.hash, c.subject)));
                ui.close_menu();
            }
        });
    }
}
