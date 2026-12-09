//! File history (`git log --follow`) and blame dialog; clicking a commit or a line jumps to it in the graph.

use super::*;
use super::dialogs::dialog_frame;

pub(super) struct FileHistDlg {
    path: String,
    /// Commit the file is shown at; None = working tree.
    rev: Option<String>,
    blame_tab: bool,
    log: Vec<Commit>,
    blame: Result<Vec<git::BlameLine>, String>,
    /// Hash -> short date, from `log` (blame's porcelain dates are unix times).
    dates: HashMap<String, String>,
    width: usize,
}

impl App {
    pub(super) fn open_file_history(&mut self, path: String, rev: Option<String>) {
        let Some(repo) = self.repo.clone() else { return };
        let log = match git::file_log(&repo, &path, rev.as_deref(), LOG_LIMIT) {
            Ok(l) => l,
            Err(e) => return self.err(e),
        };
        let blame = git::blame(&repo, &path, rev.as_deref());
        let dates = log.iter().map(|c| (c.hash.clone(), c.date.split(" at ").next().unwrap_or("").to_string())).collect();
        let width = blame.as_ref().map(|b| b.iter().map(|l| l.text.chars().count()).max().unwrap_or(0)).unwrap_or(0);
        self.dialog = Some(Dialog::FileHistory(FileHistDlg { path, rev, blame_tab: false, log, blame, dates, width }));
    }

    pub(super) fn file_history_dialog(&mut self, ctx: &egui::Context, d: &mut FileHistDlg, acts: &mut Vec<Act>) -> bool {
        let mut keep = true;
        let mut jump = None;
        let modal = egui::Modal::new(Id::new("file_history_modal")).frame(dialog_frame()).show(ctx, |ui| {
            let size = ctx.screen_rect().size();
            ui.set_width((size.x - 120.0).clamp(480.0, 1100.0));
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon::FILE_TEXT).size(15.0).color(pal().faint));
                ui.label(RichText::new(&d.path).monospace().size(13.5).color(pal().text));
                if let Some(rev) = &d.rev {
                    ui.label(RichText::new(format!("at {}", &rev[..7.min(rev.len())])).monospace().size(12.0).color(pal().muted));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, icon::X, false).clicked() {
                        keep = false;
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if tab_button(ui, &format!("History ({})", d.log.len()), !d.blame_tab).clicked() {
                    d.blame_tab = false;
                }
                if tab_button(ui, "Blame", d.blame_tab).clicked() {
                    d.blame_tab = true;
                }
            });
            ui.add_space(8.0);
            let height = (size.y - 220.0).clamp(200.0, 640.0);
            if !d.blame_tab {
                jump = history_rows(ui, &d.log, height);
            } else {
                match &d.blame {
                    Ok(lines) => jump = blame_rows(ui, lines, &d.dates, d.width, height),
                    Err(e) => {
                        ui.label(RichText::new(e).color(pal().red));
                    }
                }
            }
        });
        if let Some(hash) = jump {
            let short = hash[..7.min(hash.len())].to_string();
            acts.push(Act::SelectHash(hash, short));
            keep = false;
        }
        keep && !modal.should_close()
    }
}

/// Returns the commit clicked.
fn history_rows(ui: &mut egui::Ui, log: &[Commit], height: f32) -> Option<String> {
    let mut jump = None;
    egui::ScrollArea::vertical().id_salt("file_log").max_height(height).auto_shrink([false, true]).show_rows(ui, 30.0, log.len(), |ui, range| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for c in &log[range] {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
            let p = ui.painter_at(rect);
            if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(6), pal().row_hover);
            }
            let cy = rect.center().y;
            p.text(pos2(rect.left() + 8.0, cy), Align2::LEFT_CENTER, &c.hash[..7.min(c.hash.len())], FontId::monospace(12.0), pal().accent);
            avatar(&p, pos2(rect.left() + 82.0, cy), &c.author);
            let right = format!("{}  ·  {}", c.author, c.date);
            let rw = p.text(pos2(rect.right() - 8.0, cy), Align2::RIGHT_CENTER, right, FontId::proportional(12.0), pal().muted).width();
            let subject = Rect::from_min_max(pos2(rect.left() + 96.0, rect.top()), pos2(rect.right() - rw - 20.0, rect.bottom()));
            ui.painter_at(subject).text(pos2(subject.left(), cy), Align2::LEFT_CENTER, &c.subject, FontId::proportional(13.0), pal().text);
            if resp.on_hover_text("Show in graph").clicked() {
                jump = Some(c.hash.clone());
            }
        }
    });
    jump
}

/// Blame rows: a gutter with commit, author and date at the first line of each run, then the line.
/// Returns the commit of the line clicked.
fn blame_rows(ui: &mut egui::Ui, lines: &[git::BlameLine], dates: &HashMap<String, String>, width_chars: usize, height: f32) -> Option<String> {
    let mut jump = None;
    let font = FontId::monospace(12.5);
    let char_w = ui.fonts(|f| f.glyph_width(&font, 'm'));
    let (gutter, num_w) = (300.0, char_w * 6.0);
    let width = (gutter + num_w + 16.0 + char_w * width_chars as f32).max(ui.available_width());
    egui::ScrollArea::both().id_salt("blame").max_height(height).auto_shrink([false, true]).show_rows(ui, 20.0, lines.len(), |ui, range| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        for (k, l) in lines.iter().enumerate().take(range.end).skip(range.start) {
            let committed = l.hash.bytes().any(|b| b != b'0');
            let sense = if committed { Sense::click() } else { Sense::hover() };
            let (rect, resp) = ui.allocate_exact_size(vec2(width, 20.0), sense);
            let p = ui.painter();
            let g = Rect::from_min_size(rect.min, vec2(gutter, rect.height()));
            p.rect_filled(g, 0.0, if committed && resp.hovered() { pal().row_hover } else { pal().gutter_bg });
            let first = k == 0 || lines[k - 1].hash != l.hash;
            if first && k > 0 {
                p.hline(rect.x_range(), rect.top(), Stroke::new(1.0_f32, pal().border));
            }
            let y = rect.center().y;
            if first {
                let label = if committed {
                    let date = dates.get(&l.hash).map(String::as_str).unwrap_or("");
                    format!("{}  {}  {date}", &l.hash[..7], l.author)
                } else {
                    "Not committed yet".to_string()
                };
                let clip = ui.painter_at(g.shrink2(vec2(8.0, 0.0)));
                clip.text(pos2(g.left() + 8.0, y), Align2::LEFT_CENTER, label, FontId::proportional(12.0), if committed { pal().muted } else { pal().faint });
            }
            p.vline(g.right(), rect.y_range(), Stroke::new(1.0_f32, pal().border));
            p.text(pos2(g.right() + num_w, y), Align2::RIGHT_CENTER, (k + 1).to_string(), font.clone(), pal().faint);
            p.text(pos2(g.right() + num_w + 16.0, y), Align2::LEFT_CENTER, &l.text, font.clone(), pal().text);
            if committed && resp.on_hover_text(format!("{}  {}\n{}", &l.hash[..7], l.author, l.summary)).clicked() {
                jump = Some(l.hash.clone());
            }
        }
    });
    jump
}
