//! Top toolbar and the status toast.

use super::*;

impl App {
    pub(super) fn toolbar(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        egui::TopBottomPanel::top("toolbar")
            .exact_height(TOOLBAR_H)
            .frame(egui::Frame::new().fill(pal().bg).inner_margin(Margin::symmetric(14, 0)).stroke(Stroke::new(1.0_f32, pal().border)))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                drag_window(ui, full, "toolbar_drag");
                let cy = full.center().y;

                // Left: sidebar toggle (when hidden), repo name and branch.
                let mut left = full.left();
                if !self.sidebar_open {
                    left += TRAFFIC_LIGHTS_W;
                    let r = Rect::from_center_size(pos2(left + 8.0, cy), vec2(30.0, 26.0));
                    if icon_button_at(ui, r, "sidebar_show", icon::SIDEBAR_SIMPLE, false).on_hover_text("Show sidebar").clicked() {
                        acts.push(Act::ToggleSidebar);
                    }
                    left += 34.0;
                }
                let p = ui.painter();
                match &self.repo {
                    Some(repo) => {
                        let name = repo.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        p.text(pos2(left, cy - 8.0), Align2::LEFT_CENTER, name, bold_font(14.0), pal().text);
                        p.text(pos2(left, cy + 9.0), Align2::LEFT_CENTER, &self.branch, FontId::proportional(12.0), pal().muted);
                    }
                    None => {
                        let r = Rect::from_min_size(pos2(left, cy - 14.0), vec2(150.0, 28.0));
                        if ui.put(r, egui::Button::new("Open repository…")).clicked() {
                            acts.push(Act::Open);
                        }
                    }
                }

                // Center: git actions.
                let has_repo = self.repo.is_some();
                let idle = has_repo && self.bg_job.is_none();
                let busy = self.bg_job.as_ref().map(|(l, _)| *l);
                let ahead = self.ahead_behind.map(|x| x.1).unwrap_or(0);
                // Centered; on narrow windows the buttons shrink and move left so they never reach
                // the Claude button on the right.
                let n = 6.0;
                let right_limit = full.right() - TOOL_W - 8.0;
                let bw = ((right_limit - left - 150.0) / n).clamp(48.0, TOOL_W);
                let mut x = (full.center().x - bw * n / 2.0).min(right_limit - bw * n).max(left + 150.0);
                let mut slot = || {
                    let r = Rect::from_min_size(pos2(x, cy - 21.0), vec2(bw, 42.0));
                    x += bw;
                    r
                };

                if tool_button(ui, slot(), "Fetch", icon::CLOUD_ARROW_DOWN, None, idle, busy == Some("Fetch")).clicked() {
                    acts.push(Act::GitBg("Fetch", vec!["fetch".into(), "--all".into(), "--prune".into()]));
                }
                if tool_button(ui, slot(), "Pull", icon::ARROW_LINE_DOWN, None, idle, busy == Some("Pull")).clicked() {
                    acts.push(Act::GitBg("Pull", vec!["pull".into(), "--ff-only".into()]));
                }
                let badge = (ahead > 0).then_some(ahead);
                let push = tool_button(ui, slot(), "Push", icon::ARROW_LINE_UP, badge, idle, busy == Some("Push")).on_hover_text("Right-click to push without running git hooks");
                let push_args = |no_verify: bool| {
                    let args: &[&str] = if self.ahead_behind.is_some() { &["push"] } else { &["push", "-u", "origin", "HEAD"] };
                    let mut args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
                    if no_verify {
                        args.push("--no-verify".into());
                    }
                    args
                };
                if push.clicked() {
                    acts.push(Act::GitBg("Push", push_args(false)));
                }
                if idle {
                    push.context_menu(|ui| {
                        if ui.button("Push without hooks").on_hover_text("git push --no-verify: skips the pre-push hook").clicked() {
                            acts.push(Act::GitBg("Push", push_args(true)));
                            ui.close_menu();
                        }
                    });
                }
                let stash = tool_button(ui, slot(), "Stash", icon::ARCHIVE_BOX, None, has_repo, false);
                let stash_popup = ui.make_persistent_id("stash_popup");
                if stash.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(stash_popup));
                }
                egui::popup::popup_below_widget(ui, stash_popup, &stash, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                    ui.set_min_width(190.0);
                    if ui.button("Stash all changes").clicked() {
                        acts.push(git_act(&["stash", "push", "--include-untracked"]));
                    }
                    if ui.add_enabled(!self.stashes.is_empty(), egui::Button::new("Pop latest stash")).clicked() {
                        acts.push(git_act(&["stash", "pop"]));
                    }
                    if ui.add_enabled(!self.stashes.is_empty(), egui::Button::new("Apply latest stash")).clicked() {
                        acts.push(git_act(&["stash", "apply"]));
                    }
                });
                let branch = tool_button(ui, slot(), "Branch", icon::GIT_BRANCH, None, has_repo, false);
                let branch_popup = ui.make_persistent_id("branch_popup");
                if branch.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(branch_popup));
                }
                egui::popup::popup_below_widget(ui, branch_popup, &branch, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                    ui.set_min_width(240.0);
                    ui.label(RichText::new(format!("New branch from {}", self.branch)).color(pal().muted).size(12.0));
                    let r = ui.add(field(&mut self.new_branch).hint_text("feature/name").desired_width(f32::INFINITY));
                    r.request_focus();
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    let name = self.new_branch.trim().to_string();
                    if (ui.add_enabled(!name.is_empty(), egui::Button::new("Create and switch")).clicked() || enter) && !name.is_empty() {
                        acts.push(git_act(&["switch", "-c", &name]));
                        self.new_branch.clear();
                        ui.memory_mut(|m| m.close_popup());
                    }
                });

                // Undo: move the branch back to an earlier reflog state. `reset --keep` refuses
                // instead of overwriting uncommitted changes, and the undo itself is in the reflog.
                let can_undo = idle && !self.rebasing && self.reflog.len() > 1;
                let undo = tool_button(ui, slot(), "Undo", icon::ARROW_COUNTER_CLOCKWISE, None, can_undo, false)
                    .on_hover_text(self.reflog.first().map(|e| format!("Last action: {}", e.action)).unwrap_or_default());
                let undo_popup = ui.make_persistent_id("undo_popup");
                if undo.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(undo_popup));
                }
                egui::popup::popup_below_widget(ui, undo_popup, &undo, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                    ui.set_width(340.0);
                    let restore = |hash: &str| git_act(&["reset", "--keep", hash]);
                    if let [last, prev, ..] = &self.reflog[..] {
                        if ui.button(format!("Undo {}", short_action(&last.action))).on_hover_text(&last.action).clicked() {
                            acts.push(restore(&prev.hash));
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new(format!("Restore {} to an earlier state", self.branch)).color(pal().muted).size(12.0));
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for (i, e) in self.reflog.iter().enumerate() {
                            let text = format!("{}  ·  {}  ·  {}", &e.hash[..7.min(e.hash.len())], e.action, e.when);
                            let b = ui.add_enabled(i > 0, egui::Button::new(RichText::new(text).size(12.0)).truncate()).on_hover_text(&e.action);
                            if b.clicked() {
                                acts.push(restore(&e.hash));
                            }
                        }
                    });
                });

                // Right: Claude Code terminal toggle and commit filter.
                let chat_r = Rect::from_min_size(pos2(full.right() - TOOL_W, cy - 21.0), vec2(TOOL_W, 42.0));
                if tool_button(ui, chat_r, "Claude", icon::SPARKLE, None, true, !self.term.open && self.repo.as_ref().is_some_and(|r| self.term.running(r))).clicked() {
                    acts.push(Act::ToggleTerminal);
                }
                let fw = 240.0f32.min((chat_r.left() - x - 24.0).max(0.0));
                if fw > 80.0 {
                    let fr = Rect::from_min_size(pos2(chat_r.left() - fw - 10.0, cy - 15.0), vec2(fw, 30.0));
                    ui.painter().rect(fr, CornerRadius::ZERO, pal().surface, Stroke::new(1.0_f32, pal().border), StrokeKind::Inside);
                    ui.painter().text(pos2(fr.left() + 12.0, cy), Align2::LEFT_CENTER, icon::MAGNIFYING_GLASS, FontId::proportional(14.0), pal().faint);
                    let te = Rect::from_min_max(pos2(fr.left() + 32.0, fr.top() + 6.0), pos2(fr.right() - 8.0, fr.bottom() - 4.0));
                    ui.put(te, egui::TextEdit::singleline(&mut self.filter).hint_text(if fw < 170.0 { "Filter" } else { "Filter commits" }).frame(false));
                }
            });
    }

    /// Strip under the toolbar while a rebase is stopped (conflict or failed step).
    pub(super) fn rebase_bar(&self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        egui::TopBottomPanel::top("rebase_bar")
            .frame(egui::Frame::new().fill(pal().surface).inner_margin(Margin::symmetric(14, 6)).stroke(Stroke::new(1.0_f32, pal().border)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon::WARNING).size(14.0).color(pal().amber));
                    let msg = "Rebase paused. Resolve conflicts and stage the files, then continue.";
                    ui.label(RichText::new(msg).size(12.5).color(pal().text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for (label, arg) in [("Abort", "--abort"), ("Skip commit", "--skip"), ("Continue", "--continue")] {
                            if ui.add(egui::Button::new(RichText::new(label).size(12.5)).corner_radius(0)).clicked() {
                                acts.push(git_act(&["rebase", arg]));
                            }
                        }
                    });
                });
            });
    }

    pub(super) fn toast(&mut self, ctx: &egui::Context) {
        let Some((msg, is_err, t)) = &self.status else { return };
        let ttl = if *is_err { 8.0 } else { 3.0 };
        if self.now - t > ttl {
            self.status = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        let (msg, is_err) = (msg.clone(), *is_err);
        let clicked = egui::Area::new(Id::new("toast"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -20.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(if is_err { pal().err_bg } else { pal().toast_bg })
                    .stroke(Stroke::new(1.0_f32, if is_err { pal().err_border } else { pal().toast_bg }))
                    .corner_radius(0)
                    .inner_margin(Margin::symmetric(14, 9))
                    .shadow(egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(30) })
                    .show(ui, |ui| {
                        ui.set_max_width(520.0);
                        let color = if is_err { pal().red } else { pal().toast_fg };
                        let ic = if is_err { icon::WARNING } else { icon::CHECK };
                        ui.label(RichText::new(format!("{ic}  {msg}")).color(color).size(12.5));
                    })
                    .response
                    .interact(Sense::click())
                    .clicked()
            })
            .inner;
        if clicked {
            self.status = None;
        }
    }
}

/// "rebase (finish): refs/heads/x onto abc" -> "rebase"; "commit (amend): msg" -> "commit (amend)".
fn short_action(action: &str) -> &str {
    action.split(':').next().unwrap_or(action).trim_end_matches(" (finish)")
}
