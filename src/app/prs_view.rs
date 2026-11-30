//! Pull requests view: open PRs / MRs the profile's accounts created or were asked to review, and one
//! PR opened in the app: description, checks / pipeline, changed files, review.

use super::*;

type Lists = (Vec<api::PullRequest>, Vec<api::PullRequest>, Vec<String>);

pub(super) struct PrsState {
    mine: Vec<api::PullRequest>,
    review: Vec<api::PullRequest>,
    errors: Vec<String>,
    loading: Option<mpsc::Receiver<Lists>>,
    /// Profile the lists were loaded for.
    profile: String,
    /// "host/owner/repo" of the open repository's origin, for the filter.
    here: Option<String>,
    /// Repository the lists are for.
    repo: Option<PathBuf>,
    /// Why there's nothing to load (no hosted origin, or no account for its host).
    notice: Option<String>,
    /// The pull request shown in detail, if any.
    open: Option<OpenPr>,
}

#[derive(Clone, Copy, PartialEq)]
enum PrTab {
    Overview,
    Files,
}

struct OpenPr {
    pr: api::PullRequest,
    creds: api::Creds,
    /// "owner/repo" on the host.
    project: String,
    detail: Option<Result<api::PrDetail, String>>,
    loading: Option<mpsc::Receiver<Result<api::PrDetail, String>>>,
    tab: PrTab,
    file: usize,
    diff: Vec<DiffLine>,
    diff_w: usize,
    md: egui_commonmark::CommonMarkCache,
    review: String,
    sending: Option<mpsc::Receiver<Result<(), String>>>,
}

impl OpenPr {
    fn load(&mut self, ctx: &egui::Context) {
        let (c, project, n) = (self.creds.clone(), self.project.clone(), self.pr.number);
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(api::pr_detail(&c, &project, n));
            ctx.request_repaint();
        });
        self.loading = Some(rx);
    }

    fn select_file(&mut self, i: usize) {
        self.file = i;
        let patch = self.detail.as_ref().and_then(|d| d.as_ref().ok()).and_then(|d| d.files.get(i)).map(|f| f.patch.as_str()).unwrap_or("");
        self.diff = parse_diff(patch);
        self.diff_w = diff_width(&self.diff);
    }
}

impl PrsState {
    /// How many reviews wait for you (shown on the tab).
    pub(super) fn review_count(&self) -> usize {
        self.review.len()
    }
}

