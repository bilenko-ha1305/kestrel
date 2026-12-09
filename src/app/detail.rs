//! Bottom panel: commit / working copy details and the diff viewer.

use super::*;

pub(super) fn parse_diff(s: &str) -> Vec<DiffLine> {
    let (mut old, mut new) = (0u32, 0u32);
    let mut in_hunk = false;
    let mut out = vec![];
    for (raw, l) in s.lines().take(50_000).enumerate() {
        let l = l.replace('\t', "    ");
        if l.starts_with("@@") {
            let mut parts = l.split_whitespace().skip(1);
            let start = |p: Option<&str>| p.and_then(|p| p[1..].split(',').next()?.parse().ok()).unwrap_or(1);
            old = start(parts.next());
            new = start(parts.next());
            in_hunk = true;
            out.push(DiffLine { kind: Kind::Hunk, old: None, new: None, text: l, raw });
            continue;
        }
        if in_hunk {
            let (kind, o, n) = match l.chars().next() {
                Some('+') => (Kind::Add, None, Some(new)),
                Some('-') => (Kind::Del, Some(old), None),
                Some(' ') | None => (Kind::Ctx, Some(old), Some(new)),
                Some('\\') => (Kind::Meta, None, None),
                _ => {
                    in_hunk = false; // next file header
                    (Kind::Meta, None, None)
                }
            };
            if in_hunk {
                old += o.is_some() as u32;
                new += n.is_some() as u32;
                let text = if kind == Kind::Meta { l } else { l.get(1..).unwrap_or("").to_string() };
                out.push(DiffLine { kind, old: o, new: n, text, raw });
                continue;
            }
        }
        let skip = ["diff --git", "index ", "--- ", "+++ "];
        if !skip.iter().any(|p| l.starts_with(p)) {
            out.push(DiffLine { kind: Kind::Meta, old: None, new: None, text: l, raw });
        }
    }
    out
}

