//! Pull requests view: open PRs / MRs the profile's accounts created or were asked to review, and one
//! PR opened in the app: description, checks / pipeline, merge, changed files with line comments, review.
//! Also the repository's open issues.

use super::*;

type Lists = (Vec<api::PullRequest>, Vec<api::PullRequest>, Vec<api::Issue>, Vec<String>);

pub(super) struct PrsState {
    mine: Vec<api::PullRequest>,
    review: Vec<api::PullRequest>,
    pub(super) issues: Vec<api::Issue>,
    errors: Vec<String>,
    /// Account and "owner/repo" of the open repository's origin, when it has one we can reach.
    pub(super) dest: Option<(api::Creds, String)>,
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
    /// What is being sent (the success message) and its result.
    sending: Option<(&'static str, mpsc::Receiver<Result<(), String>>)>,
    /// New line comment being written: diff line index, text.
    composer: Option<(usize, String)>,
    /// Reply drafts per thread id.
    replies: HashMap<String, String>,
    merge: api::MergeMethod,
    delete_branch: bool,
    /// Job log shown under the checks: job name, and its last lines once loaded.
    log: Option<(String, Option<LogLines>)>,
    log_rx: Option<mpsc::Receiver<Result<String, String>>>,
}

/// Something to send to the host, picked while drawing.
enum Post {
    Review(api::Review, String),
    Line(api::LineRef, [String; 3], String),
    Reply(String, String),
    Merge(api::MergeMethod, bool),
    Rerun(u64),
}

type LogLines = Result<Vec<String>, String>;

/// Lines of a job log kept for display (the end is where failures are).
const LOG_LINES: usize = 5000;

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

    /// Runs `f` against the host on a thread; `done` is the message shown when it succeeds.
    fn send(&mut self, ctx: &egui::Context, done: &'static str, f: impl FnOnce(&api::Creds, &str, u64) -> Result<(), String> + Send + 'static) {
        let (c, project, n) = (self.creds.clone(), self.project.clone(), self.pr.number);
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f(&c, &project, n));
            ctx.request_repaint();
        });
        self.sending = Some((done, rx));
    }

    fn select_file(&mut self, i: usize) {
        self.file = i;
        self.composer = None;
        let patch = self.detail.as_ref().and_then(|d| d.as_ref().ok()).and_then(|d| d.files.get(i)).map(|f| f.patch.as_str()).unwrap_or("");
        self.diff = parse_diff(patch);
        self.diff_w = diff_width(&self.diff);
    }
}