impl App {
    /// Starts loading (or reloading) the open repository's lists in the background.
    pub(super) fn load_prs(&mut self, ctx: &egui::Context) {
        let origin = self.repo.as_ref().and_then(|r| {
            let url = git::run(r, &["remote", "get-url", "origin"]).ok()?;
            api::remote_project(&url)
        });
        let here = origin.as_ref().map(|(h, p)| format!("{h}/{p}"));
        // The account for the origin's host.
        let account = origin.as_ref().and_then(|(host, _)| {
            let (&pr, a) = self.profile().accounts.iter().find(|(pr, a)| **pr != Provider::Bitbucket && a.host.eq_ignore_ascii_case(host))?;
            let token = self.tokens.get(&pr)?.clone();
            Some((api::Creds { provider: pr, host: a.host.clone(), user: a.auth_user.clone(), token }, a.login.clone()))
        });
        let notice = match (&origin, &account) {
            (None, _) => Some("This repository has no GitHub or GitLab origin remote.".to_string()),
            (Some((host, _)), None) => Some(format!("Connect a {host} account in Manage profiles to see this repository's pull requests.")),
            _ => None,
        };
        let project = origin.map(|(_, p)| p);
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let (mut mine, mut review, mut errors) = (vec![], vec![], vec![]);
            if let Some((c, login)) = &account {
                match api::pull_requests(c, login, project.as_deref()) {
                    Ok((m, r)) => {
                        // Prefix the host: opening a PR finds its account by it.
                        let tag = |mut v: Vec<api::PullRequest>| {
                            v.iter_mut().for_each(|p| p.repo = format!("{}/{}", c.host, p.repo));
                            v
                        };
                        (mine, review) = (tag(m), tag(r));
                    }
                    Err(e) => errors.push(format!("{}: {e}", c.provider.label())),
                }
            }
            let _ = tx.send((mine, review, errors));
            ctx.request_repaint();
        });
        // Keep showing the old lists while reloading the same repository.
        let prev = self.prs.take().filter(|s| s.repo == self.repo);
        let (mine, review) = prev.map(|s| (s.mine, s.review)).unwrap_or_default();
        let repo = self.repo.clone();
        self.prs = Some(PrsState { mine, review, errors: vec![], loading: Some(rx), profile: self.store.active.clone(), here, repo, notice, open: None });
    }

    /// Shows a pull request in the app (its host must be a connected account).
    fn open_pr(&mut self, pr: api::PullRequest, ctx: &egui::Context) {
        let Some((host, project)) = pr.repo.split_once('/') else { return };
        let creds = self.profile().accounts.iter().find(|(_, a)| a.host == host).and_then(|(&p, a)| {
            Some(api::Creds { provider: p, host: a.host.clone(), user: a.auth_user.clone(), token: self.tokens.get(&p)?.clone() })
        });
        let Some(creds) = creds else {
            self.err(format!("No {host} account in this profile"));
            return;
        };
        let mut o = OpenPr {
            project: project.to_string(),
            pr,
            creds,
            detail: None,
            loading: None,
            tab: PrTab::Overview,
            file: 0,
            diff: vec![],
            diff_w: 0,
            md: Default::default(),
            review: String::new(),
            sending: None,
        };
        o.load(ctx);
        if let Some(st) = &mut self.prs {
            st.open = Some(o);
        }
    }

    pub(super) fn prs_view(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        if self.prs.as_ref().is_none_or(|s| s.profile != self.store.active || s.repo != self.repo) {
            self.load_prs(ctx);
        }
        if self.prs.as_ref().is_some_and(|s| s.open.is_some()) {
            self.pr_detail_view(ctx, acts);
            return;
        }
        let mut open = None;
        let Some(st) = &mut self.prs else { return };
        if let Some(rx) = &st.loading {
            if let Ok((m, r, e)) = rx.try_recv() {
                (st.mine, st.review, st.errors) = (m, r, e);
                st.loading = None;
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().bg).inner_margin(Margin::symmetric(24, 16))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(bold("Pull requests").size(17.0).color(pal().text));
                if let Some(h) = &st.here {
                    let project = h.split_once('/').map(|(_, p)| p).unwrap_or(h);
                    ui.label(RichText::new(project).size(13.0).color(pal().muted));
                }
                if st.loading.is_some() && st.notice.is_none() {
                    ui.spinner();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, icon::ARROW_CLOCKWISE, false).on_hover_text("Refresh").clicked() {
                        acts.push(Act::RefreshPrs);
                    }
                });
            });
            ui.add_space(8.0);
            if let Some(n) = &st.notice {
                ui.label(RichText::new(n).color(pal().muted));
                if st.here.is_some() && ui.add(egui::Button::new(RichText::new("Manage profiles…").color(pal().accent)).frame(false)).clicked() {
                    acts.push(Act::ManageProfiles);
                }
                return;
            }
            for e in &st.errors {
                ui.label(RichText::new(e).size(12.5).color(pal().red));
            }
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for (title, list, empty) in [
                    ("REVIEW REQUESTED", &st.review, "Nothing waiting for your review."),
                    ("CREATED BY YOU", &st.mine, "No open pull requests."),
                ] {
                    let shown: Vec<&api::PullRequest> = list.iter().collect();
                    ui.add_space(6.0);
                    list_title(ui, &format!("{title} · {}", shown.len()));
                    ui.add_space(2.0);
                    if shown.is_empty() && st.loading.is_none() {
                        ui.label(RichText::new(empty).size(12.5).color(pal().faint));
                    }
                    for p in shown {
                        if pr_row(ui, p).clicked() {
                            open = Some(p.clone());
                        }
                    }
                    ui.add_space(10.0);
                }
            });
        });
        if let Some(p) = open {
            self.open_pr(p, ctx);
        }
    }

    fn pr_detail_view(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let here = self.prs.as_ref().and_then(|s| s.here.clone());
        let branches: Vec<String> = self.branches.iter().filter(|b| !b.remote).map(|b| b.name.clone()).collect();
        let busy = self.bg_job.is_some();
        let mut msg: Option<Result<String, String>> = None;
        let Some(o) = self.prs.as_mut().and_then(|s| s.open.as_mut()) else { return };
        if let Some(rx) = &o.loading {
            if let Ok(res) = rx.try_recv() {
                o.loading = None;
                o.detail = Some(res);
                let f = o.file;
                o.select_file(f);
            }
        }
        if let Some(rx) = &o.sending {
            if let Ok(res) = rx.try_recv() {
                o.sending = None;
                msg = Some(res.map(|_| "Review sent".to_string()));
                if msg.as_ref().is_some_and(|m| m.is_ok()) {
                    o.review.clear();
                }
            }
        }
        let mut close = false;
        let mut reload = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().bg).inner_margin(Margin::symmetric(24, 14))).show(ctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new(format!("{}  Pull requests", icon::ARROW_LEFT)).color(pal().muted)).frame(false)).clicked() {
                    close = true;
                }
                if o.loading.is_some() {
                    ui.spinner();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(format!("{}  Open in browser", icon::ARROW_SQUARE_OUT)).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&o.pr.url));
                    }
                    let local = here.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(&o.pr.repo));
                    let checkout = ui
                        .add_enabled(local && !busy, egui::Button::new(format!("{}  Check out", icon::GIT_BRANCH)))
                        .on_hover_text(format!("Fetch into the local branch pr-{} and switch to it", o.pr.number))
                        .on_disabled_hover_text("Open this pull request's repository to check it out");
                    if checkout.clicked() {
                        let n = o.pr.number;
                        let src = if o.creds.provider == Provider::GitLab { format!("merge-requests/{n}/head") } else { format!("pull/{n}/head") };
                        let (branch, remote_ref) = (format!("pr-{n}"), format!("refs/remotes/origin/pr/{n}"));
                        let fetch = vec!["fetch".into(), "origin".into(), format!("+{src}:{remote_ref}")];
                        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
                        let cmds = if branches.contains(&branch) {
                            vec![fetch, s(&["switch", &branch]), s(&["merge", "--ff-only", &remote_ref])]
                        } else {
                            vec![fetch, s(&["switch", "--no-track", "-c", &branch, &remote_ref])]
                        };
                        acts.push(Act::GitBgSeq("Check out", cmds));
                    }
                    if icon_button(ui, icon::ARROW_CLOCKWISE, false).on_hover_text("Reload").clicked() {
                        reload = true;
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(bold(&o.pr.title).size(18.0).color(pal().text));
                if o.pr.draft {
                    ui.label(RichText::new("Draft").size(11.5).color(pal().muted));
                }
            });
            let repo = o.pr.repo.split_once('/').map(|(_, r)| r).unwrap_or(&o.pr.repo);
            let branches_txt = match &o.detail {
                Some(Ok(d)) => format!(" · {} wants to merge {} into {} · {}", o.pr.author, d.head, d.base, d.state),
                _ => format!(" · {}", o.pr.author),
            };
            ui.label(RichText::new(format!("{repo} #{}{branches_txt}", o.pr.number)).size(12.5).color(pal().muted));
            ui.add_space(8.0);
            let nfiles = o.detail.as_ref().and_then(|d| d.as_ref().ok()).map(|d| d.files.len());
            ui.horizontal(|ui| {
                if tab_button(ui, "Overview", o.tab == PrTab::Overview).clicked() {
                    o.tab = PrTab::Overview;
                }
                let files = nfiles.map_or("Files".to_string(), |n| format!("Files  {n}"));
                if tab_button(ui, &files, o.tab == PrTab::Files).clicked() {
                    o.tab = PrTab::Files;
                }
            });
            ui.separator();
            let d = match &o.detail {
                None => return,
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(pal().red));
                    return;
                }
                Some(Ok(d)) => d,
            };
            match o.tab {
                PrTab::Overview => {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        ui.set_max_width(860.0);
                        checks_section(ui, d);
                        ui.add_space(14.0);
                        list_title(ui, "DESCRIPTION");
                        ui.add_space(4.0);
                        if d.body.trim().is_empty() {
                            ui.label(RichText::new("No description.").color(pal().faint));
                        } else {
                            egui_commonmark::CommonMarkViewer::new().show(ui, &mut o.md, &d.body);
                        }
                        ui.add_space(18.0);
                        list_title(ui, "YOUR REVIEW");
                        ui.add_space(4.0);
                        ui.add(egui::TextEdit::multiline(&mut o.review).hint_text("Leave a comment (optional for Approve)").margin(vec2(8.0, 6.0)).desired_rows(4).desired_width(f32::INFINITY));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let idle = o.sending.is_none();
                            let has_text = !o.review.trim().is_empty();
                            let mut send = None;
                            let approve = egui::Button::new(bold("Approve").color(pal().on_accent)).fill(pal().green).corner_radius(6);
                            if ui.add_enabled(idle, approve).clicked() {
                                send = Some(api::Review::Approve);
                            }
                            if o.creds.provider == Provider::GitHub
                                && ui.add_enabled(idle && has_text, egui::Button::new("Request changes").corner_radius(6)).on_disabled_hover_text("Write what should change first").clicked()
                            {
                                send = Some(api::Review::RequestChanges);
                            }
                            if ui.add_enabled(idle && has_text, egui::Button::new("Comment").corner_radius(6)).clicked() {
                                send = Some(api::Review::Comment);
                            }
                            if !idle {
                                ui.spinner();
                            }
                            if let Some(kind) = send {
                                let (c, project, n, body) = (o.creds.clone(), o.project.clone(), o.pr.number, o.review.clone());
                                let (tx, rx) = mpsc::channel();
                                let ctx = ui.ctx().clone();
                                std::thread::spawn(move || {
                                    let _ = tx.send(api::submit_review(&c, &project, n, kind, &body));
                                    ctx.request_repaint();
                                });
                                o.sending = Some(rx);
                            }
                        });
                    });
                }
                PrTab::Files => {
                    let mut pick = None;
                    egui::SidePanel::left("pr_files").resizable(true).default_width(300.0).frame(egui::Frame::new().inner_margin(Margin { right: 8, ..Default::default() })).show_inside(ui, |ui| {
                        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                            for (i, f) in d.files.iter().enumerate() {
                                if file_row(ui, f.status, &f.path, i == o.file, None).0.clicked() {
                                    pick = Some(i);
                                }
                            }
                        });
                    });
                    egui::CentralPanel::default().frame(egui::Frame::new()).show_inside(ui, |ui| {
                        if let Some(f) = d.files.get(o.file) {
                            ui.label(RichText::new(&f.path).monospace().size(12.5).color(pal().text));
                            ui.add_space(4.0);
                            if o.diff.is_empty() {
                                ui.label(RichText::new("No text diff (binary or too large).").color(pal().muted));
                            } else {
                                diff_rows(ui, "pr_diff", &o.diff, o.diff_w);
                            }
                        }
                    });
                    if let Some(i) = pick {
                        o.select_file(i);
                    }
                }
            }
        });
        if reload {
            o.load(ctx);
        }
        if close {
            if let Some(st) = &mut self.prs {
                st.open = None;
            }
        }
        match msg {
            Some(Ok(m)) => self.ok(m),
            Some(Err(e)) => self.err(e),
            None => {}
        }
    }
}