impl App {
    pub(super) fn detail_panel(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        egui::TopBottomPanel::bottom("detail")
            .resizable(true)
            .default_height(400.0)
            .min_height(160.0)
            .frame(egui::Frame::new().fill(pal().bg).stroke(Stroke::new(1.0_f32, pal().border)))
            .show(ctx, |ui| {
                egui::TopBottomPanel::top("tabs")
                    .exact_height(40.0)
                    .frame(egui::Frame::new().inner_margin(Margin::symmetric(12, 0)).stroke(Stroke::new(1.0_f32, pal().border)))
                    .show_inside(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for (t, label) in [(Tab::Commit, "Commit"), (Tab::Changes, "Changes")] {
                                if tab_button(ui, label, self.tab == t).clicked() && self.tab != t {
                                    acts.push(Act::SetTab(t));
                                }
                            }
                        });
                    });
                match self.tab {
                    Tab::Commit => self.working_view(ui, acts),
                    Tab::Changes => self.commit_view(ui, acts),
                }
            });
    }

    pub(super) fn commit_view(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(i) = self.selected else {
            ui.add_space(16.0);
            ui.label(RichText::new("   Select a commit").color(pal().muted));
            return;
        };
        let c = &self.commits[i];
        egui::TopBottomPanel::top("commit_head")
            .frame(egui::Frame::new().inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 10 }).stroke(Stroke::new(1.0_f32, pal().border)))
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(bold(self.commit_body.lines().next().unwrap_or(&c.subject)).size(15.0).color(pal().text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let short = &c.hash[..7.min(c.hash.len())];
                        let b = egui::Button::new(RichText::new(format!("{}  {short}", icon::COPY)).monospace().size(12.0).color(pal().text))
                            .fill(pal().surface)
                            .stroke(Stroke::new(1.0_f32, pal().border))
                            .corner_radius(6);
                        if ui.add(b).on_hover_text("Copy full hash").clicked() {
                            acts.push(Act::Copy(c.hash.clone()));
                        }
                        if let Some(name) = &c.stash {
                            if ui.add(egui::Button::new("Pop").corner_radius(6)).on_hover_text("Apply and remove the stash").clicked() {
                                acts.push(git_act(&["stash", "pop", name]));
                            }
                            if ui.add(egui::Button::new(format!("{}  Apply", icon::ARCHIVE_BOX)).corner_radius(6)).clicked() {
                                acts.push(git_act(&["stash", "apply", name]));
                            }
                        }
                        if ui.add_enabled(self.running.is_none(), egui::Button::new(format!("{}  Explain", icon::SPARKLE)).corner_radius(6)).clicked() {
                            acts.push(Act::Ask(format!(
                                "Explain commit {} (\"{}\"): what it changes and why, and anything risky in it. Use git show.",
                                c.hash, c.subject
                            )));
                        }
                    });
                });
                let body = self.commit_body.lines().skip(1).collect::<Vec<_>>().join("\n");
                let body = body.trim();
                if !body.is_empty() && self.body_open {
                    ui.label(RichText::new(body).color(pal().muted).size(12.5));
                }
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    avatar(ui.painter(), r.center(), &c.author);
                    ui.label(RichText::new(&c.author).size(12.5).color(pal().muted));
                    ui.add_space(8.0);
                    ui.label(RichText::new(&c.date).size(12.5).color(pal().muted));
                    ui.add_space(8.0);
                    let parents: Vec<&str> = c.parents.iter().map(|p| &p[..7.min(p.len())]).collect();
                    if !parents.is_empty() {
                        ui.label(RichText::new(format!("Parents: {}", parents.join(", "))).monospace().size(12.0).color(pal().muted));
                    }
                    // The description is collapsed by default to leave room for the files and diff.
                    if !body.is_empty() {
                        ui.add_space(8.0);
                        let (caret, label) = if self.body_open { (icon::CARET_UP, "Hide description") } else { (icon::CARET_DOWN, "Show description") };
                        let b = egui::Button::new(RichText::new(format!("{caret} {label}")).size(12.0).color(pal().accent)).frame(false);
                        if ui.add(b).clicked() {
                            acts.push(Act::ToggleCommitBody);
                        }
                    }
                });
            });

        egui::SidePanel::left("commit_files")
            .resizable(true)
            .default_width(320.0)
            .frame(egui::Frame::new().inner_margin(Margin::symmetric(10, 10)).stroke(Stroke::new(1.0_f32, pal().border)))
            .show_inside(ui, |ui| {
                list_title(ui, &format!("CHANGED FILES ({})", self.commit_files.len()));
                egui::ScrollArea::vertical().id_salt("commit_files_scroll").auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (code, path) in &self.commit_files {
                        let src = DiffSource::Commit { hash: c.hash.clone(), path: path.clone() };
                        let (r, _) = file_row(ui, *code, path, self.diff_source.as_ref() == Some(&src), None);
                        if r.clicked() {
                            acts.push(Act::Diff(src));
                        }
                    }
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::new()).show_inside(ui, |ui| self.diff_view(ui, acts));
    }

    pub(super) fn working_view(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        egui::SidePanel::left("working_files")
            .resizable(true)
            .default_width(320.0)
            .frame(egui::Frame::new().inner_margin(Margin::symmetric(10, 10)).stroke(Stroke::new(1.0_f32, pal().border)))
            .show_inside(ui, |ui| {
                egui::TopBottomPanel::bottom("commit_box").frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 0 })).show_inside(ui, |ui| {
                    egui::Frame::new().stroke(Stroke::new(1.0_f32, pal().border_strong)).corner_radius(8).inner_margin(8).show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.commit_msg)
                                .frame(false)
                                .hint_text("Commit message")
                                .desired_rows(3)
                                .desired_width(f32::INFINITY),
                        );
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let can = !self.staged.is_empty() && !self.commit_msg.trim().is_empty();
                        let n = self.staged.len();
                        let label = format!("Commit {n} file{}", if n == 1 { "" } else { "s" });
                        let btn = egui::Button::new(bold(label).color(if can { pal().on_accent } else { pal().faint }))
                            .fill(if can { pal().accent } else { pal().surface })
                            .corner_radius(6);
                        let r = ui.add_enabled(can, btn).on_hover_text("Right-click to commit without running git hooks");
                        if r.clicked() {
                            acts.push(Act::Commit { no_verify: false });
                        }
                        r.context_menu(|ui| {
                            if ui.button("Commit without hooks").on_hover_text("git commit --no-verify: skips pre-commit and commit-msg hooks").clicked() {
                                acts.push(Act::Commit { no_verify: true });
                                ui.close_menu();
                            }
                        });
                        if self.gen_msg.is_some() {
                            ui.spinner();
                        } else if ui
                            .add_enabled(!self.staged.is_empty(), egui::Button::new(format!("{}  Write message", icon::SPARKLE)).corner_radius(6))
                            .on_hover_text("Claude drafts a message from the staged diff")
                            .clicked()
                        {
                            acts.push(Act::GenMsg);
                        }
                    });
                });

                egui::ScrollArea::vertical().id_salt("working_scroll").auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let sel = self.diff_source.clone();
                    if list_title_action(ui, &format!("UNSTAGED ({})", self.unstaged.len()), (!self.unstaged.is_empty()).then_some("Stage all")) {
                        acts.push(git_act(&["add", "-A"]));
                    }
                    for f in &self.unstaged {
                        let src = DiffSource::Unstaged { path: f.path.clone(), untracked: f.code == '?' };
                        let (r, btn) = file_row(ui, f.code, &f.path, sel.as_ref() == Some(&src), Some((icon::PLUS, "Stage")));
                        if btn {
                            acts.push(git_act(&["add", "--", &f.path]));
                        } else if r.clicked() {
                            acts.push(Act::Diff(src));
                        }
                    }
                    ui.add_space(12.0);
                    if list_title_action(ui, &format!("STAGED ({})", self.staged.len()), (!self.staged.is_empty()).then_some("Unstage all")) {
                        acts.push(git_act(&["restore", "--staged", "."]));
                    }
                    for f in &self.staged {
                        let src = DiffSource::Staged(f.path.clone());
                        let (r, btn) = file_row(ui, f.code, &f.path, sel.as_ref() == Some(&src), Some((icon::MINUS, "Unstage")));
                        if btn {
                            acts.push(git_act(&["restore", "--staged", "--", &f.path]));
                        } else if r.clicked() {
                            acts.push(Act::Diff(src));
                        }
                    }
                    if self.changes_count() > 0 {
                        ui.add_space(14.0);
                        let b = egui::Button::new(RichText::new(format!("{}  Ask Claude to review", icon::SPARKLE)).size(12.5).color(pal().accent)).frame(false);
                        if ui.add_enabled(self.running.is_none(), b).clicked() {
                            acts.push(Act::Ask(
                                "Review my uncommitted changes (git diff and git diff --cached). Point out bugs and risky \
                                 code, most important first. Don't edit anything."
                                    .into(),
                            ));
                        }
                    } else {
                        ui.add_space(12.0);
                        ui.label(RichText::new("Working tree clean").color(pal().faint));
                    }
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::new()).show_inside(ui, |ui| self.diff_view(ui, acts));
    }

    pub(super) fn diff_view(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(src) = &self.diff_source else { return };
        egui::Frame::new().inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let ic = if self.image_preview.is_some() { icon::IMAGE } else { icon::FILE_TEXT };
                ui.label(RichText::new(ic).size(14.0).color(pal().faint));
                ui.label(RichText::new(src.path()).monospace().size(12.5).color(pal().text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let tag = match src {
                        DiffSource::Unstaged { untracked: true, .. } => "untracked".to_string(),
                        DiffSource::Unstaged { .. } => "unstaged".to_string(),
                        DiffSource::Staged(_) => "staged".to_string(),
                        DiffSource::Commit { hash, .. } => hash[..7.min(hash.len())].to_string(),
                    };
                    egui::Frame::new().fill(pal().hash_pill).corner_radius(9).inner_margin(Margin::symmetric(8, 2)).show(ui, |ui| {
                        ui.label(RichText::new(tag).monospace().size(11.5).color(pal().accent));
                    });
                    if !matches!(src, DiffSource::Unstaged { untracked: true, .. })
                        && icon_button(ui, icon::CLOCK_COUNTER_CLOCKWISE, false).on_hover_text("File history and blame").clicked()
                    {
                        let rev = match src {
                            DiffSource::Commit { hash, .. } => Some(hash.clone()),
                            _ => None,
                        };
                        acts.push(Act::FileHistory(src.path().to_string(), rev));
                    }
                    let n = self.diff_sel.len();
                    if n > 0 {
                        ui.add_space(8.0);
                        let lines = format!("{n} line{}", if n == 1 { "" } else { "s" });
                        for &(label, discard) in line_actions(src) {
                            if ui.add(egui::Button::new(format!("{label} {lines}")).corner_radius(6)).clicked() && (!discard || confirm_discard(&lines)) {
                                acts.push(Act::Patch { lines: self.diff_sel.clone(), discard });
                            }
                        }
                        if ui.add(egui::Button::new(RichText::new("Clear").color(pal().accent)).frame(false)).clicked() {
                            acts.push(Act::ClearLines);
                        }
                    }
                });
            });
        });
        let sep = ui.cursor().min.y;
        ui.painter().hline(ui.max_rect().x_range(), sep, Stroke::new(1.0_f32, pal().border));
        if let Some(p) = &self.image_preview {
            if image_view::show(ui, p) {
                acts.push(Act::OpenImage);
            }
            return;
        }
        if self.diff.is_empty() {
            ui.add_space(16.0);
            ui.label(RichText::new("   No changes to show").color(pal().muted));
            return;
        }
        let edit = (!matches!(src, DiffSource::Commit { .. }) && self.diff_source == Some(src.clone())).then(|| (&self.diff_sel, line_actions(src), acts));
        diff_rows(ui, "diff", &self.diff, self.diff_width, edit);
    }
}

