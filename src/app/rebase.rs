//! Interactive rebase dialog: reorder commits by dragging, and pick, reword, squash, fixup or drop each.

use super::*;
use super::dialogs::dialog_frame;

const VERBS: [(&str, &str); 5] = [("pick", "Pick"), ("reword", "Reword"), ("squash", "Squash"), ("fixup", "Fixup"), ("drop", "Drop")];

struct Step {
    verb: &'static str,
    hash: String,
    subject: String,
    /// Full message; edited when rewording.
    msg: String,
}

pub(super) struct RebaseDlg {
    /// Commit to rebase onto, or `--root`.
    base: String,
    /// Oldest first, the order git applies them.
    steps: Vec<Step>,
    error: Option<String>,
}

impl App {
    pub(super) fn open_rebase_dialog(&mut self, from: &str) {
        let Some(repo) = self.repo.clone() else { return };
        match git::rebase_commits(&repo, from) {
            Ok((base, commits)) => {
                let steps = commits.into_iter().map(|(hash, subject, msg)| Step { verb: "pick", hash, subject, msg }).collect();
                self.dialog = Some(Dialog::Rebase(RebaseDlg { base, steps, error: None }));
            }
            Err(e) => self.err(e),
        }
    }

    pub(super) fn open_squash_dialog(&mut self) {
        let Some(repo) = self.repo.clone() else { return };
        // The log is newest first, so the oldest picked commit is the last one in it.
        let Some(oldest) = self.commits.iter().rev().find(|c| self.picked.contains(&c.hash)) else { return };
        let res = git::rebase_commits(&repo, &oldest.hash).and_then(|(base, commits)| {
            let hashes: Vec<&str> = commits.iter().map(|c| c.0.as_str()).collect();
            let plan = git::squash_plan(&hashes, &self.picked)?;
            let steps = plan.into_iter().map(|(i, verb)| {
                let (hash, subject, msg) = commits[i].clone();
                Step { verb, hash, subject, msg }
            });
            Ok(RebaseDlg { base, steps: steps.collect(), error: None })
        });
        match res {
            Ok(d) => self.dialog = Some(Dialog::Rebase(d)),
            Err(e) => self.err(e),
        }
    }

    pub(super) fn rebase_dialog(&mut self, ctx: &egui::Context, d: &mut RebaseDlg, acts: &mut Vec<Act>) -> bool {
        let mut keep = true;
        let mut moved: Option<(usize, usize)> = None;
        let modal = egui::Modal::new(Id::new("rebase_modal")).frame(dialog_frame()).show(ctx, |ui| {
            ui.set_width(640.0);
            ui.horizontal(|ui| {
                ui.label(bold("Interactive rebase").size(17.0).color(pal().text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, icon::X, false).clicked() {
                        keep = false;
                    }
                });
            });
            let n = d.steps.len();
            let s = if n == 1 { "" } else { "s" };
            let hint = format!("{n} commit{s} on {}, oldest first. Drag to reorder. Squash and fixup meld a commit into the one above it.", self.branch);
            ui.label(RichText::new(hint).size(12.5).color(pal().muted));
            ui.add_space(10.0);
            egui::ScrollArea::vertical().id_salt("rebase_steps").max_height(440.0).show(ui, |ui| {
                for (i, st) in d.steps.iter_mut().enumerate() {
                    let row = ui.horizontal(|ui| {
                        ui.set_min_height(28.0);
                        ui.dnd_drag_source(Id::new(("rebase_step", &st.hash)), i, |ui| {
                            ui.label(RichText::new(icon::DOTS_SIX_VERTICAL).size(15.0).color(pal().faint));
                        })
                        .response
                        .on_hover_text("Drag to reorder");
                        combo(ui, &format!("rebase_verb_{}", st.hash), &mut st.verb, &VERBS);
                        let dropped = st.verb == "drop";
                        let color = if dropped { pal().faint } else { pal().muted };
                        ui.label(RichText::new(&st.hash[..7.min(st.hash.len())]).monospace().size(12.0).color(color));
                        if matches!(st.verb, "squash" | "fixup") {
                            ui.label(RichText::new(icon::ARROW_ELBOW_LEFT_UP).size(13.0).color(pal().faint));
                        }
                        let mut subject = RichText::new(&st.subject).size(13.0).color(if dropped { pal().faint } else { pal().text });
                        if dropped {
                            subject = subject.strikethrough();
                        }
                        ui.add(egui::Label::new(subject).truncate());
                    });
                    if st.verb == "reword" {
                        ui.add(egui::TextEdit::multiline(&mut st.msg).margin(vec2(8.0, 6.0)).desired_rows(3).desired_width(f32::INFINITY));
                        ui.add_space(4.0);
                    }
                    // Drop target: the row's upper half inserts above it, the lower half below.
                    let r = row.response;
                    let below = ui.ctx().pointer_interact_pos().is_some_and(|p| p.y > r.rect.center().y);
                    if r.dnd_hover_payload::<usize>().is_some() {
                        let y = if below { r.rect.bottom() } else { r.rect.top() };
                        ui.painter().hline(r.rect.x_range(), y, Stroke::new(2.0_f32, pal().accent));
                    }
                    if let Some(from) = r.dnd_release_payload::<usize>() {
                        moved = Some((*from, i + below as usize));
                    }
                }
            });
            if let Some(e) = &d.error {
                ui.add_space(6.0);
                ui.label(RichText::new(e).size(12.0).color(pal().red));
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let btn = egui::Button::new(bold("Start rebase").color(pal().on_accent)).fill(pal().accent).corner_radius(6);
                if ui.add(btn).clicked() {
                    let plan: Vec<(&str, &str)> = d.steps.iter().map(|s| (s.verb, s.hash.as_str())).collect();
                    match git::rebase_todo(&plan) {
                        Ok(todo) => {
                            let msgs = d.steps.iter().filter(|s| s.verb == "reword").map(|s| (s.hash.clone(), s.msg.clone())).collect();
                            acts.push(Act::Rebase { base: d.base.clone(), todo, msgs });
                            keep = false;
                        }
                        Err(e) => d.error = Some(e),
                    }
                }
                if ui.add(egui::Button::new("Cancel").corner_radius(6)).clicked() {
                    keep = false;
                }
            });
        });
        if let Some((from, to)) = moved {
            let step = d.steps.remove(from);
            d.steps.insert(if to > from { to - 1 } else { to }, step);
        }
        if modal.should_close() {
            keep = false;
        }
        keep
    }
}