fn check_icon(s: api::CheckState) -> (&'static str, Color32) {
    match s {
        api::CheckState::Success => (icon::CHECK_CIRCLE, pal().green),
        api::CheckState::Failure => (icon::X_CIRCLE, pal().red),
        api::CheckState::Running => (icon::CIRCLE_NOTCH, pal().amber),
        api::CheckState::Pending => (icon::CIRCLE_DASHED, pal().faint),
        api::CheckState::Skipped => (icon::MINUS_CIRCLE, pal().faint),
    }
}

/// Summary ("2 failed · 5 passed") and one row per check / job; click opens its log in the browser.
fn checks_section(ui: &mut egui::Ui, d: &api::PrDetail) {
    use api::CheckState::*;
    ui.horizontal(|ui| {
        list_title(ui, "CHECKS");
        if let Some(url) = &d.pipeline_url {
            ui.hyperlink_to(RichText::new("Pipeline").size(12.0), url);
        }
    });
    if d.checks.is_empty() {
        ui.label(RichText::new("No checks reported for the latest commit.").color(pal().faint));
        return;
    }
    let count = |s| d.checks.iter().filter(|c| c.state == s).count();
    let parts: Vec<String> = [(Failure, "failed"), (Running, "running"), (Pending, "pending"), (Success, "passed"), (Skipped, "skipped")]
        .iter()
        .filter(|&&(s, _)| count(s) > 0)
        .map(|&(s, w)| format!("{} {w}", count(s)))
        .collect();
    let (ic, color) = check_icon(if count(Failure) > 0 {
        Failure
    } else if count(Running) + count(Pending) > 0 {
        Running
    } else {
        Success
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new(ic).size(16.0).color(color));
        ui.label(bold(parts.join(" · ")).color(pal().text));
    });
    ui.add_space(4.0);
    // Failures first, then running / pending, then the rest.
    let mut checks: Vec<&api::Check> = d.checks.iter().collect();
    checks.sort_by_key(|c| match c.state {
        Failure => 0,
        Running => 1,
        Pending => 2,
        Success => 3,
        Skipped => 4,
    });
    for c in checks {
        let (ic, color) = check_icon(c.state);
        let r = ui
            .horizontal(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new(ic).size(14.0).color(color));
                ui.label(RichText::new(&c.name).size(13.0).color(pal().text));
            })
            .response
            .interact(Sense::click());
        if !c.url.is_empty() && r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&c.url).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(&c.url));
        }
    }
}

