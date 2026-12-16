//! Left sidebar: profile switcher, branches, remotes, worktrees, tags, stashes; repo tabs.

use super::*;

#[derive(Default)]
pub(super) struct Tree<'a> {
    pub(super) leaf: Option<&'a Branch>,
    pub(super) kids: BTreeMap<&'a str, Tree<'a>>,
}

impl<'a> Tree<'a> {
    pub(super) fn insert(&mut self, parts: &[&'a str], b: &'a Branch) {
        match parts.split_first() {
            None => self.leaf = Some(b),
            Some((first, rest)) => self.kids.entry(first).or_default().insert(rest, b),
        }
    }
}

/// `main` / `master`, local or on a remote: always listed first.
fn is_main(b: &Branch) -> bool {
    let name = if b.remote { b.name.split_once('/').map_or(b.name.as_str(), |x| x.1) } else { &b.name };
    name == "main" || name == "master"
}

impl App {
    pub(super) fn branch_row(&self, ui: &mut egui::Ui, b: &Branch, label: &str, depth: usize, acts: &mut Vec<Act>) {
        let selected = self.selected_ref.as_deref() == Some(b.name.as_str());
        let repo_name = self.repo.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy()).unwrap_or_default();
        let pinned = !b.remote && self.pins().contains(&b.name);
        let arrows = {
            let mut s = String::new();
            if b.ahead > 0 {
                s += &format!("{}{}", icon::ARROW_UP, b.ahead);
            }
            if b.behind > 0 {
                s += &format!("{}{}", icon::ARROW_DOWN, b.behind);
            }
            s
        };
        let mut pills = vec![];
        if b.head {
            let text = if arrows.is_empty() { "HEAD".to_string() } else { format!("HEAD  {arrows}") };
            pills.push(Pill { text, fill: pal().surface_hi, fg: pal().text });
        } else if !arrows.is_empty() {
            pills.push(Pill { text: arrows, fill: pal().surface_hi, fg: pal().muted });
        }
        if b.merged {
            pills.push(Pill { text: "merged".into(), fill: pal().merged_bg, fg: pal().merged_fg });
        }
        let ic = if pinned { icon::PUSH_PIN } else { icon::GIT_BRANCH };
        let r = sidebar_row(ui, depth, None, ic, if pinned { pal().accent } else { pal().faint }, label, b.head, selected, &pills)
            .on_hover_text(format!("{}\nClick to show, double-click to check out", b.name));
        // `git switch origin/foo` would detach; `git switch foo` creates a tracking branch.
        let local_name = if b.remote { b.name.split_once('/').map(|x| x.1).unwrap_or(&b.name) } else { &b.name };
        if r.double_clicked() && !b.head {
            acts.push(git_act(&["switch", local_name]));
        } else if r.clicked() {
            acts.push(Act::SelectRef(b.name.clone()));
        }
        r.context_menu(|ui| {
            if ui.add_enabled(!b.head, egui::Button::new("Checkout")).clicked() {
                acts.push(git_act(&["switch", local_name]));
                ui.close_menu();
            }
            if ui.add_enabled(!b.head, egui::Button::new("Merge into current branch")).clicked() {
                acts.push(git_act(&["merge", "--no-edit", &b.name]));
                ui.close_menu();
            }
            if ui.add_enabled(!b.head, egui::Button::new("New worktree")).on_hover_text(format!("Checks it out in ../{repo_name}-…, next to this repository")).clicked() {
                let dir = format!("../{repo_name}-{}", local_name.replace('/', "-"));
                acts.push(git_act(&["worktree", "add", &dir, local_name]));
                ui.close_menu();
            }
            let hosted = self.prs.as_ref().is_some_and(|s| s.dest.is_some());
            if !b.remote && hosted && ui.button("Create pull request…").clicked() {
                acts.push(Act::NewPr(b.name.clone()));
                ui.close_menu();
            }
            if !b.remote && ui.button(if pinned { "Unpin" } else { "Pin" }).on_hover_text("Pinned branches are listed at the top and never deleted by branch cleanup").clicked() {
                acts.push(Act::TogglePin(b.name.clone()));
                ui.close_menu();
            }
            if !b.remote && ui.add_enabled(!b.head, egui::Button::new("Delete (safe)")).clicked() {
                acts.push(git_act(&["branch", "-d", &b.name]));
                ui.close_menu();
            }
            // shortcut: assumes remote names have no '/', fine for origin/upstream-style names.
            if let Some((remote, name)) = b.name.split_once('/').filter(|_| b.remote) {
                if ui.button(format!("Delete from {remote}…")).clicked() {
                    ui.close_menu();
                    let sure = rfd::MessageDialog::new()
                        .set_level(rfd::MessageLevel::Warning)
                        .set_title("Delete remote branch")
                        .set_description(format!("Delete \"{name}\" from {remote}? This removes it for everyone."))
                        .set_buttons(rfd::MessageButtons::OkCancel)
                        .show();
                    if sure == rfd::MessageDialogResult::Ok {
                        acts.push(Act::GitBg("Delete remote branch", vec!["push".into(), remote.into(), "--delete".into(), name.into()]));
                    }
                }
            }
            if ui.button("Copy name").clicked() {
                acts.push(Act::Copy(b.name.clone()));
                ui.close_menu();
            }
        });
    }
}

