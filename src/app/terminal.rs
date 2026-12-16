//! Claude Code (and plain shells) in embedded terminals at the bottom of the center: several sessions
//! per repository, as tabs or side by side.

use super::*;
use egui_term::{BackendCommand, BackendSettings, ColorPalette, FontSettings, PtyEvent, TerminalBackend, TerminalFont, TerminalTheme, TerminalView};

#[derive(Default)]
struct Sessions {
    list: Vec<TerminalBackend>,
    /// Index of the shown tab.
    active: usize,
}

pub(super) struct Terminals {
    pub(super) open: bool,
    /// Show every session of the repository side by side instead of one tab.
    split: bool,
    /// The terminal that gets the keyboard (set by clicking into it, cleared by clicking elsewhere).
    pub(super) focus: Option<u64>,
    by_repo: HashMap<PathBuf, Sessions>,
    /// Sessions running the user's shell instead of `claude`.
    shells: HashSet<u64>,
    next_id: u64,
    tx: mpsc::Sender<(u64, PtyEvent)>,
    rx: mpsc::Receiver<(u64, PtyEvent)>,
}

impl Default for Terminals {
    fn default() -> Self {
        // One channel for all sessions, kept for the app's life: the library's event thread panics if it closes.
        let (tx, rx) = mpsc::channel();
        Terminals { open: false, split: false, focus: None, by_repo: HashMap::new(), shells: HashSet::new(), next_id: 0, tx, rx }
    }
}