/// What the chosen lines of a diff can do: (button label, is a discard). Nothing for commits.
fn line_actions(src: &DiffSource) -> &'static [(&'static str, bool)] {
    match src {
        DiffSource::Unstaged { untracked: false, .. } => &[("Stage", false), ("Discard", true)],
        DiffSource::Unstaged { untracked: true, .. } => &[("Stage", false)],
        DiffSource::Staged(_) => &[("Unstage", false)],
        DiffSource::Commit { .. } => &[],
    }
}

fn confirm_discard(what: &str) -> bool {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("Discard changes")
        .set_description(format!("Discard {what} from the working tree? This can't be undone."))
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show()
        == rfd::MessageDialogResult::Ok
}

/// Widest line of a diff, in characters (for the horizontal scroll range).
pub(super) fn diff_width(lines: &[DiffLine]) -> usize {
    lines.iter().map(|l| l.text.chars().count()).max().unwrap_or(0)
}

/// Lines picked for staging, what they can do (`line_actions`), and where clicks go.
pub(super) type DiffEdit<'a> = (&'a BTreeSet<usize>, &'static [(&'static str, bool)], &'a mut Vec<Act>);

/// Scrollable unified diff with old/new line numbers. With `edit`, `+`/`-` lines toggle on click
/// and hunk headers get stage / unstage / discard buttons.
pub(super) fn diff_rows(ui: &mut egui::Ui, id: &str, lines: &[DiffLine], width_chars: usize, mut edit: Option<DiffEdit>) {
    let width = diff_width_px(ui, width_chars);
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    egui::ScrollArea::both().id_salt(id).auto_shrink(false).show_rows(ui, 20.0, lines.len(), |ui, range| {
        for (k, line) in lines.iter().enumerate().take(range.end).skip(range.start) {
            let change = matches!(line.kind, Kind::Add | Kind::Del);
            let sense = if edit.is_some() && change { Sense::click() } else { Sense::hover() };
            let (rect, resp) = ui.allocate_exact_size(vec2(width, 20.0), sense);
            if let Some((_, _, acts)) = &mut edit {
                if resp.clicked() {
                    acts.push(Act::ToggleLine(line.raw));
                }
            }
            let picked = edit.as_ref().is_some_and(|(sel, ..)| sel.contains(&line.raw));
            paint_diff_line(ui, rect, line, picked, change && resp.hovered());
            if let (Kind::Hunk, Some((_, actions, acts))) = (line.kind, &mut edit) {
                hunk_buttons(ui, rect, lines, k, actions, acts);
            }
        }
    });
}