impl PrsState {
    pub(super) fn has_open(&self) -> bool {
        self.open.is_some()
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
        let dest = account.as_ref().zip(project.clone()).map(|((c, _), p)| (c.clone(), p));
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let (mut mine, mut review, mut issues, mut errors) = (vec![], vec![], vec![], vec![]);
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
                if let Some(p) = &project {
                    match api::issues(c, p) {
                        Ok(i) => issues = i,
                        Err(e) => errors.push(format!("Issues: {e}")),
                    }
                }
            }
            let _ = tx.send((mine, review, issues, errors));
            ctx.request_repaint();
        });
        // Keep showing the old lists while reloading the same repository.
        let prev = self.prs.take().filter(|s| s.repo == self.repo);
        let (mine, review, issues) = prev.map(|s| (s.mine, s.review, s.issues)).unwrap_or_default();
        let repo = self.repo.clone();
        self.prs = Some(PrsState { mine, review, issues, errors: vec![], dest, loading: Some(rx), profile: self.store.active.clone(), here, repo, notice, open: None });
    }

    /// Shows a pull request in the app (its host must be a connected account).
    pub(super) fn open_pr(&mut self, pr: api::PullRequest, ctx: &egui::Context) {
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
            composer: None,
            replies: HashMap::new(),
            merge: api::MergeMethod::Merge,
            delete_branch: true,
            log: None,
            log_rx: None,
        };
        o.load(ctx);
        if let Some(st) = &mut self.prs {
            st.open = Some(o);
        }
    }

    /// Every frame: (re)loads the lists for the open repository and picks up results.
    pub(super) fn poll_prs(&mut self, ctx: &egui::Context) {
        if self.repo.is_none() {
            return;
        }
        if self.prs.as_ref().is_none_or(|s| s.profile != self.store.active || s.repo != self.repo) {
            self.load_prs(ctx);
        }
        if let Some(st) = &mut self.prs {
            if let Some(rx) = &st.loading {
                if let Ok((m, r, i, e)) = rx.try_recv() {
                    (st.mine, st.review, st.issues, st.errors) = (m, r, i, e);
                    st.loading = None;
                }
            }
        }
    }

    /// The open pull request, shown in the main area.
    pub(super) fn prs_view(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        self.pr_detail_view(ctx, acts);
    }

    /// Pull requests section of the sidebar: review requests first, then yours. Click opens one.
    pub(super) fn prs_sidebar(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(st) = &self.prs else { return };
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let n = st.review.len() + st.mine.len();
            let title = if n > 0 { format!("PULL REQUESTS · {n}") } else { "PULL REQUESTS".into() };
            ui.label(RichText::new(title).monospace().size(10.5).color(pal().text));
            if st.loading.is_some() && st.notice.is_none() {
                ui.add(egui::Spinner::new().size(11.0));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let r = ui.add(egui::Button::new(RichText::new(icon::ARROW_CLOCKWISE).size(12.0).color(pal().faint)).frame(false));
                if r.on_hover_text("Reload pull requests and issues").clicked() {
                    acts.push(Act::RefreshPrs);
                }
                let can = st.dest.is_some() && self.branches.iter().any(|b| b.head && !b.remote);
                let r = ui.add_enabled(can, egui::Button::new(RichText::new(icon::PLUS).size(12.0).color(pal().faint)).frame(false));
                if r.on_hover_text(format!("Create a pull request from {}", self.branch)).clicked() {
                    acts.push(Act::NewPr(self.branch.clone()));
                }
            });
        });
        ui.add_space(4.0);
        let note = |ui: &mut egui::Ui, text: &str, color: Color32| {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(text).size(11.5).color(color));
            });
        };
        if let Some(n) = &st.notice {
            note(ui, n, pal().faint);
            return;
        }
        for e in &st.errors {
            note(ui, e, pal().red);
        }
        if st.review.is_empty() && st.mine.is_empty() && st.loading.is_none() && st.errors.is_empty() {
            note(ui, "No open pull requests.", pal().faint);
        }
        let open = st.open.as_ref().filter(|_| self.view == View::PullRequests).map(|o| o.pr.number);
        let rows = st.review.iter().map(|p| (p, true)).chain(st.mine.iter().filter(|p| !st.review.iter().any(|r| r.number == p.number)).map(|p| (p, false)));
        for (p, review) in rows {
            let (ic_color, pill) = if review {
                (pal().accent, Pill { text: "review".into(), fill: pal().hash_pill, fg: pal().accent })
            } else if p.draft {
                (pal().faint, Pill { text: "draft".into(), fill: pal().surface_hi, fg: pal().muted })
            } else {
                (pal().green, Pill { text: format!("#{}", p.number), fill: pal().surface_hi, fg: pal().muted })
            };
            let hint = if review { "Review requested" } else { "Yours" };
            let r = sidebar_row(ui, 0, None, icon::GIT_PULL_REQUEST, ic_color, &p.title, false, open == Some(p.number), &[pill])
                .on_hover_text(format!("{}\n#{} · {} · updated {}\n{hint}", p.title, p.number, p.author, p.updated));
            if r.clicked() {
                acts.push(Act::OpenPr(p.clone()));
            }
        }
    }

    /// Issue a local branch works on: linked by hand, or named after an open issue ("fix/123-…").
    pub(super) fn issue_of(&self, branch: &str) -> Option<u64> {
        let repo = self.repo.as_ref()?.display().to_string();
        let linked = self.profile().issue_links.get(&repo).and_then(|m| m.get(branch)).copied();
        let open = |n: &u64| self.prs.as_ref().is_some_and(|s| s.issues.iter().any(|i| i.number == *n));
        linked.or_else(|| api::branch_issue(branch).filter(open))
    }

    /// Issues section of the sidebar: open issues, their branches; right-click to start or link a branch.
    pub(super) fn issues_sidebar(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(st) = self.prs.as_ref().filter(|s| s.dest.is_some()) else { return };
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let title = if st.issues.is_empty() { "ISSUES".into() } else { format!("ISSUES · {}", st.issues.len()) };
            ui.label(RichText::new(title).monospace().size(10.5).color(pal().text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let r = ui.add(egui::Button::new(RichText::new(icon::PLUS).size(12.0).color(pal().faint)).frame(false));
                if r.on_hover_text("New issue").clicked() {
                    acts.push(Act::NewIssue);
                }
            });
        });
        ui.add_space(4.0);
        let current = self.branches.iter().find(|b| b.head && !b.remote).map(|b| b.name.as_str());
        for i in &st.issues {
            let branch = self.branches.iter().find(|b| !b.remote && self.issue_of(&b.name) == Some(i.number)).map(|b| b.name.as_str());
            let pill = match branch {
                Some(b) => Pill { text: b.rsplit('/').next().unwrap_or(b).into(), fill: pal().hash_pill, fg: pal().accent },
                None => Pill { text: format!("#{}", i.number), fill: pal().surface_hi, fg: pal().muted },
            };
            let linked = branch.map(|b| format!("\nBranch: {b}")).unwrap_or_default();
            let r = sidebar_row(ui, 0, None, icon::CIRCLE, pal().green, &i.title, false, false, &[pill])
                .on_hover_text(format!("{}\n#{} · {} · updated {}{linked}\nClick to open, right-click for branches", i.title, i.number, i.author, i.updated));
            if r.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&i.url));
            }
            r.context_menu(|ui| {
                match branch {
                    Some(b) => {
                        if ui.add_enabled(current != Some(b), egui::Button::new(format!("Check out {b}"))).clicked() {
                            acts.push(git_act(&["switch", b]));
                            ui.close_menu();
                        }
                        if ui.button("Create pull request…").clicked() {
                            acts.push(Act::NewPr(b.into()));
                            ui.close_menu();
                        }
                    }
                    None => {
                        let name = api::issue_branch(i.number, &i.title);
                        if ui.button(format!("Start branch {name}")).on_hover_text("Create it from the current commit and switch to it").clicked() {
                            acts.push(git_act(&["switch", "-c", &name]));
                            ui.close_menu();
                        }
                    }
                }
                if let Some(c) = current.filter(|c| branch != Some(c)) {
                    if ui.button(format!("Link to {c}")).on_hover_text("Its pull request will close this issue").clicked() {
                        acts.push(Act::LinkIssue(c.into(), i.number));
                        ui.close_menu();
                    }
                }
                if ui.button("Copy link").clicked() {
                    acts.push(Act::Copy(i.url.clone()));
                    ui.close_menu();
                }
            });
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
        if let Some(rx) = &o.log_rx {
            if let Ok(res) = rx.try_recv() {
                o.log_rx = None;
                let tail = res.map(|t| {
                    let lines: Vec<&str> = t.lines().collect();
                    lines[lines.len().saturating_sub(LOG_LINES)..].iter().map(|l| l.to_string()).collect()
                });
                if let Some((_, slot)) = &mut o.log {
                    *slot = Some(tail);
                }
            }
        }
        let mut reload = false;
        if let Some((done, rx)) = &o.sending {
            if let Ok(res) = rx.try_recv() {
                let done = *done;
                o.sending = None;
                if res.is_ok() {
                    match done {
                        "Review sent" => o.review.clear(),
                        "Comment added" => o.composer = None,
                        "Reply sent" => o.replies.clear(),
                        "Merged" => {
                            // Merged: the lists change, and the remote branch may be gone.
                            acts.push(Act::RefreshPrs);
                            if here.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(&o.pr.repo)) {
                                acts.push(Act::GitBg("Fetch", vec!["fetch".into(), "--prune".into()]));
                            }
                        }
                        _ => {}
                    }
                    reload = true; // show the new comment, review or state
                }
                msg = Some(res.map(|_| done.to_string()));
            }
        }
        let mut close = false;
        let mut post = None;
        let mut want_log = None;
        let mut close_log = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().bg).inner_margin(Margin::symmetric(24, 14))).show(ctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new(format!("{}  History", icon::ARROW_LEFT)).color(pal().muted)).frame(false)).clicked() {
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
                        match checks_section(ui, d, o.sending.is_none()) {
                            Some(CheckAct::Log(job, name)) => want_log = Some((job, name)),
                            Some(CheckAct::Rerun(job)) => post = Some(Post::Rerun(job)),
                            None => {}
                        }
                        if let Some((name, res)) = &o.log {
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                list_title(ui, &format!("LOG · {name}"));
                                if o.log_rx.is_some() {
                                    ui.spinner();
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(ui, icon::X, false).on_hover_text("Close log").clicked() {
                                        close_log = true;
                                    }
                                });
                            });
                            match res {
                                Some(Ok(lines)) => log_view(ui, lines),
                                Some(Err(e)) => _ = ui.label(RichText::new(e).color(pal().red)),
                                None => {}
                            }
                        }
                        if d.state == "open" {
                            ui.add_space(14.0);
                            list_title(ui, "MERGE");
                            ui.horizontal(|ui| {
                                use api::MergeMethod::*;
                                let github = o.creds.provider == Provider::GitHub;
                                for (m, label, tip) in [(Merge, "Merge commit", "Keep every commit and add a merge commit"), (Squash, "Squash", "Combine the commits into one"), (Rebase, "Rebase", "Replay the commits on the base branch")] {
                                    if (m != Rebase || github) && chip(ui, label, o.merge == m).on_hover_text(tip).clicked() {
                                        o.merge = m;
                                    }
                                }
                                ui.add_space(8.0);
                                ui.checkbox(&mut o.delete_branch, "Delete branch").on_hover_text(format!("Delete {} on the host after merging", d.head));
                                ui.add_space(8.0);
                                let btn = egui::Button::new(bold("Merge").color(pal().on_accent)).fill(pal().green).corner_radius(0);
                                if ui.add_enabled(o.sending.is_none(), btn).clicked() {
                                    post = Some(Post::Merge(o.merge, o.delete_branch));
                                }
                            });
                        }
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
                            let approve = egui::Button::new(bold("Approve").color(pal().on_accent)).fill(pal().green).corner_radius(0);
                            if ui.add_enabled(idle, approve).clicked() {
                                send = Some(api::Review::Approve);
                            }
                            if o.creds.provider == Provider::GitHub
                                && ui.add_enabled(idle && has_text, egui::Button::new("Request changes").corner_radius(0)).on_disabled_hover_text("Write what should change first").clicked()
                            {
                                send = Some(api::Review::RequestChanges);
                            }
                            if ui.add_enabled(idle && has_text, egui::Button::new("Comment").corner_radius(0)).clicked() {
                                send = Some(api::Review::Comment);
                            }
                            if !idle {
                                ui.spinner();
                            }
                            if let Some(kind) = send {
                                post = Some(Post::Review(kind, o.review.clone()));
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
                                let threads: Vec<&api::Thread> = d.threads.iter().filter(|t| t.path == f.path).collect();
                                let idle = o.sending.is_none();
                                match commented_diff(ui, &o.diff, o.diff_w, &threads, &mut o.composer, &mut o.replies, idle) {
                                    Some(Ok((k, body))) => {
                                        let l = &o.diff[k];
                                        let at = api::LineRef { path: f.path.clone(), old_path: f.old_path.clone(), old: l.old, new: l.new };
                                        post = Some(Post::Line(at, d.sha.clone(), body));
                                    }
                                    Some(Err((thread, body))) => post = Some(Post::Reply(thread, body)),
                                    None => {}
                                }
                            }
                        }
                    });
                    if let Some(i) = pick {
                        o.select_file(i);
                    }
                }
            }
        });
        match post {
            Some(Post::Review(kind, body)) => o.send(ctx, "Review sent", move |c, p, n| api::submit_review(c, p, n, kind, &body)),
            Some(Post::Line(at, sha, body)) => o.send(ctx, "Comment added", move |c, p, n| api::comment_line(c, p, n, &sha, &at, &body)),
            Some(Post::Reply(thread, body)) => o.send(ctx, "Reply sent", move |c, p, n| api::reply(c, p, n, &thread, &body)),
            Some(Post::Merge(m, delete)) => o.send(ctx, "Merged", move |c, p, n| api::merge_pr(c, p, n, m, delete)),
            Some(Post::Rerun(job)) => o.send(ctx, "Job restarted", move |c, p, _| api::rerun_job(c, p, job)),
            None => {}
        }
        if close_log {
            (o.log, o.log_rx) = (None, None);
        }
        if let Some((job, name)) = want_log {
            let (c, project) = (o.creds.clone(), o.project.clone());
            let (tx, rx) = mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(api::job_log(&c, &project, job));
                ctx.request_repaint();
            });
            (o.log, o.log_rx) = (Some((name, None)), Some(rx));
        }
        if reload {
            o.load(ctx);
        }
        if close {
            if let Some(st) = &mut self.prs {
                st.open = None;
            }
            acts.push(Act::SetView(View::History));
        }
        match msg {
            Some(Ok(m)) => self.ok(m),
            Some(Err(e)) => self.err(e),
            None => {}
        }
    }
}

