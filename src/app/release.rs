//! "Create release" dialog: publishes a GitHub / GitLab release for a commit or tag.

use super::*;
use super::dialogs::{dialog_frame, field_label};

pub(super) struct ReleaseDlg {
    /// Commit hash or tag the release points at, and a label for it.
    target: String,
    label: String,
    /// Where it will be published, or why it can't be.
    dest: Result<(api::Creds, String), String>,
    /// The target is on a remote branch (the host can only tag pushed commits).
    pushed: bool,
    tag: String,
    title: String,
    notes: String,
    draft: bool,
    prerelease: bool,
    sending: Option<mpsc::Receiver<Result<String, String>>>,
    error: Option<String>,
}

/// "v1.2.3" -> "v1.2.4", "release-7" -> "release-8"; no previous tag -> "v0.1.0".
pub(super) fn next_version(prev: Option<&str>) -> String {
    let Some(prev) = prev else { return "v0.1.0".into() };
    let digits = prev.len() - prev.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    match prev[prev.len() - digits..].parse::<u64>() {
        Ok(n) if digits > 0 => format!("{}{}", &prev[..prev.len() - digits], n + 1),
        _ => format!("{prev}-1"),
    }
}

impl App {
    /// `target` is a commit hash or a tag name.
    pub(super) fn open_release_dialog(&mut self, target: String) {
        let Some(repo) = self.repo.clone() else { return };
        let is_tag = self.tags.contains(&target);
        let label = match self.commits.iter().find(|c| c.hash == target) {
            Some(c) => format!("{}  {}", &c.hash[..c.hash.len().min(7)], c.subject),
            None => target.clone(),
        };
        let prev = git::run(&repo, &["describe", "--tags", "--abbrev=0", &format!("{target}^")]).ok().map(|s| s.trim().to_string());
        let tag = if is_tag { target.clone() } else { next_version(prev.as_deref()) };
        let range = match &prev {
            Some(p) => format!("{p}..{target}"),
            None => target.clone(),
        };
        let notes = git::run(&repo, &["log", "--no-merges", "-n", "100", "--format=- %s", &range]).unwrap_or_default();
        let pushed = !git::run(&repo, &["branch", "-r", "--contains", &target]).unwrap_or_default().trim().is_empty();

        let remote = git::run(&repo, &["remote"]).unwrap_or_default();
        let remote = remote.lines().find(|r| *r == "origin").or_else(|| remote.lines().next()).map(String::from);
        let dest = match remote {
            None => Err("This repository has no remote.".to_string()),
            Some(r) => {
                let url = git::run(&repo, &["remote", "get-url", &r]).unwrap_or_default();
                match api::remote_project(&url) {
                    None => Err(format!("Can't tell the host of {r} ({}).", url.trim())),
                    Some((host, project)) => self
                        .profile()
                        .accounts
                        .iter()
                        .find(|(_, a)| a.host == host)
                        .and_then(|(&pr, a)| {
                            let token = self.tokens.get(&pr)?.clone();
                            Some((api::Creds { provider: pr, host: a.host.clone(), user: a.auth_user.clone(), token }, project.clone()))
                        })
                        .ok_or(format!("Connect a {host} account in Manage profiles to publish releases for {project}.")),
                }
            }
        };
        self.dialog = Some(Dialog::Release(ReleaseDlg {
            target,
            label,
            dest,
            pushed,
            title: tag.clone(),
            tag,
            notes: notes.trim_end().to_string(),
            draft: false,
            prerelease: false,
            sending: None,
            error: None,
        }));
    }

    pub(super) fn release_dialog(&mut self, ctx: &egui::Context, d: &mut ReleaseDlg, acts: &mut Vec<Act>) -> bool {
        if let Some(rx) = &d.sending {
            if let Ok(res) = rx.try_recv() {
                d.sending = None;
                match res {
                    Ok(url) => {
                        self.ok(format!("Release {} created", d.tag));
                        ctx.open_url(egui::OpenUrl::new_tab(url));
                        acts.push(Act::GitBg("Fetch", vec!["fetch".into(), "--tags".into()]));
                        return false;
                    }
                    Err(e) => d.error = Some(e),
                }
            }
        }
        let mut keep = true;
        let modal = egui::Modal::new(Id::new("release_modal")).frame(dialog_frame()).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.horizontal(|ui| {
                ui.label(bold("Create release").size(17.0).color(pal().text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, icon::X, false).clicked() {
                        keep = false;
                    }
                });
            });
            match &d.dest {
                Ok((c, project)) => ui.label(RichText::new(format!("{} · {project}", c.provider.label())).size(12.5).color(pal().muted)),
                Err(e) => ui.label(RichText::new(e).size(12.5).color(pal().red)),
            };
            ui.add_space(10.0);
            field_label(ui, "From");
            ui.label(RichText::new(&d.label).size(13.0).color(pal().text));
            if !d.pushed {
                ui.label(RichText::new(format!("{} Not on any remote branch yet: push it first.", icon::WARNING)).size(12.0).color(pal().amber));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    field_label(ui, "Tag");
                    ui.add(field(&mut d.tag).desired_width(170.0));
                });
                ui.vertical(|ui| {
                    field_label(ui, "Title");
                    ui.add(field(&mut d.title).desired_width(f32::INFINITY));
                });
            });
            ui.add_space(8.0);
            field_label(ui, "Notes");
            egui::ScrollArea::vertical().id_salt("release_notes").max_height(220.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut d.notes).margin(vec2(8.0, 6.0)).desired_rows(8).desired_width(f32::INFINITY));
            });
            let github = matches!(&d.dest, Ok((c, _)) if c.provider == Provider::GitHub);
            if github {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut d.draft, "Draft");
                    ui.checkbox(&mut d.prerelease, "Pre-release");
                });
            }
            if let Some(e) = &d.error {
                ui.add_space(6.0);
                ui.label(RichText::new(e).size(12.0).color(pal().red));
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can = d.dest.is_ok() && !d.tag.trim().is_empty() && d.sending.is_none();
                let btn = egui::Button::new(bold("Create release").color(if can { pal().on_accent } else { pal().faint }))
                    .fill(if can { pal().accent } else { pal().surface })
                    .corner_radius(6);
                if ui.add_enabled(can, btn).clicked() {
                    if let Ok((creds, project)) = &d.dest {
                        d.error = None;
                        let (creds, project) = (creds.clone(), project.clone());
                        let r = api::NewRelease {
                            tag: d.tag.trim().into(),
                            target: d.target.clone(),
                            title: if d.title.trim().is_empty() { d.tag.trim().into() } else { d.title.trim().into() },
                            notes: d.notes.clone(),
                            draft: d.draft && github,
                            prerelease: d.prerelease && github,
                        };
                        let (tx, rx) = mpsc::channel();
                        let ctx = ui.ctx().clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(api::create_release(&creds, &project, &r));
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
    use super::next_version;

    #[test]
    fn next_version_bumps_the_last_number() {
        assert_eq!(next_version(Some("v1.2.3")), "v1.2.4");
        assert_eq!(next_version(Some("1.9")), "1.10");
        assert_eq!(next_version(Some("release-7")), "release-8");
        assert_eq!(next_version(Some("stable")), "stable-1");
        assert_eq!(next_version(None), "v0.1.0");
    }
}
