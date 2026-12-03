//! "Create pull request" and "New issue" dialogs for the open repository's origin (GitHub / GitLab).

use super::*;
use super::dialogs::{dialog_frame, field_label};

type Dest = Result<(api::Creds, String), String>;
type Created = Result<(String, Option<String>), String>;

pub(super) struct NewPrDlg {
    dest: Dest,
    head: String,
    base: String,
    /// Branches on origin the pull request can target.
    bases: Vec<String>,
    /// Push `head` to origin first: it has no upstream or has unpushed commits.
    push: bool,
    title: String,
    body: String,
    reviewers: String,
    labels: String,
    draft: bool,
    /// Web page of the new pull request and what couldn't be added to it.
    sending: Option<mpsc::Receiver<Created>>,
    error: Option<String>,
}

pub(super) struct IssueDlg {
    dest: Dest,
    title: String,
    body: String,
    /// Create and switch to "fix/<n>-<title>" once the issue exists.
    start_branch: bool,
    sending: Option<mpsc::Receiver<Result<api::Issue, String>>>,
    error: Option<String>,
}

/// "@ann, bob carl" -> ["ann", "bob", "carl"]; labels split on commas only (they may contain spaces).
fn names(s: &str, spaces: bool) -> Vec<String> {
    s.split(|c: char| c == ',' || (spaces && c.is_whitespace())).map(|x| x.trim().trim_start_matches('@')).filter(|x| !x.is_empty()).map(String::from).collect()
}

/// The pull request template the host would use, from a repository's file list: GitHub looks in
/// .github/, the root and docs/ (any case); GitLab uses .gitlab/merge_request_templates/Default.md.
fn template_path<'a>(files: &[&'a str]) -> Option<&'a str> {
    let wanted = [".github/pull_request_template.md", "pull_request_template.md", "docs/pull_request_template.md", ".gitlab/merge_request_templates/default.md"];
    wanted.iter().find_map(|w| files.iter().copied().find(|f| f.eq_ignore_ascii_case(w)))
}

fn create_button(ui: &mut egui::Ui, label: &str, can: bool) -> bool {
    let btn = egui::Button::new(bold(label).color(if can { pal().on_accent } else { pal().faint })).fill(if can { pal().accent } else { pal().surface }).corner_radius(6);
    ui.add_enabled(can, btn).clicked()
}

fn header(ui: &mut egui::Ui, title: &str, dest: &Dest, keep: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(bold(title).size(17.0).color(pal().text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, icon::X, false).clicked() {
                *keep = false;
            }
        });
    });
    match dest {
        Ok((c, project)) => ui.label(RichText::new(format!("{} · {project}", c.provider.label())).size(12.5).color(pal().muted)),
        Err(e) => ui.label(RichText::new(e).size(12.5).color(pal().red)),
    };
    ui.add_space(10.0);
}

impl App {
    fn dest(&self) -> Dest {
        self.prs.as_ref().and_then(|s| s.dest.clone()).ok_or_else(|| "Needs a GitHub or GitLab origin remote and its account connected in Manage profiles.".into())
    }

    pub(super) fn open_new_pr_dialog(&mut self, head: String) {
        let Some(repo) = self.repo.clone() else { return };
        let bases: Vec<String> = self.branches.iter().filter(|b| b.remote).filter_map(|b| b.name.strip_prefix("origin/")).filter(|n| *n != "HEAD" && *n != head).map(String::from).collect();
        let default = git::run(&repo, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).ok().and_then(|s| s.trim().strip_prefix("origin/").map(String::from));
        let base = default
            .filter(|d| bases.contains(d))
            .or_else(|| ["main", "master"].into_iter().map(String::from).find(|m| bases.contains(m)))
            .or_else(|| bases.first().cloned())
            .unwrap_or_default();
        let log = git::run(&repo, &["log", "--no-merges", "-n", "50", "--format=%s", &format!("origin/{base}..{head}")]).unwrap_or_default();
        let subjects: Vec<&str> = log.lines().collect();
        let title = match subjects.as_slice() {
            [one] => one.to_string(),
            _ => head.rsplit('/').next().unwrap_or(&head).replace(['-', '_'], " "),
        };
        // The template on the base branch, like the host's own form; otherwise the list of commits.
        let tree = format!("origin/{base}");
        let files = git::run(&repo, &["ls-tree", "-r", "--name-only", &tree]).unwrap_or_default();
        let template = template_path(&files.lines().collect::<Vec<_>>()).and_then(|p| git::run(&repo, &["show", &format!("{tree}:{p}")]).ok());
        let mut body = match template {
            Some(t) => t.trim_end().to_string(),
            None if subjects.len() > 1 => subjects.iter().rev().map(|s| format!("- {s}")).collect::<Vec<_>>().join("\n"),
            None => String::new(),
        };
        if let Some(n) = self.issue_of(&head) {
            body = format!("{body}\n\nCloses #{n}").trim_start().to_string();
        }
        let upstream = git::run(&repo, &["rev-parse", "--abbrev-ref", &format!("{head}@{{upstream}}")]).is_ok();
        let push = !upstream || self.branches.iter().any(|b| !b.remote && b.name == head && b.ahead > 0);
        self.dialog = Some(Dialog::NewPr(NewPrDlg {
            dest: self.dest(),
            head,
            base,
            bases,
            push,
            title,
            body,
            reviewers: String::new(),
            labels: String::new(),
            draft: false,
            sending: None,
            error: None,
        }));
    }