/// Status icon of a check; running ones spin.
fn check_mark(ui: &mut egui::Ui, s: api::CheckState, size: f32) {
    let (ic, color) = check_icon(s);
    if s == api::CheckState::Running {
        ui.add(egui::Spinner::new().size(size).color(color));
    } else {
        ui.label(RichText::new(ic).size(size).color(color));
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

enum CheckAct {
    /// Show this job's log (job id, name).
    Log(u64, String),
    Rerun(u64),
}

/// Summary ("2 failed · 5 passed") and one row per check / job; click the name to open it in the browser.
/// Failed jobs offer their log; finished ones can be re-run.
fn checks_section(ui: &mut egui::Ui, d: &api::PrDetail, idle: bool) -> Option<CheckAct> {
    use api::CheckState::*;
    let mut out = None;
    ui.horizontal(|ui| {
        list_title(ui, "CHECKS");
        if let Some(url) = &d.pipeline_url {
            ui.hyperlink_to(RichText::new("Pipeline").size(12.0), url);
        }
    });
    if d.checks.is_empty() {
        ui.label(RichText::new("No checks reported for the latest commit.").color(pal().faint));
        return None;
    }
    let count = |s| d.checks.iter().filter(|c| c.state == s).count();
    let parts: Vec<String> = [(Failure, "failed"), (Running, "running"), (Pending, "pending"), (Success, "passed"), (Skipped, "skipped")]
        .iter()
        .filter(|&&(s, _)| count(s) > 0)
        .map(|&(s, w)| format!("{} {w}", count(s)))
        .collect();
    let overall = if count(Failure) > 0 {
        Failure
    } else if count(Running) + count(Pending) > 0 {
        Running
    } else {
        Success
    };
    ui.horizontal(|ui| {
        check_mark(ui, overall, 16.0);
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
    let link = |ui: &mut egui::Ui, text: &str, enabled: bool| ui.add_enabled(enabled, egui::Button::new(RichText::new(text).size(12.0).color(pal().accent)).frame(false)).clicked();
    for c in checks {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            check_mark(ui, c.state, 14.0);
            let name = ui.add(egui::Label::new(RichText::new(&c.name).size(13.0).color(pal().text)).sense(Sense::click()));
            if !c.url.is_empty() && name.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&c.url).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&c.url));
            }
            if let Some(job) = c.job {
                if c.state == Failure && link(ui, "Log", true) {
                    out = Some(CheckAct::Log(job, c.name.clone()));
                }
                if matches!(c.state, Failure | Success | Skipped) && link(ui, "Re-run", idle) {
                    out = Some(CheckAct::Rerun(job));
                }
            }
        });
    }
    out
}

