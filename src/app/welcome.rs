//! First-run start screen: logo, setup checks (git, Claude Code, identity), open or clone.

use super::*;

pub(super) struct Welcome {
    logo: Option<egui::TextureHandle>,
    /// `git --version`, or why it failed.
    git: Result<String, String>,
    /// Global git identity, shown as hints for the profile's name and email.
    global: (String, String),
    auth: Option<AuthResult>,
    auth_rx: Option<mpsc::Receiver<AuthResult>>,
}

fn git_line(args: &[&str]) -> Result<String, String> {
    let out = crate::platform::command("git").args(args).output().map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

impl Welcome {
    pub(super) fn new(ctx: &egui::Context) -> Self {
        let logo = image::load_from_memory(include_bytes!("../../assets/icon.png")).ok().map(|img| {
            let img = img.to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            ctx.load_texture("welcome_logo", egui::ColorImage::from_rgba_unmultiplied(size, &img), egui::TextureOptions::LINEAR)
        });
        let git = git_line(&["--version"]).and_then(|v| if v.is_empty() { Err("not found".into()) } else { Ok(v) });
        let global = (
            git_line(&["config", "--global", "user.name"]).unwrap_or_default(),
            git_line(&["config", "--global", "user.email"]).unwrap_or_default(),
        );
        Welcome { logo, git, global, auth: None, auth_rx: None }
    }
}

/// One setup row: status icon, title, detail, and room on the right for an action.
fn check_row(ui: &mut egui::Ui, ok: Option<bool>, title: &str, detail: &str, action: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(34.0);
        match ok {
            None => {
                ui.add(egui::Spinner::new().size(16.0));
            }
            Some(true) => {
                ui.label(RichText::new(icon::CHECK_CIRCLE).size(18.0).color(pal().green));
            }
            Some(false) => {
                ui.label(RichText::new(icon::WARNING_CIRCLE).size(18.0).color(pal().amber));
            }
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(bold(title).size(13.5).color(pal().text));
            ui.label(RichText::new(detail).size(12.0).color(pal().muted));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), action);
    });
}

