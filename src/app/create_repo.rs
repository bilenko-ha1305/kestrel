//! "Create repository" dialog: a new folder with .gitignore, README and LICENSE, an initial commit,
//! and optionally a matching repository on GitHub / GitLab that it's pushed to.

use super::dialogs::{dest_parent, dialog_frame, field_label};
use super::*;
use crate::templates;

/// Created folder, plus a warning when the local part worked but publishing didn't.
type Outcome = Result<(PathBuf, Option<String>), String>;

pub(super) struct CreateDlg {
    name: String,
    parent: PathBuf,
    description: String,
    stacks: Vec<&'static str>,
    readme: bool,
    license: &'static str,
    /// Where to publish; None = only on this computer.
    publish: Option<Provider>,
    private: bool,
    running: Option<mpsc::Receiver<Outcome>>,
    error: Option<String>,
}

impl App {
    pub(super) fn open_create_dialog(&mut self) {
        self.dialog = Some(Dialog::Create(CreateDlg {
            name: String::new(),
            parent: dest_parent(),
            description: String::new(),
            stacks: vec![],
            readme: true,
            license: "MIT",
            publish: None,
            private: true,
            running: None,
            error: None,
        }));
    }

    pub(super) fn create_dialog(&mut self, ctx: &egui::Context, d: &mut CreateDlg, acts: &mut Vec<Act>) -> bool {
        if let Some(rx) = &d.running {
            if let Ok(res) = rx.try_recv() {
                d.running = None;
                match res {
                    Ok((dir, warning)) => {
                        acts.push(Act::OpenPath(dir));
                        match warning {
                            Some(w) => self.err(w),
                            None => self.ok(format!("Created {}", d.name.trim())),
                        }
                        return false;
                    }
                    Err(e) => d.error = Some(e),
                }
            }
        }
        // Accounts that can host it (with a saved token).
        let hosts: Vec<(Provider, String)> = self
            .profile()
            .accounts
            .iter()
            .filter(|(p, _)| **p != Provider::Bitbucket && self.tokens.contains_key(p))
            .map(|(p, a)| (*p, format!("{} · {}", p.label(), a.login)))
            .collect();
        let mut keep = true;
        let modal = egui::Modal::new(Id::new("create_modal")).frame(dialog_frame()).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.horizontal(|ui| {
                ui.label(bold("Create repository").size(17.0).color(pal().text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, icon::X, false).clicked() {
                        keep = false;
                    }
                });
            });
            ui.add_space(10.0);
            field_label(ui, "Name");
            ui.add(field(&mut d.name).hint_text("my-project").desired_width(f32::INFINITY));
            let name_ok = templates::valid_name(&d.name);
            if !d.name.trim().is_empty() && !name_ok {
                ui.label(RichText::new("Use letters, digits, '.', '-' and '_'.").size(11.5).color(pal().red));
            }
            ui.add_space(6.0);
            field_label(ui, "Location");
            ui.horizontal(|ui| {
                ui.label(RichText::new(d.parent.display().to_string()).monospace().size(12.0).color(pal().muted));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Choose…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().set_directory(&d.parent).pick_folder() {
                            d.parent = p;
                        }
                    }
                });
            });
            if name_ok {
                ui.label(RichText::new(format!("Creates {}", d.parent.join(d.name.trim()).display())).size(11.5).color(pal().faint));
            }
            ui.add_space(6.0);
            field_label(ui, "Description (optional)");
            ui.add(field(&mut d.description).desired_width(f32::INFINITY));

            ui.add_space(10.0);
            field_label(ui, ".gitignore for");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (name, _) in templates::STACKS {
                    let on = d.stacks.contains(&name);
                    if chip(ui, name, on).clicked() {
                        if on {
                            d.stacks.retain(|s| *s != name);
                        } else {
                            d.stacks.push(name);
                        }
                    }
                }
            });
            ui.label(RichText::new("OS and editor files (.DS_Store, .idea, .vscode, .env) are always ignored.").size(11.5).color(pal().faint));

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                field_label(ui, "License");
                combo(ui, "create_license", &mut d.license, &templates::LICENSES);
                ui.add_space(16.0);
                ui.checkbox(&mut d.readme, "Add README.md");
            });

            ui.add_space(10.0);
            field_label(ui, "Publish");
            ui.horizontal_wrapped(|ui| {
                if chip(ui, "Only on this computer", d.publish.is_none()).clicked() {
                    d.publish = None;
                }
                for (p, label) in &hosts {
                    if chip(ui, label, d.publish == Some(*p)).clicked() {
                        d.publish = Some(*p);
                    }
                }
                if d.publish.is_some() {
                    ui.checkbox(&mut d.private, "Private");
                }
            });
            if hosts.is_empty() {
                ui.label(RichText::new("Connect GitHub or GitLab in Manage profiles to publish it too.").size(11.5).color(pal().faint));
            }

            if let Some(e) = &d.error {
                ui.add_space(6.0);
                ui.label(RichText::new(e).size(12.0).color(pal().red));
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can = name_ok && d.running.is_none();
                let btn = egui::Button::new(bold("Create").color(if can { pal().on_accent } else { pal().faint }))
                    .fill(if can { pal().accent } else { pal().surface })
                    .corner_radius(6);
                if ui.add_enabled(can, btn).clicked() {
                    d.error = None;
                    let p = self.profile();
                    let holder = if p.git_name.trim().is_empty() {
                        git::run(&d.parent, &["config", "user.name"]).map(|s| s.trim().to_string()).unwrap_or_default()
                    } else {
                        p.git_name.trim().to_string()
                    };
                    let creds = d.publish.and_then(|pr| {
                        let a = p.accounts.get(&pr)?;
                        Some(api::Creds { provider: pr, host: a.host.clone(), user: a.auth_user.clone(), token: self.tokens.get(&pr)?.clone() })
                    });
                    let mut r = templates::NewRepo {
                        parent: d.parent.clone(),
                        name: d.name.trim().to_string(),
                        description: d.description.trim().to_string(),
                        stacks: d.stacks.clone(),
                        readme: d.readme,
                        license: d.license.to_string(),
                        license_text: None,
                        holder,
                        year: templates::this_year(),
                    };
                    let private = d.private;
                    let (tx, rx) = mpsc::channel();
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let res = (|| -> Outcome {
                            if !r.license.is_empty() && templates::license(&r.license, r.year, &r.holder).is_none() {
                                r.license_text = Some(api::license_text(&r.license)?);
                            }
                            let dir = templates::create(&r)?;
                            let Some(c) = creds else { return Ok((dir, None)) };
                            let published = api::create_repo(&c, &r.name, &r.description, private).and_then(|url| {
                                git::run(&dir, &["remote", "add", "origin", &url])?;
                                git::run(&dir, &["push", "-u", "origin", "main"])
                            });
                            Ok((dir, published.err().map(|e| format!("Created locally, but publishing to {} failed: {e}", c.provider.label()))))
                        })();
                        let _ = tx.send(res);
                        ctx.request_repaint();
                    });
                    d.running = Some(rx);
                }
                if ui.add(egui::Button::new("Cancel").corner_radius(6)).clicked() {
                    keep = false;
                }
                if d.running.is_some() {
                    ui.spinner();
                }
            });
        });
        if modal.should_close() && d.running.is_none() {
            keep = false;
        }
        keep
    }
}