/// Width of a diff row: both line-number gutters plus the longest line.
pub(super) fn diff_width_px(ui: &egui::Ui, width_chars: usize) -> f32 {
    let char_w = ui.fonts(|f| f.glyph_width(&FontId::monospace(12.5), 'm'));
    ((char_w * 5.0 + 8.0) * 2.0 + 30.0 + char_w * width_chars as f32).max(ui.available_width())
}

/// One 20 px diff row: gutters with old / new line numbers, sign and text.
pub(super) fn paint_diff_line(ui: &egui::Ui, rect: Rect, line: &DiffLine, picked: bool, hovered: bool) {
    let font = FontId::monospace(12.5);
    let char_w = ui.fonts(|f| f.glyph_width(&font, 'm'));
    let num_w = char_w * 5.0 + 8.0;
    let gutter = num_w * 2.0;
    let p = ui.painter();
    let (bg, gbg, fg, sign) = match line.kind {
        Kind::Add => (pal().add_bg, pal().add_gutter, pal().text, "+"),
        Kind::Del => (pal().del_bg, pal().del_gutter, pal().text, "-"),
        Kind::Hunk => (pal().hunk_bg, pal().hunk_bg, pal().accent, ""),
        Kind::Meta => (pal().bg, pal().gutter_bg, pal().faint, ""),
        Kind::Ctx => (pal().bg, pal().gutter_bg, pal().text, ""),
    };
    p.rect_filled(rect, 0.0, bg);
    let g = Rect::from_min_size(rect.min, vec2(gutter, rect.height()));
    p.rect_filled(g, 0.0, if picked { pal().file_sel } else { gbg });
    if picked {
        p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, pal().accent);
    } else if hovered {
        p.rect_filled(g, 0.0, pal().row_hover);
    }
    p.vline(g.right(), rect.y_range(), Stroke::new(1.0_f32, pal().border));
    let y = rect.center().y;
    let num = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
    p.text(pos2(rect.left() + num_w - 6.0, y), Align2::RIGHT_CENTER, num(line.old), font.clone(), pal().faint);
    p.text(pos2(rect.left() + gutter - 8.0, y), Align2::RIGHT_CENTER, num(line.new), font.clone(), pal().faint);
    let x = g.right() + 10.0;
    let sign_color = match line.kind {
        Kind::Add => pal().green,
        Kind::Del => pal().red,
        _ => fg,
    };
    p.text(pos2(x, y), Align2::LEFT_CENTER, sign, font.clone(), sign_color);
    p.text(pos2(x + char_w * 1.5, y), Align2::LEFT_CENTER, &line.text, font, fg);
}