/// Two-line row: title (+ draft pill), then #number · author · date.
fn pr_row(ui: &mut egui::Ui, p: &api::PullRequest) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(6), pal().row_hover);
    }
    let x = rect.left() + 10.0;
    painter.text(pos2(x, rect.top() + 15.0), Align2::LEFT_CENTER, icon::GIT_PULL_REQUEST, FontId::proportional(15.0), if p.draft { pal().faint } else { pal().green });
    let tx = x + 24.0;
    let mut right = rect.right() - 10.0;
    if p.draft {
        let g = painter.layout_no_wrap("Draft".into(), bold_font(10.5), pal().muted);
        let r = Rect::from_min_size(pos2(right - g.size().x - 14.0, rect.top() + 6.0), vec2(g.size().x + 14.0, 18.0));
        painter.rect_filled(r, CornerRadius::same(9), pal().surface_hi);
        painter.galley(pos2(r.left() + 7.0, r.center().y - g.size().y / 2.0), g, pal().muted);
        right = r.left() - 8.0;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(p.title.clone(), bold_font(13.5), pal().text);
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - tx).max(0.0));
    let g = ui.fonts(|f| f.layout_job(job));
    painter.galley(pos2(tx, rect.top() + 15.0 - g.size().y / 2.0), g, pal().text);
    let meta = format!("#{} · {} · updated {}", p.number, p.author, p.updated);
    painter.text(pos2(tx, rect.top() + 33.0), Align2::LEFT_CENTER, meta, FontId::proportional(12.0), pal().muted);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&p.url)
}