impl App {
    pub(super) fn welcome(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let i = self.active_idx();
        let Some(w) = &mut self.welcome else { return };
        if let Some(rx) = &w.auth_rx {
            if let Ok(res) = rx.try_recv() {
                w.auth = Some(res);
                w.auth_rx = None;
            }
        }
        if w.auth.is_none() && w.auth_rx.is_none() {
            let env = self.store.profiles[i].claude_env();
            let (tx, rx) = mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(claude::auth_status(&env));
                ctx.request_repaint();
            });
            w.auth_rx = Some(rx);
        }
        let mut skip = false;
        let mut error = None;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().sidebar)).show(ctx, |ui| {
            let full = ui.max_rect();
            drag_window(ui, Rect::from_min_size(full.min, vec2(full.width(), TOOLBAR_H)), "welcome_drag");
            let Some(w) = &mut self.welcome else { return };
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.5 - 330.0).max(36.0));
                    if let Some(logo) = &w.logo {
                        ui.add(egui::Image::new(logo).fit_to_exact_size(vec2(96.0, 96.0)));
                    }
                    ui.add_space(10.0);
                    ui.label(bold("Welcome to Kestrel").size(26.0).color(pal().text));
                    ui.add_space(2.0);
                    ui.label(RichText::new("A git client with Claude Code built in.").size(14.0).color(pal().muted));
                    ui.add_space(24.0);

                    let width = 460.0_f32.min(ui.available_width() - 32.0);
                    egui::Frame::new().fill(pal().bg).stroke(Stroke::new(1.0_f32, pal().border)).corner_radius(0).inner_margin(Margin::symmetric(18, 14)).show(ui, |ui| {
                        ui.set_width(width);
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            list_title(ui, "GET SET UP");
                            ui.add_space(4.0);
                            match &w.git {
                                Ok(v) => check_row(ui, Some(true), "git", v, |_| {}),
                                Err(_) => check_row(ui, Some(false), "git", "Not found. Kestrel runs the git command line.", |ui| {
                                    ui.hyperlink_to("Install git", "https://git-scm.com/downloads");
                                }),
                            }
                            ui.separator();
                            let (ok, detail) = match &w.auth {
                                None => (None, "Checking…".to_string()),
                                Some(Ok(Some(who))) => (Some(true), format!("Signed in as {who}")),
                                Some(Ok(None)) => (Some(false), "Installed, not signed in".to_string()),
                                Some(Err(_)) => (Some(false), "Not installed. Needed for the Claude button.".to_string()),
                            };
                            let mut recheck = false;
                            check_row(ui, ok, "Claude Code", &detail, |ui| match &w.auth {
                                Some(Ok(None)) => {
                                    if ui.small_button("Recheck").clicked() {
                                        recheck = true;
                                    }
                                    if ui.button("Sign in…").on_hover_text("Opens a terminal to sign in; press Recheck when done").clicked() {
                                        let dir = self.store.profiles[i].claude.config_path();
                                        if let Some(dir) = &dir {
                                            let _ = std::fs::create_dir_all(dir);
                                        }
                                        if let Err(e) = claude::sign_in(dir.as_deref()) {
                                            error = Some(e);
                                        }
                                    }
                                }
                                Some(Err(_)) => {
                                    if ui.small_button("Recheck").clicked() {
                                        recheck = true;
                                    }
                                    ui.hyperlink_to("Install", "https://claude.com/claude-code");
                                }
                                _ => {}
                            });
                            if recheck {
                                w.auth = None;
                            }
                            ui.separator();
                            let p = &mut self.store.profiles[i];
                            let named = !p.git_name.trim().is_empty() || !w.global.0.is_empty();
                            let mailed = !p.git_email.trim().is_empty() || !w.global.1.is_empty();
                            check_row(ui, Some(named && mailed), "Your name and email", "Recorded in the commits you make", |_| {});
                            ui.horizontal(|ui| {
                                ui.add_space(30.0);
                                let fw = (ui.available_width() - 8.0) / 2.0;
                                let hint = |g: &str, d: &str| if g.is_empty() { d.to_string() } else { g.to_string() };
                                ui.add(field(&mut p.git_name).hint_text(hint(&w.global.0, "Name")).desired_width(fw));
                                ui.add(field(&mut p.git_email).hint_text(hint(&w.global.1, "Email")).desired_width(fw));
                            });
                            ui.add_space(4.0);
                        });
                    });

                    ui.add_space(20.0);
                    ui.horizontal(|ui| {
                        let bw = 170.0;
                        ui.add_space((ui.available_width() - bw * 3.0 - 20.0) / 2.0);
                        let open = egui::Button::new(RichText::new(format!("{}  Open repository…", icon::FOLDER_OPEN)).color(pal().on_accent)).fill(pal().accent);
                        if ui.add_sized([bw, 34.0], open).clicked() {
                            acts.push(Act::Open);
                        }
                        if ui.add_sized([bw, 34.0], egui::Button::new(format!("{}  Clone repository…", icon::DOWNLOAD_SIMPLE)).fill(pal().bg).stroke(Stroke::new(1.0_f32, pal().border_strong))).clicked() {
                            acts.push(Act::OpenClone);
                        }
                        if ui.add_sized([bw, 34.0], egui::Button::new(format!("{}  Create repository…", icon::FOLDER_PLUS)).fill(pal().bg).stroke(Stroke::new(1.0_f32, pal().border_strong))).clicked() {
                            acts.push(Act::OpenCreate);
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(RichText::new("or drop a folder onto this window").size(12.0).color(pal().faint));
                    ui.add_space(14.0);
                    if ui.add(egui::Button::new(RichText::new("Skip for now").size(12.5).color(pal().muted)).frame(false)).clicked() {
                        skip = true;
                    }
                    ui.add_space(24.0);
                });
            });
        });
        if let Some(e) = error {
            self.err(e);
        }
        if skip {
            self.finish_welcome();
        }
    }

    /// Profile name/email edited on the start screen go into git's environment, then the screen is gone for good.
    pub(super) fn finish_welcome(&mut self) {
        self.welcome = None;
        self.store.welcomed = true;
        self.apply_profile_env();
    }
}