pub(super) struct Pill {
    pub(super) text: String,
    pub(super) fill: Color32,
    pub(super) fg: Color32,
}

/// One sidebar line: optional caret (folders), icon, label, right-aligned pills.
#[allow(clippy::too_many_arguments)]
pub(super) fn sidebar_row(
    ui: &mut egui::Ui,
    depth: usize,
    caret: Option<bool>,
    ic: &str,
    icon_color: Color32,
    label: &str,
    strong: bool,
    selected: bool,
    pills: &[Pill],
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::ZERO, pal().sidebar_sel);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::ZERO, pal().sidebar_hover);
    }
    let cy = rect.center().y;
    let mut x = rect.left() + 6.0 + depth as f32 * 16.0;
    if let Some(open) = caret {
        let c = if open { icon::CARET_DOWN } else { icon::CARET_RIGHT };
        p.text(pos2(x, cy), Align2::LEFT_CENTER, c, FontId::proportional(11.0), pal().faint);
        x += 14.0;
    }
    p.text(pos2(x, cy), Align2::LEFT_CENTER, ic, FontId::proportional(14.0), icon_color);
    x += 22.0;
    let mut right = rect.right() - 6.0;
    for pill in pills.iter().rev() {
        let g = p.layout_no_wrap(pill.text.clone(), bold_font(10.5), pill.fg);
        let r = Rect::from_min_size(pos2(right - g.size().x - 14.0, cy - 9.0), vec2(g.size().x + 14.0, 18.0));
        p.rect_filled(r, CornerRadius::ZERO, pill.fill);
        p.galley(pos2(r.left() + 7.0, cy - g.size().y / 2.0), g, pill.fg);
        right = r.left() - 4.0;
    }
    let font = if strong { bold_font(13.5) } else { FontId::proportional(13.5) };
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), font, pal().text);
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - 4.0 - x).max(0.0));
    let g = ui.fonts(|f| f.layout_job(job));
    p.galley(pos2(x, cy - g.size().y / 2.0), g, pal().text);
    resp
}

pub(super) fn stash_menu(ui: &mut egui::Ui, name: &str, acts: &mut Vec<Act>) {
    for (label, cmd) in [("Apply stash", "apply"), ("Pop stash", "pop"), ("Drop stash", "drop")] {
        if ui.button(label).clicked() {
            acts.push(git_act(&["stash", cmd, name]));
            ui.close_menu();
        }
    }
}

