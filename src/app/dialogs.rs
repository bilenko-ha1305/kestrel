//! Modal dialogs: profiles (identity, Claude Code, integrations) and clone.

use super::*;

pub(super) fn provider_icon(p: Provider) -> &'static str {
    match p {
        Provider::GitHub => icon::GITHUB_LOGO,
        Provider::GitLab => icon::GITLAB_LOGO,
        Provider::Bitbucket => icon::CODE,
    }
}

pub(super) fn dialog_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(pal().bg)
        .stroke(Stroke::new(1.0_f32, pal().border))
        .corner_radius(12)
        .inner_margin(20)
        .shadow(egui::Shadow { offset: [0, 10], blur: 40, spread: 0, color: Color32::from_black_alpha(40) })
}

pub(super) fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(pal().muted));
}

/// Default folder for new and cloned repositories: ~/Developer, ~/Projects or ~/Code if present.
pub(super) fn dest_parent() -> PathBuf {
    let home = crate::platform::home();
    ["Developer", "Projects", "Code"].iter().map(|d| home.join(d)).find(|d| d.is_dir()).unwrap_or(home)
}

/// Folder name `git clone` would create for a URL.
pub(super) fn dest_name(url: &str) -> Option<String> {
    let last = url.trim().trim_end_matches('/').rsplit(['/', ':']).next()?;
    let name = last.strip_suffix(".git").unwrap_or(last);
    (!name.is_empty() && !url.trim().is_empty()).then(|| name.to_string())
}

pub(super) fn profile_row(ui: &mut egui::Ui, p: &Profile, selected: bool, active: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let painter = ui.painter_at(rect);
    if selected {
        painter.rect_filled(rect, CornerRadius::same(6), pal().surface_hi);
    } else if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(6), pal().surface);
    }
    let cy = rect.center().y;
    avatar(&painter, pos2(rect.left() + 16.0, cy), &p.name);
    painter.text(pos2(rect.left() + 30.0, cy), Align2::LEFT_CENTER, &p.name, if selected { bold_font(13.0) } else { FontId::proportional(13.0) }, pal().text);
    if active {
        painter.circle_filled(pos2(rect.right() - 12.0, cy), 3.5, pal().green);
    }
    resp.on_hover_text(if active { "Active profile" } else { "Click to edit" })
}

pub(super) fn remote_repo_row(ui: &mut egui::Ui, r: &api::RemoteRepo, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let p = ui.painter_at(rect);
    if selected {
        p.rect_filled(rect, CornerRadius::same(6), pal().file_sel);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(6), pal().row_hover);
    }
    let cy = rect.center().y;
    p.text(pos2(rect.left() + 10.0, cy), Align2::LEFT_CENTER, provider_icon(r.provider), FontId::proportional(14.0), pal().muted);
    p.text(pos2(rect.left() + 32.0, cy), Align2::LEFT_CENTER, &r.name, FontId::proportional(13.0), pal().text);
    if r.private {
        p.text(pos2(rect.right() - 10.0, cy), Align2::RIGHT_CENTER, icon::LOCK_SIMPLE, FontId::proportional(12.0), pal().faint);
    }
    resp.on_hover_text(&r.url)
}

impl App {
    pub(super) fn dialogs(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some(mut d) = self.dialog.take() else { return };
        let keep = match &mut d {
            Dialog::Profiles(p) => self.profiles_dialog(ctx, p, acts),
            Dialog::Clone(c) => self.clone_dialog(ctx, c, acts),
            Dialog::Create(c) => self.create_dialog(ctx, c, acts),
            Dialog::Release(r) => self.release_dialog(ctx, r, acts),
            Dialog::Rebase(r) => self.rebase_dialog(ctx, r, acts),
            Dialog::NewPr(d) => self.new_pr_dialog(ctx, d, acts),
            Dialog::NewIssue(d) => self.issue_dialog(ctx, d, acts),
            Dialog::FileHistory(d) => self.file_history_dialog(ctx, d, acts),
        };
        if keep && self.dialog.is_none() {
            self.dialog = Some(d);
        }
    }