    pub(super) fn new_pr_dialog(&mut self, ctx: &egui::Context, d: &mut NewPrDlg, acts: &mut Vec<Act>) -> bool {
        if let Some(rx) = &d.sending {
            if let Ok(res) = rx.try_recv() {
                d.sending = None;
                match res {
                    Ok((url, warn)) => {
                        match warn {
                            Some(w) => self.err(format!("Pull request created, but {w}")),
                            None => self.ok("Pull request created"),
                        }
                        ctx.open_url(egui::OpenUrl::new_tab(url));
                        acts.push(Act::RefreshPrs);
                        return false;
                    }
                    Err(e) => d.error = Some(e),
                }
            }
        }
        let mut keep = true;
        let modal = egui::Modal::new(Id::new("new_pr_modal")).frame(dialog_frame()).show(ctx, |ui| {
            ui.set_width(560.0);
            header(ui, "Create pull request", &d.dest, &mut keep);
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon::GIT_PULL_REQUEST).color(pal().faint));
                ui.label(bold(&d.head).color(pal().text));
                ui.label(RichText::new("into").color(pal().muted));
                egui::ComboBox::from_id_salt("pr_base").selected_text(&d.base).show_ui(ui, |ui| {
                    for b in &d.bases {
                        ui.selectable_value(&mut d.base, b.clone(), b);
                    }
                });
            });
            if d.push {
                ui.label(RichText::new(format!("{} {} is pushed to origin first.", icon::ARROW_UP, d.head)).size(12.0).color(pal().muted));
            }
            ui.add_space(8.0);
            field_label(ui, "Title");
            ui.add(field(&mut d.title).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            field_label(ui, "Description");
            egui::ScrollArea::vertical().id_salt("pr_body").max_height(200.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut d.body).margin(vec2(8.0, 6.0)).desired_rows(7).desired_width(f32::INFINITY));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    field_label(ui, "Reviewers");
                    ui.add(field(&mut d.reviewers).hint_text("usernames").desired_width(260.0));
                });
                ui.vertical(|ui| {
                    field_label(ui, "Labels");
                    ui.add(field(&mut d.labels).hint_text("bug, needs review").desired_width(f32::INFINITY));
                });
            });
            ui.add_space(6.0);
            ui.checkbox(&mut d.draft, "Draft").on_hover_text("Not ready for review yet");
            if let Some(e) = &d.error {
                ui.add_space(6.0);
                ui.label(RichText::new(e).size(12.0).color(pal().red));
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can = d.dest.is_ok() && !d.base.is_empty() && !d.title.trim().is_empty() && d.sending.is_none();
                if create_button(ui, "Create pull request", can) {
                    if let (Ok((creds, project)), Some(repo)) = (&d.dest, self.repo.clone()) {
                        d.error = None;
                        let (creds, project, push) = (creds.clone(), project.clone(), d.push);
                        let pr = api::NewPr {
                            title: d.title.trim().into(),
                            body: d.body.clone(),
                            head: d.head.clone(),
                            base: d.base.clone(),
                            draft: d.draft,
                            reviewers: names(&d.reviewers, true),
                            labels: names(&d.labels, false),
                        };
                        let (tx, rx) = mpsc::channel();
                        let ctx = ui.ctx().clone();
                        std::thread::spawn(move || {
                            let pushed = if push { git::run(&repo, &["push", "-u", "origin", &pr.head]).map(|_| ()) } else { Ok(()) };
                            let _ = tx.send(pushed.and_then(|_| api::create_pr(&creds, &project, &pr)));
                            ctx.request_repaint();
                        });
                        d.sending = Some(rx);
                    }
                }
                if ui.add(egui::Button::new("Cancel").corner_radius(6)).clicked() {
                    keep = false;
                }
                if d.sending.is_some() {
                    ui.spinner();
                }
            });
        });
        if modal.should_close() && d.sending.is_none() {
            keep = false;
        }
        keep
    }

    pub(super) fn open_issue_dialog(&mut self) {
        self.dialog = Some(Dialog::NewIssue(IssueDlg { dest: self.dest(), title: String::new(), body: String::new(), start_branch: false, sending: None, error: None }));
    }

    pub(super) fn issue_dialog(&mut self, ctx: &egui::Context, d: &mut IssueDlg, acts: &mut Vec<Act>) -> bool {
        if let Some(rx) = &d.sending {
            if let Ok(res) = rx.try_recv() {
                d.sending = None;
                match res {
                    Ok(i) => {
                        self.ok(format!("Issue #{} created", i.number));
                        if d.start_branch {
                            acts.push(git_act(&["switch", "-c", &api::issue_branch(i.number, &i.title)]));
                        }
                        acts.push(Act::RefreshPrs);
                        return false;
                    }
                    Err(e) => d.error = Some(e),
                }
            }
        }
        let mut keep = true;
        let modal = egui::Modal::new(Id::new("issue_modal")).frame(dialog_frame()).show(ctx, |ui| {
            ui.set_width(520.0);
            header(ui, "New issue", &d.dest, &mut keep);
            field_label(ui, "Title");
            ui.add(field(&mut d.title).desired_width(f32::INFINITY));
            ui.add_space(8.0);
            field_label(ui, "Description");
            egui::ScrollArea::vertical().id_salt("issue_body").max_height(200.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut d.body).margin(vec2(8.0, 6.0)).desired_rows(6).desired_width(f32::INFINITY));
            });
            ui.add_space(6.0);
            ui.checkbox(&mut d.start_branch, "Start a branch for it").on_hover_text("Creates fix/<number>-<title> from the current commit and switches to it");
            if let Some(e) = &d.error {
                ui.add_space(6.0);
                ui.label(RichText::new(e).size(12.0).color(pal().red));
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can = d.dest.is_ok() && !d.title.trim().is_empty() && d.sending.is_none();
                if create_button(ui, "Create issue", can) {
                    if let Ok((creds, project)) = &d.dest {
                        d.error = None;
                        let (creds, project, title, body) = (creds.clone(), project.clone(), d.title.trim().to_string(), d.body.clone());
                        let (tx, rx) = mpsc::channel();
                        let ctx = ui.ctx().clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(api::create_issue(&creds, &project, &title, &body));
                            ctx.request_repaint();
                        });
                        d.sending = Some(rx);
                    }
                }
                if ui.add(egui::Button::new("Cancel").corner_radius(6)).clicked() {
                    keep = false;
                }
                if d.sending.is_some() {
                    ui.spinner();
                }
            });
        });
        if modal.should_close() && d.sending.is_none() {
            keep = false;
        }
        keep
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn template_path_follows_host_lookup_order() {
        let t = super::template_path;
        assert_eq!(t(&["README.md", "docs/pull_request_template.md", ".github/PULL_REQUEST_TEMPLATE.md"]), Some(".github/PULL_REQUEST_TEMPLATE.md"));
        assert_eq!(t(&["src/main.rs", ".gitlab/merge_request_templates/Default.md"]), Some(".gitlab/merge_request_templates/Default.md"));
        assert_eq!(t(&["src/main.rs"]), None);
    }

    #[test]
    fn names_split_reviewers_and_labels() {
        assert_eq!(super::names("@ann, bob  carl,", true), ["ann", "bob", "carl"]);
        assert_eq!(super::names("bug, good first issue", false), ["bug", "good first issue"]);
    }
}