impl App {
    pub(super) fn sidebar(&self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        egui::SidePanel::left("sidebar")
            .resizable(true)
            .default_width(260.0)
            .min_width(200.0)
            .frame(egui::Frame::new().fill(pal().sidebar).inner_margin(Margin { left: 10, right: 10, top: 0, bottom: 8 }))
            .show(ctx, |ui| {
                // Titlebar zone: traffic lights live here, the rest drags the window.
                let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), TOOLBAR_H), Sense::hover());
                drag_window(ui, bar, "sidebar_drag");
                let btn = Rect::from_center_size(pos2(bar.left() + TRAFFIC_LIGHTS_W + 6.0, bar.top() + 22.0), vec2(30.0, 26.0));
                if icon_button_at(ui, btn, "sidebar_toggle", icon::SIDEBAR_SIMPLE, false).on_hover_text("Hide sidebar").clicked() {
                    acts.push(Act::ToggleSidebar);
                }
                let pr = Rect::from_min_max(pos2(btn.right() + 6.0, btn.top()), pos2(bar.right(), btn.bottom()));
                self.profile_switcher(ui, pr, acts);

                if self.repo.is_none() {
                    ui.label(RichText::new("No repository").color(pal().muted));
                    return;
                }
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;

                    section_title(ui, "LOCAL BRANCHES");
                    // main / master first, then pinned branches, then the rest as a tree.
                    let pins = self.pins();
                    let top = |b: &&Branch| !b.remote && (is_main(b) || pins.contains(&b.name));
                    let mut first: Vec<&Branch> = self.branches.iter().filter(top).collect();
                    first.sort_by_key(|b| !is_main(b));
                    for b in first {
                        self.branch_row(ui, b, &b.name, 0, acts);
                    }
                    let mut local = Tree::default();
                    for b in self.branches.iter().filter(|b| !b.remote && !top(b)) {
                        local.insert(&b.name.split('/').collect::<Vec<_>>(), b);
                    }
                    self.tree_ui(ui, &local, "local", 0, acts);

                    section_title(ui, "REMOTES");
                    let mut remote = Tree::default();
                    for b in self.branches.iter().filter(|b| b.remote) {
                        remote.insert(&b.name.split('/').collect::<Vec<_>>(), b);
                    }
                    self.tree_ui(ui, &remote, "remote", 0, acts);