/// The end of a job log, scrolled to the bottom; error lines in red.
fn log_view(ui: &mut egui::Ui, lines: &[String]) {
    egui::Frame::new().fill(pal().surface).stroke(Stroke::new(1.0_f32, pal().border)).corner_radius(0).inner_margin(Margin::same(8)).show(ui, |ui| {
        let font = FontId::monospace(12.0);
        let row_h = ui.fonts(|f| f.row_height(&font));
        egui::ScrollArea::both().id_salt("job_log").max_height(380.0).auto_shrink([false, true]).stick_to_bottom(true).show_rows(ui, row_h, lines.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for l in &lines[range] {
                let lower = l.to_ascii_lowercase();
                let error = l.starts_with("##[error]") || lower.starts_with("error") || lower.contains(" error:");
                ui.label(RichText::new(l).font(font.clone()).color(if error { pal().red } else { pal().text }));
            }
        });
    });
}

/// A new line comment (diff line index, text) or a reply (thread id, text).
type DiffPost = Result<(usize, String), (String, String)>;

/// Is the thread on this diff line? New-side lines match by new number, removed lines by old number.
fn on_line(t: &api::Thread, l: &DiffLine) -> bool {
    match (t.new_line, t.old_line) {
        (Some(n), _) => l.kind != Kind::Del && l.new == Some(n),
        (None, Some(o)) => l.kind == Kind::Del && l.old == Some(o),
        _ => false,
    }
}