fn hex_str(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// Paper and ink colors; ANSI black / white swap on the light theme so plain text stays readable.
fn term_theme() -> TerminalTheme {
    let (ink, paper, soft) = (hex_str(pal().text), hex_str(pal().bg), hex_str(pal().muted));
    let mut c = ColorPalette { foreground: ink.clone(), background: paper.clone(), ..Default::default() };
    if !is_dark() {
        (c.black, c.white, c.bright_white, c.bright_black) = (paper, ink.clone(), ink, soft);
    }
    TerminalTheme::new(Box::new(c))
}

impl App {
    /// Starts another `claude` for the open repository with the profile's config folder, model and mode,
    /// and shows it.
    pub(super) fn start_claude(&mut self, prompt: Option<&str>) {
        let c = &self.profile().claude;
        let mut args: Vec<String> = vec![];
        if !c.model.is_empty() {
            args.extend(["--model".into(), c.model.clone()]);
        }
        if !c.mode.is_empty() {
            args.extend(["--permission-mode".into(), c.mode.clone()]);
        }
        args.extend(prompt.map(String::from));
        self.start_session(claude::binary().display().to_string(), args, false);
    }

    /// Opens the user's default shell in the open repository, with the same environment as Claude
    /// (so `claude` typed there uses the profile's config folder).
    pub(super) fn start_shell(&mut self) {
        let (program, args) = crate::platform::default_shell();
        self.start_session(program, args, true);
    }

    fn start_session(&mut self, program: String, args: Vec<String>, is_shell: bool) {
        let Some(repo) = self.repo.clone() else {
            self.err("Open a repository first");
            return;
        };
        let mut env = self.profile().claude_env();
        env.push(("TERM".into(), "xterm-256color".into()));
        let (shell, args) = crate::platform::with_env(program, args, &env);
        let t = &mut self.term;
        t.next_id += 1;
        let settings = BackendSettings { shell, args, working_directory: Some(repo.clone()) };
        match TerminalBackend::new(t.next_id, self.ctx.clone(), t.tx.clone(), settings) {
            Ok(b) => {
                let s = t.by_repo.entry(repo).or_default();
                s.list.push(b);
                s.active = s.list.len() - 1;
                if is_shell {
                    t.shells.insert(t.next_id);
                }
                t.open = true;
                t.focus = Some(t.next_id);
            }
            Err(e) => self.err(format!("Could not start the terminal: {e}")),
        }
    }

    /// Types `text` into this repository's Claude session: the shown one, else the newest (starting
    /// one if needed). `send` presses Enter.
    pub(super) fn claude_input(&mut self, text: &str, send: bool) {
        let Some(repo) = self.repo.clone() else { return };
        let shells = &self.term.shells;
        let target = self.term.by_repo.get_mut(&repo).and_then(|s| {
            let i = if s.list.get(s.active).is_some_and(|b| !shells.contains(&b.id)) {
                s.active
            } else {
                s.list.iter().rposition(|b| !shells.contains(&b.id))?
            };
            s.active = i;
            s.list.get_mut(i)
        });
        match target {
            Some(b) => {
                let mut bytes = text.as_bytes().to_vec();
                if send {
                    bytes.push(b'\r');
                }
                b.process_command(BackendCommand::Write(bytes));
                self.term.focus = Some(b.id);
                self.term.open = true;
            }
            None if send => self.start_claude(Some(text)),
            None => {
                self.start_claude(None);
                // Typed ahead: the pty keeps it until Claude Code reads its input.
                if let Some(b) = self.term.by_repo.get_mut(&repo).and_then(|s| s.list.last_mut()) {
                    b.process_command(BackendCommand::Write(text.as_bytes().to_vec()));
                }
            }
        }
    }

    pub(super) fn toggle_terminal(&mut self) {
        if self.term.open {
            self.term.open = false;
            self.term.focus = None;
        } else if self.repo.as_ref().is_some_and(|r| self.term.running(r)) {
            self.term.open = true;
        } else {
            self.start_claude(None);
        }
    }

    pub(super) fn select_claude(&mut self, i: usize) {
        if let Some(s) = self.repo.as_ref().and_then(|r| self.term.by_repo.get_mut(r)) {
            if let Some(b) = s.list.get(i) {
                s.active = i;
                self.term.focus = Some(b.id);
            }
        }
    }

    /// Ends one of this repository's sessions (kills its `claude`).
    pub(super) fn end_claude(&mut self, i: usize) {
        if let Some(id) = self.repo.as_ref().and_then(|r| self.term.by_repo.get(r)).and_then(|s| s.list.get(i)).map(|b| b.id) {
            self.term.remove(id);
        }
    }

    /// Drops sessions whose `claude` exited.
    pub(super) fn poll_terminals(&mut self) {
        let exited: Vec<u64> = self.term.rx.try_iter().filter(|(_, e)| matches!(e, PtyEvent::Exit)).map(|(id, _)| id).collect();
        for id in exited {
            self.term.remove(id);
        }
    }

    pub(super) fn terminal_panel(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some(repo) = self.repo.clone() else { return };
        if !self.term.running(&repo) {
            self.term.open = false;
            return;
        }
        let config = self.profile().claude.config_path();
        let t = &mut self.term;
        let Some(s) = t.by_repo.get_mut(&repo) else { return };
        egui::TopBottomPanel::bottom("terminal")
            .resizable(true)
            .default_height(320.0)
            .min_height(120.0)
            .frame(egui::Frame::new().fill(pal().bg).stroke(Stroke::new(1.0_f32, pal().border_strong)))
            .show(ctx, |ui| {
                // Fill the panel: nested panels don't count toward its height, which egui stores between frames.
                ui.set_min_height(ui.available_height());
                egui::TopBottomPanel::top("terminal_head")
                    .exact_height(32.0)
                    .frame(egui::Frame::new().inner_margin(Margin::symmetric(10, 0)).stroke(Stroke::new(1.0_f32, pal().border)))
                    .show_inside(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::ZERO, pal().accent);
                            ui.label(RichText::new("CLAUDE CODE").monospace().size(10.5).color(pal().text));
                            ui.add_space(8.0);
                            for i in 0..s.list.len() {
                                let shown = t.split || i == s.active;
                                let kind = if t.shells.contains(&s.list[i].id) { "Terminal" } else { "Claude" };
                                if tab_button(ui, &format!("{kind} {}", i + 1), shown).clicked() {
                                    acts.push(Act::SelectClaude(i));
                                }
                                if icon_button(ui, icon::X, false).on_hover_text("End this session").clicked() {
                                    acts.push(Act::EndClaude(i));
                                }
                            }
                            let plus = icon_button(ui, icon::PLUS, false).on_hover_text("New Claude Code session (right-click for more)");
                            if plus.clicked() {
                                acts.push(Act::NewClaude);
                            }
                            plus.context_menu(|ui| {
                                if ui.button(format!("{}  New Claude Code session", icon::SPARKLE)).clicked() {
                                    acts.push(Act::NewClaude);
                                    ui.close_menu();
                                }
                                if ui.button(format!("{}  New terminal", icon::TERMINAL_WINDOW)).clicked() {
                                    acts.push(Act::NewShell);
                                    ui.close_menu();
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, icon::CARET_DOWN, false).on_hover_text("Hide (sessions keep running)").clicked() {
                                    acts.push(Act::ToggleTerminal);
                                }
                                let tip = if t.split { "Show one at a time" } else { "Show all side by side" };
                                if s.list.len() > 1 && icon_button(ui, icon::COLUMNS, t.split).on_hover_text(tip).clicked() {
                                    t.split = !t.split; // view-only state, like a scroll position
                                }
                                if let Some(dir) = &config {
                                    ui.label(RichText::new(dir).monospace().size(10.5).color(pal().faint));
                                }
                            });
                        });
                    });
                egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(Margin::symmetric(8, 6))).show_inside(ui, |ui| {
                    let shown: Vec<usize> = if t.split { (0..s.list.len()).collect() } else { vec![s.active.min(s.list.len() - 1)] };
                    let gap = 8.0;
                    let w = (ui.available_width() - gap * (shown.len() - 1) as f32) / shown.len() as f32;
                    let h = ui.available_height();
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for i in shown {
                            let b = &mut s.list[i];
                            let id = b.id;
                            let view = TerminalView::new(ui, b)
                                .set_focus(t.focus == Some(id))
                                .set_font(TerminalFont::new(FontSettings { font_type: FontId::monospace(13.0) }))
                                .set_theme(term_theme())
                                .set_size(vec2(w, h));
                            let resp = ui.add(view);
                            if t.split && t.focus == Some(id) {
                                ui.painter().rect_stroke(resp.rect.expand(2.0), CornerRadius::ZERO, Stroke::new(1.0_f32, pal().accent), StrokeKind::Outside);
                            }
                            if resp.clicked() {
                                t.focus = Some(id);
                                s.active = i;
                            } else if t.focus == Some(id) && ctx.input(|i| i.pointer.any_pressed()) && !resp.contains_pointer() {
                                t.focus = None;
                            }
                        }
                    });
                });
            });
    }
}

impl Terminals {
    /// A Claude Code session is running for this repository.
    pub(super) fn running(&self, repo: &Path) -> bool {
        self.by_repo.get(repo).is_some_and(|s| !s.list.is_empty())
    }

    /// Ends the sessions of a repository removed from the list.
    pub(super) fn close_repo(&mut self, repo: &Path) {
        self.by_repo.remove(repo);
    }

    /// Drops a session (kills its `claude`); hides the panel when the repository has none left.
    fn remove(&mut self, id: u64) {
        for s in self.by_repo.values_mut() {
            if let Some(i) = s.list.iter().position(|b| b.id == id) {
                s.list.remove(i);
                if s.active >= i && s.active > 0 {
                    s.active -= 1;
                }
            }
        }
        self.by_repo.retain(|_, s| !s.list.is_empty());
        self.shells.remove(&id);
        if self.focus == Some(id) {
            self.focus = None;
        }
    }
}