                    if !self.worktrees.is_empty() {
                        section_title(ui, "WORKTREES");
                        let current = self.repo.as_ref().map(|r| r.display().to_string());
                        for w in &self.worktrees {
                            let here = current.as_deref() == Some(w.path.as_str());
                            let name = Path::new(&w.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            let pill = Pill { text: w.branch.clone().unwrap_or_else(|| "detached".into()), fill: pal().surface_hi, fg: pal().muted };
                            let sel = w.branch.is_some() && self.selected_ref == w.branch;
                            let hint = if here { "open in this tab" } else { "Click to show its branch, double-click to open" };
                            let r = sidebar_row(ui, 0, None, icon::TREE_STRUCTURE, if here { pal().accent } else { pal().faint }, &name, here, sel, &[pill])
                                .on_hover_text(format!("{}\n{hint}", w.path));
                            if r.double_clicked() && !here {
                                acts.push(Act::OpenPath(w.path.clone().into()));
                            } else if r.clicked() {
                                if let Some(b) = &w.branch {
                                    acts.push(Act::SelectRef(b.clone()));
                                }
                            }
                            r.context_menu(|ui| {
                                if ui.add_enabled(!here, egui::Button::new("Open in a tab")).clicked() {
                                    acts.push(Act::OpenPath(w.path.clone().into()));
                                    ui.close_menu();
                                }
                                if ui.button("Reveal in file manager").clicked() {
                                    acts.push(Act::OpenFile(w.path.clone().into()));
                                    ui.close_menu();
                                }
                                if ui.button("Copy path").clicked() {
                                    acts.push(Act::Copy(w.path.clone()));
                                    ui.close_menu();
                                }
                                // git refuses when it has uncommitted changes, so nothing is lost.
                                if ui.add_enabled(!w.main && !here, egui::Button::new("Remove worktree")).clicked() {
                                    acts.push(git_act(&["worktree", "remove", &w.path]));
                                    ui.close_menu();
                                }
                            });
                        }
                    }

                    self.prs_sidebar(ui, acts);
                    self.issues_sidebar(ui, acts);

                    if !self.tags.is_empty() {
                        section_title(ui, "TAGS");
                        for t in &self.tags {
                            let sel = self.selected_ref.as_deref() == Some(t.as_str());
                            let r = sidebar_row(ui, 0, None, icon::TAG, pal().orange, t, false, sel, &[]);
                            if r.clicked() {
                                acts.push(Act::SelectRef(t.clone()));
                            }
                            r.context_menu(|ui| {
                                if ui.button("Checkout (detached)").clicked() {
                                    acts.push(git_act(&["switch", "--detach", t]));
                                    ui.close_menu();
                                }
                                if ui.button("Create release…").clicked() {
                                    acts.push(Act::NewRelease(t.clone()));
                                    ui.close_menu();
                                }
                                if ui.button("Copy name").clicked() {
                                    acts.push(Act::Copy(t.clone()));
                                    ui.close_menu();
                                }
                            });
                        }
                    }

                    if !self.stashes.is_empty() {
                        section_title(ui, "STASHES");
                        for s in &self.stashes {
                            let name = s.stash.clone().unwrap_or_default();
                            let sel = self.selected_ref.as_deref() == Some(name.as_str());
                            let r = sidebar_row(ui, 0, None, icon::ARCHIVE_BOX, pal().faint, &s.subject, false, sel, &[])
                                .on_hover_text(format!("{name} · {}\nClick to preview, right-click to apply", s.date));
                            if r.clicked() {
                                acts.push(Act::SelectHash(s.hash.clone(), name.clone()));
                            }
                            r.context_menu(|ui| stash_menu(ui, &name, acts));
                        }
                    }
                    ui.add_space(8.0);
                });
            });
    }

    pub(super) fn profile_switcher(&self, ui: &mut egui::Ui, rect: Rect, acts: &mut Vec<Act>) {
        let p = self.profile();
        let resp = ui.interact(rect, Id::new("profile_switcher"), Sense::click());
        let painter = ui.painter_at(rect);
        if resp.hovered() {
            painter.rect_filled(rect, CornerRadius::ZERO, pal().sidebar_hover);
        }
        let cy = rect.center().y;
        avatar(&painter, pos2(rect.left() + 12.0, cy), &p.name);
        painter.text(pos2(rect.right() - 10.0, cy), Align2::CENTER_CENTER, icon::CARET_DOWN, FontId::proportional(11.0), pal().faint);
        let name_rect = Rect::from_min_max(pos2(rect.left() + 24.0, rect.top()), pos2(rect.right() - 18.0, rect.bottom()));
        ui.painter_at(name_rect).text(pos2(name_rect.left(), cy), Align2::LEFT_CENTER, &p.name, bold_font(13.0), pal().text);

        let popup = ui.make_persistent_id("profile_popup");
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup));
        }
        egui::popup::popup_below_widget(ui, popup, &resp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(230.0);
            ui.label(RichText::new("PROFILES").monospace().size(10.5).color(pal().text));
            for prof in &self.store.profiles {
                let active = prof.id == p.id;
                let mark = if active { icon::CHECK } else { " " };
                let text = RichText::new(format!("{mark}   {}", prof.name)).color(pal().text);
                if ui.add(egui::Button::new(text).frame(false)).clicked() && !active {
                    acts.push(Act::SwitchProfile(prof.id.clone()));
                }
            }
            ui.separator();
            if ui.add(egui::Button::new(format!("{}   New profile", icon::PLUS)).frame(false)).clicked() {
                acts.push(Act::NewProfile);
            }
            if ui.add(egui::Button::new(format!("{}   Manage profiles…", icon::GEAR_SIX)).frame(false)).clicked() {
                acts.push(Act::ManageProfiles);
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Appearance").size(12.5).color(pal().muted));
                for (value, ic, tip) in [("", icon::DESKTOP, "Match the system"), ("light", icon::SUN, "Light"), ("dark", icon::MOON, "Dark")] {
                    if ui.selectable_label(self.store.theme == value, ic).on_hover_text(tip).clicked() {
                        acts.push(Act::SetTheme(value));
                    }
                }
            });
        });
        resp.on_hover_text("Switch profile");
    }

    pub(super) fn repo_tabs(&self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let repos = &self.profile().repos;
        if repos.is_empty() {
            return;
        }
        egui::TopBottomPanel::top("repo_tabs")
            .exact_height(38.0)
            .frame(egui::Frame::new().fill(pal().tabbar).inner_margin(Margin::symmetric(8, 0)).stroke(Stroke::new(1.0_f32, pal().border)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let current = self.repo.as_ref().map(|r| r.display().to_string());
                    for r in repos {
                        let name = Path::new(r).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| r.clone());
                        let active = current.as_deref() == Some(r.as_str());
                        let (tab, close) = repo_tab(ui, &name, active);
                        if close {
                            acts.push(Act::CloseRepo(r.clone()));
                        } else if tab.clicked() && !active {
                            acts.push(Act::SwitchRepo(r.clone()));
                        }
                        tab.on_hover_text(r);
                    }
                    let plus = icon_button(ui, icon::PLUS, false).on_hover_text("Open, clone or create a repository");
                    let popup = ui.make_persistent_id("add_repo_popup");
                    if plus.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(popup));
                    }
                    egui::popup::popup_below_widget(ui, popup, &plus, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                        ui.set_min_width(210.0);
                        if ui.add(egui::Button::new(format!("{}   Open local repository…", icon::FOLDER_OPEN)).frame(false)).clicked() {
                            acts.push(Act::Open);
                        }
                        if ui.add(egui::Button::new(format!("{}   Clone repository…", icon::DOWNLOAD_SIMPLE)).frame(false)).clicked() {
                            acts.push(Act::OpenClone);
                        }
                        if ui.add(egui::Button::new(format!("{}   Create repository…", icon::FOLDER_PLUS)).frame(false)).clicked() {
                            acts.push(Act::OpenCreate);
                        }
                    });
                    if self.repo.is_some() {
                        // History / Docs switch, right-aligned.
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            for (v, label) in [(View::Docs, format!("{}  Docs", icon::TREE_STRUCTURE)), (View::History, format!("{}  History", icon::GIT_COMMIT))] {
                                // An open pull request counts as History for the switch.
                                let on = self.view == v || (v == View::History && self.view == View::PullRequests);
                                if tab_button(ui, &label, on).clicked() && self.view != v {
                                    acts.push(Act::SetView(v));
                                }
                            }
                        });
                    }
                });
            });
    }

    pub(super) fn tree_ui(&self, ui: &mut egui::Ui, t: &Tree, key: &str, depth: usize, acts: &mut Vec<Act>) {
        let mut leaves: Vec<(&str, &Branch)> = t.kids.iter().filter_map(|(seg, n)| Some((*seg, n.leaf?))).collect();
        leaves.sort_by_key(|(_, b)| !is_main(b)); // stable: the rest stays alphabetical
        for (seg, b) in leaves {
            self.branch_row(ui, b, seg, depth, acts);
        }
        for (seg, node) in &t.kids {
            if node.kids.is_empty() {
                continue;
            }
            let k = format!("{key}/{seg}");
            let open = !self.collapsed.contains(&k);
            // Top level of the remotes tree is the remote itself.
            let ic = if key == "remote" && depth == 0 { icon::CLOUD } else { icon::FOLDER_SIMPLE };
            if sidebar_row(ui, depth, Some(open), ic, pal().faint, seg, false, false, &[]).clicked() {
                acts.push(Act::ToggleFolder(k.clone()));
            }
            if open {
                self.tree_ui(ui, node, &k, depth + 1, acts);
            }
        }
    }
}