    pub(super) fn profiles_dialog(&mut self, ctx: &egui::Context, d: &mut ProfilesDlg, acts: &mut Vec<Act>) -> bool {
        d.sel = d.sel.min(self.store.profiles.len() - 1);
        // Finish a pending "Connect".
        if let Some((prov, rx)) = &d.verifying {
            if let Ok(res) = rx.try_recv() {
                let prov = *prov;
                d.verifying = None;
                let draft = d.drafts.entry(prov).or_default();
                let pid = self.store.profiles[d.sel].id.clone();
                match res.and_then(|login| profiles::set_token(&pid, prov, draft.token.trim()).map(|_| login)) {
                    Ok(login) => {
                        let host = if prov == Provider::Bitbucket { prov.default_host().to_string() } else { draft.host.trim().to_string() };
                        let acct = Account { host, login: login.clone(), auth_user: draft.user.trim().to_string() };
                        self.store.profiles[d.sel].accounts.insert(prov, acct);
                        *draft = Draft::default();
                        if pid == self.store.active {
                            self.apply_profile_env();
                        }
                        self.ok(format!("Connected {} as {login}", prov.label()));
                    }
                    Err(e) => draft.error = Some(e),
                }
            }
        }

        let mut keep = true;
        let modal = egui::Modal::new(Id::new("profiles_modal")).frame(dialog_frame()).show(ctx, |ui| {
            ui.set_width(680.0);
            ui.horizontal(|ui| {
                ui.label(bold("Profiles").size(17.0).color(pal().text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, icon::X, false).clicked() {
                        keep = false;
                    }
                });
            });
            ui.label(RichText::new("Each profile has its own open repositories, commit identity and accounts.").size(12.5).color(pal().muted));
            ui.add_space(12.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(180.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (i, p) in self.store.profiles.iter().enumerate() {
                        if profile_row(ui, p, i == d.sel, p.id == self.store.active).clicked() && i != d.sel {
                            d.sel = i;
                            d.drafts.clear();
                            d.confirm_delete = false;
                        }
                    }
                    ui.add_space(8.0);
                    if ui.add(egui::Button::new(RichText::new(format!("{}  New profile", icon::PLUS)).color(pal().accent)).frame(false)).clicked() {
                        self.store.profiles.push(Profile::new("New profile"));
                        d.sel = self.store.profiles.len() - 1;
                        d.drafts.clear();
                    }
                    if ui.add(egui::Button::new(RichText::new(format!("{}  Import profile…", icon::DOWNLOAD_SIMPLE)).color(pal().accent)).frame(false)).clicked() {
                        if let Some(path) = rfd::FileDialog::new().set_title("Import profile").add_filter("Kestrel profile", &["json"]).pick_file() {
                            match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|j| Profile::import(&j)) {
                                Ok(p) => {
                                    self.ok(format!("Imported {}", p.name));
                                    self.store.profiles.push(p);
                                    d.sel = self.store.profiles.len() - 1;
                                    d.drafts.clear();
                                }
                                Err(e) => self.err(e),
                            }
                        }
                    }
                });
                ui.add(egui::Separator::default().vertical().spacing(20.0));
                // Scrolls when the window is shorter than the form.
                let max_h = (ui.ctx().screen_rect().height() - 190.0).max(240.0);
                egui::ScrollArea::vertical().id_salt("profile_form").max_height(max_h).min_scrolled_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                    ui.vertical(|ui| self.profile_form(ui, d, acts, &mut keep));
                });
            });
        });
        if modal.should_close() {
            keep = false;
        }
        if !keep {
            self.apply_profile_env(); // identity may have changed
            let c = self.profile().claude.clone();
            (self.model, self.mode) = (pick(&MODELS, &c.model), pick(&MODES, &c.mode));
            if c.config_path() != d.active_dir && self.session.take().is_some() {
                // The old session lives in the other config folder; can't resume it from here.
                self.chat.push(Item::Info("Claude config changed; the next message starts a new session.".into()));
            }
        }
        keep
    }

    pub(super) fn profile_form(&mut self, ui: &mut egui::Ui, d: &mut ProfilesDlg, acts: &mut Vec<Act>, keep: &mut bool) {
        let i = d.sel;
        let is_active = self.store.profiles[i].id == self.store.active;
        {
            let p = &mut self.store.profiles[i];
            field_label(ui, "Profile name");
            ui.add(field(&mut p.name).desired_width(f32::INFINITY));
            ui.add_space(6.0);
            field_label(ui, "Commit as");
            ui.horizontal(|ui| {
                ui.add(field(&mut p.git_name).hint_text("Name").desired_width(170.0));
                ui.add(field(&mut p.git_email).hint_text("email@example.com").desired_width(f32::INFINITY));
            });
            ui.label(RichText::new("Leave empty to use your git config.").size(11.5).color(pal().faint));
        }
        ui.add_space(4.0);
        ui.checkbox(&mut self.store.system_identity, "Use the active profile system-wide")
            .on_hover_text("Switching profiles also sets user.name and user.email in your global git config (~/.gitconfig), so terminals and other apps commit as that profile too. Applies to all profiles.");
        ui.add_space(12.0);
        self.claude_card(ui, i, d);
        ui.add_space(12.0);
        list_title(ui, "BRANCH CLEANUP");
        let is_active_profile = is_active && self.repo.is_some();
        egui::Frame::new().stroke(Stroke::new(1.0_f32, pal().border)).corner_radius(8).inner_margin(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let c = &mut self.store.profiles[i].cleanup;
            ui.horizontal(|ui| {
                ui.checkbox(&mut c.enabled, "Delete local branches with no commits for");
                ui.add_enabled(c.enabled, egui::DragValue::new(&mut c.days).range(1..=3650).speed(1.0));
                ui.label(if c.days == 1 { "day" } else { "days" });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let b = ui.add_enabled(is_active_profile, egui::Button::new(RichText::new("Clean up now").size(12.0)).corner_radius(6));
                    if b.on_hover_text("Runs once on the open repository with this number of days").clicked() {
                        acts.push(Act::CleanupBranches);
                    }
                });
            });
            ui.label(
                RichText::new("Runs when a repository opens. Only merged branches are deleted; main, master, develop, dev, trunk, the current branch and branches in worktrees are always kept.")
                    .size(11.5)
                    .color(pal().faint),
            );
        });
        ui.add_space(12.0);
        list_title(ui, "INTEGRATIONS");
        for prov in Provider::ALL {
            self.integration_card(ui, i, prov, d);
            ui.add_space(6.0);
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let can_delete = self.store.profiles.len() > 1;
            let label = if d.confirm_delete { "Click again to delete" } else { "Delete profile" };
            let del = egui::Button::new(RichText::new(format!("{}  {label}", icon::TRASH)).size(12.5).color(if can_delete { pal().red } else { pal().faint })).frame(false);
            if ui.add_enabled(can_delete, del).clicked() {
                if d.confirm_delete {
                    let p = self.store.profiles.remove(i);
                    for prov in Provider::ALL {
                        profiles::delete_token(&p.id, prov);
                    }
                    let _ = profiles::set_ai_key(&p.id, "");
                    d.sel = 0;
                    d.drafts.clear();
                    d.confirm_delete = false;
                    if p.id == self.store.active {
                        acts.push(Act::SwitchProfile(self.store.profiles[0].id.clone()));
                    }
                    return;
                }
                d.confirm_delete = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let done = egui::Button::new(bold("Done").color(pal().on_accent)).fill(pal().accent).corner_radius(6);
                if ui.add(done).clicked() {
                    *keep = false;
                }
                if !is_active && ui.add(egui::Button::new("Switch to this profile").corner_radius(6)).clicked() {
                    acts.push(Act::SwitchProfile(self.store.profiles[i].id.clone()));
                    *keep = false;
                }
                let export = egui::Button::new(format!("{}  Export…", icon::UPLOAD_SIMPLE)).corner_radius(6);
                if ui.add(export).on_hover_text("Save as a file to import elsewhere. Integration tokens are not included.").clicked() {
                    let p = &self.store.profiles[i];
                    let file = format!("{}.kestrel-profile.json", p.name.trim().replace(['/', '\\', ':'], "-"));
                    if let Some(path) = rfd::FileDialog::new().set_title("Export profile").set_file_name(file).add_filter("Kestrel profile", &["json"]).save_file() {
                        match std::fs::write(&path, p.export()) {
                            Ok(()) => self.ok(format!("Exported to {}", path.display())),
                            Err(e) => self.err(format!("Could not export: {e}")),
                        }
                    }
                }
            });
        });
    }

    pub(super) fn claude_card(&mut self, ui: &mut egui::Ui, i: usize, d: &mut ProfilesDlg) {
        list_title(ui, "CLAUDE CODE");
        let key = format!("{}|{}", self.store.profiles[i].id, self.store.profiles[i].claude.config_path().unwrap_or_default());
        // Sign-in status for this profile's config folder; re-checked when the folder changes.
        if let Some((k, rx)) = &d.auth_rx {
            if let Ok(res) = rx.try_recv() {
                d.auth = Some((k.clone(), res));
                d.auth_rx = None;
            }
        }
        let fresh = d.auth.as_ref().is_some_and(|(k, _)| *k == key);
        if !fresh && d.auth_rx.is_none() {
            let env = self.store.profiles[i].claude_env();
            let (tx, rx) = mpsc::channel();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let _ = tx.send(claude::auth_status(&env));
                ctx.request_repaint();
            });
            d.auth_rx = Some((key.clone(), rx));
        }
        egui::Frame::new().stroke(Stroke::new(1.0_f32, pal().border)).corner_radius(8).inner_margin(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon::SPARKLE).size(17.0).color(pal().text));
                ui.label(bold("Claude Code").size(13.5).color(pal().text));
                let backend = &self.store.profiles[i].claude.backend;
                match d.auth.as_ref().filter(|_| fresh) {
                    _ if !backend.is_empty() => {
                        let label = profiles::AI_BACKENDS.iter().find(|(id, _)| id == backend).map_or("", |(_, l)| l);
                        ui.label(RichText::new(format!("Using {label}")).size(12.5).color(pal().muted));
                    }
                    None => {
                        ui.spinner();
                    }
                    Some((_, Ok(Some(who)))) => {
                        ui.label(RichText::new(icon::CHECK_CIRCLE).color(pal().green));
                        ui.label(RichText::new(who).size(12.5).color(pal().muted));
                    }
                    Some((_, Ok(None))) => {
                        ui.label(RichText::new("Not signed in").size(12.5).color(pal().red));
                    }
                    Some((_, Err(e))) => {
                        ui.label(RichText::new(e).size(12.0).color(pal().red));
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Recheck").size(12.0)).frame(false)).clicked() {
                        d.auth = None;
                    }
                    let signed_in = matches!(d.auth.as_ref().filter(|_| fresh), Some((_, Ok(Some(_)))));
                    let label = if signed_in { "Switch account…" } else { "Sign in…" };
                    if ui.add(egui::Button::new(RichText::new(label).size(12.0).color(pal().accent)).frame(false)).on_hover_text("Opens a terminal to sign in; press Recheck when done").clicked() {
                        let dir = self.store.profiles[i].claude.config_path();
                        if let Some(dir) = &dir {
                            let _ = std::fs::create_dir_all(dir);
                        }
                        if let Err(e) = claude::sign_in(dir.as_deref()) {
                            self.err(e);
                        }
                    }
                });
            });
            ui.add_space(4.0);
            let c = &mut self.store.profiles[i].claude;
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 80.0).max(80.0);
                ui.add(field(&mut c.config_dir).hint_text("Default config folder (~/.claude)").desired_width(w))
                    .on_hover_text("CLAUDE_CONFIG_DIR: sign-in, settings, MCP servers and chat history");
                if ui.add(egui::Button::new("Choose…").corner_radius(6)).clicked() {
                    if let Some(p) = rfd::FileDialog::new().set_title("Claude config folder").pick_folder() {
                        c.config_dir = p.display().to_string();
                    }
                }
            });
            ui.horizontal(|ui| {
                let mut model = pick(&MODELS, &c.model);
                let mut mode = pick(&MODES, &c.mode);
                combo(ui, "profile_model", &mut model, &MODELS);
                combo(ui, "profile_mode", &mut mode, &MODES);
                (c.model, c.mode) = (model.into(), mode.into());
            });
            ui.label(RichText::new("Own folder = own account, settings, MCP servers and chat history. Use e.g. ~/.claude-work.").size(11.5).color(pal().faint));
        });
        ui.add_space(8.0);
        self.ai_provider_card(ui, i, d);
    }

    /// Where Claude Code sends its requests: its own sign-in, an Anthropic API key, OpenRouter or
    /// any Anthropic-compatible endpoint (e.g. a LiteLLM proxy in front of OpenAI).
    fn ai_provider_card(&mut self, ui: &mut egui::Ui, i: usize, d: &mut ProfilesDlg) {
        let pid = self.store.profiles[i].id.clone();
        let saved = *d.ai_key_saved.entry(pid.clone()).or_insert_with(|| profiles::ai_key(&pid).is_some());
        egui::Frame::new().stroke(Stroke::new(1.0_f32, pal().border)).corner_radius(8).inner_margin(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let c = &mut self.store.profiles[i].claude;
            ui.horizontal(|ui| {
                ui.label(bold("AI provider").size(13.5).color(pal().text));
                let mut b = pick(&profiles::AI_BACKENDS, &c.backend);
                combo(ui, "ai_backend", &mut b, &profiles::AI_BACKENDS);
                c.backend = b.into();
            });
            if c.backend.is_empty() {
                ui.label(RichText::new("Uses the Claude account signed in above. Pick another provider to use an API key or other models.").size(11.5).color(pal().faint));
                return;
            }
            ui.add_space(4.0);
            if c.backend == "custom" {
                field_label(ui, "Base URL (Anthropic-compatible)");
                ui.add(field(&mut c.base_url).hint_text("http://localhost:4000").desired_width(f32::INFINITY));
            }
            if c.backend != "anthropic" {
                field_label(ui, "Model");
                let hint = if c.backend == "openrouter" { "openai/gpt-5, anthropic/claude-sonnet-4.5, …" } else { "Model id the endpoint expects" };
                ui.add(field(&mut c.backend_model).hint_text(hint).desired_width(f32::INFINITY));
            }
            field_label(ui, "API key");
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 140.0).max(80.0);
                let hint = if saved { "Saved in the credential store" } else { "Paste the key" };
                ui.add(field(&mut d.ai_key).password(true).hint_text(hint).desired_width(w));
                if ui.add_enabled(!d.ai_key.trim().is_empty(), egui::Button::new("Save").corner_radius(6)).clicked() {
                    match profiles::set_ai_key(&pid, d.ai_key.trim()) {
                        Ok(()) => {
                            d.ai_key.clear();
                            d.ai_key_saved.insert(pid.clone(), true);
                        }
                        Err(e) => self.err(e),
                    }
                }
                if saved && ui.add(egui::Button::new(RichText::new("Remove").color(pal().red)).frame(false)).clicked() {
                    let _ = profiles::set_ai_key(&pid, "");
                    d.ai_key_saved.insert(pid.clone(), false);
                }
            });
            let note = match self.store.profiles[i].claude.backend.as_str() {
                "openrouter" => "Claude Code runs on any OpenRouter model, including OpenAI GPT models (e.g. openai/gpt-5). Models without tool use can't edit files.",
                "custom" => "For OpenAI / ChatGPT keys, run an Anthropic-compatible proxy such as LiteLLM and point this at it.",
                _ => "Billed per use on your Anthropic Console account instead of the signed-in plan.",
            };
            ui.label(RichText::new(note).size(11.5).color(pal().faint));
        });
    }

    pub(super) fn integration_card(&mut self, ui: &mut egui::Ui, i: usize, prov: Provider, d: &mut ProfilesDlg) {
        let pid = self.store.profiles[i].id.clone();
        let acct = self.store.profiles[i].accounts.get(&prov).cloned();
        let busy = matches!(&d.verifying, Some((p, _)) if *p == prov);
        egui::Frame::new().stroke(Stroke::new(1.0_f32, pal().border)).corner_radius(8).inner_margin(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(provider_icon(prov)).size(17.0).color(pal().text));
                ui.label(bold(prov.label()).size(13.5).color(pal().text));
                if let Some(a) = &acct {
                    ui.label(RichText::new(icon::CHECK_CIRCLE).color(pal().green));
                    ui.label(RichText::new(format!("{} · {}", a.login, a.host)).size(12.5).color(pal().muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Disconnect").size(12.0).color(pal().red)).frame(false)).clicked() {
                            profiles::delete_token(&pid, prov);
                            self.store.profiles[i].accounts.remove(&prov);
                            if pid == self.store.active {
                                self.apply_profile_env();
                            }
                        }
                    });
                }
            });
            if acct.is_some() {
                return;
            }
            let draft = d.drafts.entry(prov).or_insert_with(|| Draft { host: prov.default_host().into(), ..Default::default() });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if prov == Provider::Bitbucket {
                    ui.add(field(&mut draft.user).hint_text("Username").desired_width(130.0));
                } else {
                    ui.add(field(&mut draft.host).hint_text("Host").desired_width(130.0)).on_hover_text("Change for self-hosted / Enterprise");
                }
                let w = (ui.available_width() - 90.0).max(80.0);
                let hint = if prov == Provider::Bitbucket { "App password" } else { "Access token" };
                ui.add(field(&mut draft.token).password(true).hint_text(hint).desired_width(w));
                let ready = !draft.token.trim().is_empty() && (prov != Provider::Bitbucket || !draft.user.trim().is_empty());
                if busy {
                    ui.spinner();
                } else if ui.add_enabled(ready, egui::Button::new("Connect").corner_radius(6)).clicked() {
                    draft.error = None;
                    let creds = api::Creds {
                        provider: prov,
                        host: draft.host.trim().to_string(),
                        user: draft.user.trim().to_string(),
                        token: draft.token.trim().to_string(),
                    };
                    let (tx, rx) = mpsc::channel();
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(api::verify(&creds));
                        ctx.request_repaint();
                    });
                    d.verifying = Some((prov, rx));
                }
            });
            ui.label(RichText::new(prov.token_help()).size(11.5).color(pal().faint));
            if let Some(e) = &draft.error {
                ui.label(RichText::new(e).size(12.0).color(pal().red));
            }
        });
    }

    pub(super) fn clone_dialog(&mut self, ctx: &egui::Context, d: &mut CloneDlg, acts: &mut Vec<Act>) -> bool {
        if let Some(rx) = &d.loading {
            if let Ok((repos, errors)) = rx.try_recv() {
                (d.repos, d.errors, d.loading) = (repos, errors, None);
            }
        }
        if let Some(rx) = &d.cloning {
            if let Ok(res) = rx.try_recv() {
                d.cloning = None;
                match res {
                    Ok(path) => {
                        acts.push(Act::OpenPath(path));
                        return false;
                    }
                    Err(e) => d.error = Some(e),
                }
            }
        }

        let mut keep = true;
        let has_accounts = !self.profile().accounts.is_empty();
        let modal = egui::Modal::new(Id::new("clone_modal")).frame(dialog_frame()).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.horizontal(|ui| {
                ui.label(bold("Clone repository").size(17.0).color(pal().text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, icon::X, false).clicked() {
                        keep = false;
                    }
                });
            });
            ui.add_space(10.0);
            field_label(ui, "Repository URL");
            ui.add(field(&mut d.url).hint_text("https://github.com/owner/repo.git").desired_width(f32::INFINITY));
            ui.add_space(8.0);
            field_label(ui, "Clone into");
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
            if let Some(name) = dest_name(&d.url) {
                ui.label(RichText::new(format!("Creates {}", d.parent.join(name).display())).size(11.5).color(pal().faint));
            }

            ui.add_space(12.0);
            if has_accounts {
                ui.horizontal(|ui| {
                    list_title(ui, "FROM YOUR ACCOUNTS");
                    if d.loading.is_some() {
                        ui.spinner();
                    }
                });
                ui.add(field(&mut d.filter).hint_text("Search repositories").desired_width(f32::INFINITY));
                ui.add_space(4.0);
                let q = d.filter.to_lowercase();
                egui::ScrollArea::vertical().id_salt("clone_list").max_height(240.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for r in d.repos.iter().filter(|r| r.name.to_lowercase().contains(&q)) {
                        if remote_repo_row(ui, r, d.url == r.url).clicked() {
                            d.url = r.url.clone();
                        }
                    }
                });
                for e in &d.errors {
                    ui.label(RichText::new(e).size(12.0).color(pal().red));
                }
            } else {
                ui.label(
                    RichText::new("Connect GitHub, GitLab or Bitbucket in Manage profiles to pick from your repositories.")
                        .size(12.0)
                        .color(pal().faint),
                );
            }
            if let Some(e) = &d.error {
                ui.add_space(6.0);
                ui.label(RichText::new(e).size(12.0).color(pal().red));
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let name = dest_name(&d.url);
                    let can = name.is_some() && d.cloning.is_none();
                    let btn = egui::Button::new(bold("Clone").color(if can { pal().on_accent } else { pal().faint }))
                        .fill(if can { pal().accent } else { pal().surface })
                        .corner_radius(6);
                    if ui.add_enabled(can, btn).clicked() {
                        let name = name.unwrap_or_default();
                        if d.parent.join(&name).exists() {
                            d.error = Some(format!("{} already exists", d.parent.join(&name).display()));
                        } else {
                            d.error = None;
                            let (parent, url) = (d.parent.clone(), d.url.trim().to_string());
                            let (tx, rx) = mpsc::channel();
                            let ctx = ui.ctx().clone();
                            std::thread::spawn(move || {
                                let res = git::run(&parent, &["clone", &url, &name]).map(|_| parent.join(&name));
                                let _ = tx.send(res);
                                ctx.request_repaint();
                            });
                            d.cloning = Some(rx);
                        }
                    }
                    if ui.add(egui::Button::new("Cancel").corner_radius(6)).clicked() {
                        keep = false;
                    }
                    if d.cloning.is_some() {
                        ui.spinner();
                        ui.label(RichText::new("Cloning…").color(pal().muted));
                    }
                });
            });
        });
        if modal.should_close() && d.cloning.is_none() {
            keep = false;
        }
        keep
    }
}