/// Buttons at the visible right end of hunk header `k`: act on all of the hunk's `+`/`-` lines.
fn hunk_buttons(ui: &mut egui::Ui, rect: Rect, lines: &[DiffLine], k: usize, actions: &[(&str, bool)], acts: &mut Vec<Act>) {
    let font = FontId::proportional(12.0);
    let mut right = ui.clip_rect().right().min(rect.right()) - 6.0;
    for &(label, discard) in actions {
        let text = format!("{label} hunk");
        let w = ui.fonts(|f| f.layout_no_wrap(text.clone(), font.clone(), pal().text).size().x) + 14.0;
        let r = Rect::from_min_max(pos2(right - w, rect.top() + 2.0), pos2(right, rect.bottom() - 2.0));
        let resp = ui.interact(r, ui.id().with(("hunk", k, label)), Sense::click());
        let p = ui.painter();
        p.rect_filled(r.expand2(vec2(4.0, 2.0)), 0.0, pal().hunk_bg); // hide the header text underneath
        p.rect(r, CornerRadius::same(5), if resp.hovered() { pal().surface_hi } else { pal().surface }, Stroke::new(1.0_f32, pal().border), StrokeKind::Inside);
        p.text(r.center(), Align2::CENTER_CENTER, &text, font.clone(), if discard { pal().red } else { pal().text });
        if resp.clicked() && (!discard || confirm_discard("this hunk")) {
            let hunk = lines[k + 1..].iter().take_while(|l| l.kind != Kind::Hunk);
            let lines = hunk.filter(|l| matches!(l.kind, Kind::Add | Kind::Del)).map(|l| l.raw).collect();
            acts.push(Act::Patch { lines, discard });
        }
        right = r.left() - 6.0;
    }
}