/// A PR file's diff with its line threads under their lines. Click a line to comment on it.
/// Returns a new comment (diff line index, text) or a reply (thread id, text) to send.
// shortcut: draws every row (no virtual scrolling); fine for PR patches, which hosts cap at a few thousand lines.
fn commented_diff(
    ui: &mut egui::Ui,
    lines: &[DiffLine],
    width_chars: usize,
    threads: &[&api::Thread],
    composer: &mut Option<(usize, String)>,
    replies: &mut HashMap<String, String>,
    idle: bool,
) -> Option<DiffPost> {
    let mut out = None;
    let width = diff_width_px(ui, width_chars);
    egui::ScrollArea::both().id_salt("pr_diff").auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        // Threads whose line is no longer in the diff.
        for t in threads.iter().filter(|t| !lines.iter().any(|l| on_line(t, l))) {
            thread_card(ui, t, "Outdated", replies, idle, &mut out);
        }
        for (k, line) in lines.iter().enumerate() {
            let can = matches!(line.kind, Kind::Add | Kind::Del | Kind::Ctx);
            let (rect, resp) = ui.allocate_exact_size(vec2(width, 20.0), if can { Sense::click() } else { Sense::hover() });
            let open = composer.as_ref().is_some_and(|(at, _)| *at == k);
            if ui.is_rect_visible(rect) {
                paint_diff_line(ui, rect, line, open, can && resp.hovered());
            }
            if can && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !open {
                *composer = Some((k, String::new()));
                ui.memory_mut(|m| m.request_focus(Id::new("pr_composer")));
            }
            for t in threads.iter().filter(|t| on_line(t, line)) {
                let n = line.new.or(line.old).unwrap_or(0);
                thread_card(ui, t, &format!("Line {n}"), replies, idle, &mut out);
            }
            if let Some((_, text)) = composer.as_mut().filter(|(at, _)| *at == k) {
                let (mut send, mut cancel) = (false, false);
                card(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(text).id(Id::new("pr_composer")).hint_text("Comment on this line").desired_rows(2).desired_width(f32::INFINITY));
                    ui.horizontal(|ui| {
                        send = ui.add_enabled(idle && !text.trim().is_empty(), egui::Button::new("Comment").corner_radius(0)).clicked();
                        cancel = ui.add(egui::Button::new("Cancel").corner_radius(0)).clicked();
                    });
                });
                if send {
                    out = Some(Ok((k, text.clone())));
                }
                if cancel {
                    *composer = None;
                }
            }
        }
    });
    out
}

/// Indented box under a diff line.
fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(pal().surface)
        .stroke(Stroke::new(1.0_f32, pal().border))
        .corner_radius(0)
        .inner_margin(Margin::same(10))
        .outer_margin(Margin { left: 90, top: 4, bottom: 6, right: 0 })
        .show(ui, |ui| {
            ui.set_width(620.0);
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            add(ui);
        });
}

fn thread_card(ui: &mut egui::Ui, t: &api::Thread, place: &str, replies: &mut HashMap<String, String>, idle: bool, out: &mut Option<DiffPost>) {
    card(ui, |ui| {
        ui.label(RichText::new(place).size(11.0).color(pal().faint));
        for (who, body) in &t.comments {
            ui.label(bold(who).size(12.5).color(pal().text));
            ui.label(RichText::new(body).size(13.0).color(pal().text));
            ui.add_space(4.0);
        }
        let draft = replies.entry(t.id.clone()).or_default();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(draft).hint_text("Reply").desired_width(520.0));
            if ui.add_enabled(idle && !draft.trim().is_empty(), egui::Button::new("Reply").corner_radius(0)).clicked() {
                *out = Some(Err((t.id.clone(), draft.clone())));
            }
        });
    });
}
