use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Key, Layout, Margin, Modifiers, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextStyle, Vec2, pos2, vec2,
};
use egui_phosphor::regular as icon;

use crate::api;
use crate::claude::{self, Ev};
use crate::profiles::{self, Account, Profile, Provider, Store};
use crate::git::{self, Branch, Commit, DiffSource, FileChange};
use crate::graph::{self, Row};

mod theme;
mod sidebar;
mod dialogs;
mod toolbar;
mod chat;
mod graph_view;
mod detail;
mod widgets;
mod docs_view;
mod image_view;
mod welcome;
mod release;
mod prs_view;
mod alerts;
mod create_repo;
mod rebase;
mod compose;
mod file_history;

use theme::*;
use sidebar::*;
use graph_view::*;
use detail::*;
use widgets::*;
use docs_view::DocsState;
use image_view::ImagePreview;

// ---------- state ----------

enum Item {
    User(String),
    Assistant(String),
    Tool { id: String, name: String, summary: String, result: Option<(String, bool)> },
    Info(String),
    Error(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Add,
    Del,
    Ctx,
    Hunk,
    Meta,
}

struct DiffLine {
    kind: Kind,
    old: Option<u32>,
    new: Option<u32>,
    text: String,
    /// Index of the line in the raw diff text (for staging single lines).
    raw: usize,
}

/// Main area: commit history, or the repo's specs / docs / tasks.
#[derive(Clone, Copy, PartialEq)]
enum View {
    History,
    Docs,
    PullRequests,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Commit,  // working copy: stage, commit
    Changes, // a selected commit
}

struct ChatSave {
    items: Vec<Item>,
    session: Option<String>,
    cost: f64,
}

#[derive(Default)]
struct Draft {
    host: String,
    user: String,
    token: String,
    error: Option<String>,
}

/// Who Claude is signed in as (None = signed out).
type AuthResult = Result<Option<String>, String>;

struct ProfilesDlg {
    sel: usize,
    drafts: BTreeMap<Provider, Draft>,
    verifying: Option<(Provider, mpsc::Receiver<Result<String, String>>)>,
    confirm_delete: bool,
    /// Claude sign-in status: (profile id + config folder it is for, result).
    auth: Option<(String, AuthResult)>,
    auth_rx: Option<(String, mpsc::Receiver<AuthResult>)>,
    /// Active profile's Claude folder when the dialog opened.
    active_dir: Option<String>,
    /// AI provider key being typed, and whether each profile has one saved (cached keychain reads).
    ai_key: String,
    ai_key_saved: BTreeMap<String, bool>,
}

struct CloneDlg {
    url: String,
    parent: PathBuf,
    filter: String,
    repos: Vec<api::RemoteRepo>,
    errors: Vec<String>,
    loading: Option<mpsc::Receiver<(Vec<api::RemoteRepo>, Vec<String>)>>,
    cloning: Option<mpsc::Receiver<Result<PathBuf, String>>>,
    error: Option<String>,
}

enum Dialog {
    Profiles(ProfilesDlg),
    Clone(CloneDlg),
    Create(create_repo::CreateDlg),
    Release(release::ReleaseDlg),
    Rebase(rebase::RebaseDlg),
    NewPr(compose::NewPrDlg),
    NewIssue(compose::IssueDlg),
    FileHistory(file_history::FileHistDlg),
}

enum Act {
    Open,
    OpenClone,
    OpenCreate,
    SwitchRepo(String),
    CloseRepo(String),
    SwitchProfile(String),
    NewProfile,
    ManageProfiles,
    OpenPath(PathBuf),
    Git(Vec<String>),
    GitBg(&'static str, Vec<String>),
    /// Several git commands in the background, in order.
    GitBgSeq(&'static str, Vec<Vec<String>>),
    /// `no_verify` skips the pre-commit and commit-msg hooks.
    Commit { no_verify: bool },
    Select(usize),
    SelectRef(String),
    /// Jump to a commit by hash; the label is what to highlight in the sidebar.
    SelectHash(String, String),
    SelectWorking,
    SetTab(Tab),
    Diff(DiffSource),
    /// Select / deselect a `+`/`-` line of the working-copy diff (raw diff line index).
    ToggleLine(usize),
    ClearLines,
    /// Stage (unstaged diff), unstage (staged diff) or `discard` these raw diff lines.
    Patch { lines: BTreeSet<usize>, discard: bool },
    Copy(String),
    Ask(String),
    Send,
    Stop,
    NewChat,
    GenMsg,
    ToggleFolder(String),
    /// Pin / unpin a local branch of the open repository.
    TogglePin(String),
    ToggleSidebar,
    ToggleCommitBody,
    ToggleChat,
    SetView(View),
    /// Select a doc; `true` also scrolls the graph to it.
    SelectDoc(usize, bool),
    CloseDoc,
    RescanDocs,
    /// Put text in the chat box (and focus it) without sending.
    Prefill(String),
    OpenFile(PathBuf),
    /// Open the before/after viewer for the selected image.
    OpenImage,
    /// Delete stale merged branches now (from settings).
    CleanupBranches,
    /// Open the release dialog for a commit hash or tag.
    NewRelease(String),
    /// "light", "dark" or "" (follow the system).
    SetTheme(&'static str),
    RefreshPrs,
    /// Show a pull request in the main area.
    OpenPr(api::PullRequest),
    /// Open the "Create pull request" dialog for this local branch.
    NewPr(String),
    NewIssue,
    /// Link a local branch to an issue number.
    LinkIssue(String, u64),
    /// Open the interactive rebase dialog for the commits from this hash up to HEAD.
    OpenRebase(String),
    /// Add or remove a commit from the multi-selection (Ctrl/Cmd-click).
    TogglePick(usize),
    /// Open the rebase dialog set up to squash the multi-selected commits into the oldest of them.
    OpenSquash,
    /// Run an interactive rebase; `msgs` are (hash, new message) for reworded commits.
    Rebase { base: String, todo: String, msgs: Vec<(String, String)> },
    /// Show a file's history and blame, at this commit (None = working tree).
    FileHistory(String, Option<String>),
}

fn git_act(args: &[&str]) -> Act {
    Act::Git(args.iter().map(|s| s.to_string()).collect())
}

pub struct App {
    repo: Option<PathBuf>,
    branch: String,
    ahead_behind: Option<(u32, u32)>,
    /// A rebase stopped partway and waits for continue / skip / abort.
    rebasing: bool,
    commits: Vec<Commit>,
    rows: Vec<Row>,
    lanes: usize,
    branches: Vec<Branch>,
    tags: Vec<String>,
    stashes: Vec<Commit>,
    /// Reflog of the current branch (HEAD when detached), newest first: the Undo button's history.
    reflog: Vec<git::ReflogEntry>,
    /// Sidebar item last jumped to (branch, tag or stash name), kept highlighted.
    selected_ref: Option<String>,
    /// Row briefly highlighted after a jump: (commit index, start time).
    flash: Option<(usize, f64)>,
    worktrees: Vec<git::Worktree>,
    staged: Vec<FileChange>,
    unstaged: Vec<FileChange>,
    selected: Option<usize>,
    /// Commits Ctrl/Cmd-clicked in the history, by hash, for squashing together.
    picked: Vec<String>,
    tab: Tab,
    commit_body: String,
    /// Show the selected commit's description (collapsed by default).
    body_open: bool,
    commit_files: Vec<(char, String)>,
    diff_source: Option<DiffSource>,
    diff: Vec<DiffLine>,
    /// `git diff` text behind `diff`, and the lines picked in it for staging.
    diff_raw: String,
    diff_sel: BTreeSet<usize>,
    diff_width: usize,
    /// Before / after pictures when the selected file is an image.
    image_preview: Option<ImagePreview>,
    /// Full-size before/after viewer, open over the window.
    image_viewer: Option<image_view::Viewer>,
    commit_msg: String,
    new_branch: String,
    filter: String,
    collapsed: HashSet<String>,
    sidebar_open: bool,
    chat_open: bool,
    scroll_to: Option<usize>,
    status: Option<(String, bool, f64)>,
    now: f64,
    bg_job: Option<(&'static str, mpsc::Receiver<Result<String, String>>)>,
    // chat
    chat: Vec<Item>,
    input: String,
    session: Option<String>,
    model: &'static str,
    mode: &'static str,
    running: Option<claude::Running>,
    stopping: bool,
    cost: f64,
    gen_msg: Option<(claude::Running, String)>,
    // profiles
    store: Store,
    tokens: BTreeMap<Provider, String>,
    /// Parked chats per (profile, repo): sessions live in the profile's Claude config folder.
    chats: HashMap<(String, PathBuf), ChatSave>,
    dialog: Option<Dialog>,
    view: View,
    /// Docs of the open repo, scanned the first time the Docs view is shown.
    docs: Option<DocsState>,
    /// For creating textures outside of drawing code (image previews).
    ctx: egui::Context,
    /// Pull requests view (loaded when first shown).
    prs: Option<prs_view::PrsState>,
    /// Background check for changes made outside Kestrel (terminal, editor): repo it ran for and the result.
    watch: Option<(PathBuf, mpsc::Receiver<String>)>,
    /// When to check next, and the state seen at the last refresh (empty = not known yet).
    watch_next: f64,
    fingerprint: String,
    focused: bool,
    /// Background checks for review requests and approvals (system notifications).
    alerts: alerts::Alerts,
    /// First-run start screen, until a repo is opened or it is skipped.
    welcome: Option<welcome::Welcome>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
        let mut app = App {
            repo: None,
            branch: String::new(),
            ahead_behind: None,
            rebasing: false,
            commits: vec![],
            rows: vec![],
            lanes: 1,
            branches: vec![],
            tags: vec![],
            stashes: vec![],
            reflog: vec![],
            selected_ref: None,
            flash: None,
            worktrees: vec![],
            staged: vec![],
            unstaged: vec![],
            selected: None,
            picked: vec![],
            tab: Tab::Changes,
            commit_body: String::new(),
            body_open: false,
            commit_files: vec![],
            diff_source: None,
            diff: vec![],
            diff_raw: String::new(),
            diff_sel: BTreeSet::new(),
            diff_width: 0,
            image_preview: None,
            image_viewer: None,
            commit_msg: String::new(),
            new_branch: String::new(),
            filter: String::new(),
            collapsed: HashSet::new(),
            sidebar_open: true,
            chat_open: true,
            scroll_to: None,
            status: None,
            now: 0.0,
            bg_job: None,
            chat: vec![],
            input: String::new(),
            session: None,
            model: "",
            mode: "acceptEdits",
            running: None,
            stopping: false,
            cost: 0.0,
            gen_msg: None,
            store: Store::default(),
            tokens: BTreeMap::new(),
            chats: HashMap::new(),
            dialog: None,
            view: View::History,
            docs: None,
            ctx: cc.egui_ctx.clone(),
            welcome: None,
            prs: None,
            alerts: Default::default(),
            watch: None,
            watch_next: 0.0,
            fingerprint: String::new(),
            focused: true,
        };
        let mut store: Store = cc
            .storage
            .and_then(|s| s.get_string("profiles"))
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default();
        if store.profiles.is_empty() {
            // First run (or upgrade from the single-repo version).
            let mut p = Profile::new("Personal");
            if let Some(r) = cc.storage.and_then(|s| s.get_string("repo")) {
                p.repos.push(r.clone());
                p.active_repo = Some(r);
            }
            store.profiles.push(p);
        }
        // Users from before the start screen already have repos: don't greet them.
        store.welcomed |= store.profiles.iter().any(|p| !p.repos.is_empty());
        if !store.profiles.iter().any(|p| p.id == store.active) {
            store.active = store.profiles[0].id.clone();
        }
        let active = store.active.clone();
        app.store = store;
        app.activate_profile(&active);
        if let Some(arg) = std::env::args().nth(1) {
            app.open(Path::new(&arg));
        }
        if !app.store.welcomed {
            app.welcome = Some(welcome::Welcome::new(&cc.egui_ctx));
        }
        app
    }

    // ---------- profiles ----------

    fn active_idx(&self) -> usize {
        self.store.profiles.iter().position(|p| p.id == self.store.active).unwrap_or(0)
    }
    fn profile(&self) -> &Profile {
        &self.store.profiles[self.active_idx()]
    }
    /// Pinned branches of the open repository.
    fn pins(&self) -> &[String] {
        self.repo.as_ref().and_then(|r| self.profile().pinned.get(&r.display().to_string())).map_or(&[], |v| v.as_slice())
    }

    fn profile_mut(&mut self) -> &mut Profile {
        let i = self.active_idx();
        &mut self.store.profiles[i]
    }

    /// Loads the active profile's tokens and points every git call at its identity and credentials.
    fn apply_profile_env(&mut self) {
        let p = self.profile().clone();
        self.tokens = p.accounts.keys().filter_map(|&pr| profiles::token(&p.id, pr).map(|t| (pr, t))).collect();
        git::set_profile_env(p.git_env(&self.tokens));
        if self.store.system_identity {
            let home = crate::platform::home();
            for (key, value) in [("user.name", p.git_name.trim()), ("user.email", p.git_email.trim())] {
                let current = git::run(&home, &["config", "--global", key]).unwrap_or_default();
                if !value.is_empty() && current.trim() != value {
                    if let Err(e) = git::run(&home, &["config", "--global", key, value]) {
                        self.err(format!("Could not set the system git {key}: {e}"));
                    }
                }
            }
        }
    }

    fn activate_profile(&mut self, id: &str) {
        self.stash_chat();
        self.close_repo_state();
        self.store.active = id.to_string();
        self.apply_profile_env();
        let c = &self.profile().claude;
        (self.model, self.mode) = (pick(&MODELS, &c.model), pick(&MODES, &c.mode));
        let p = self.profile();
        if let Some(r) = p.active_repo.clone().or_else(|| p.repos.first().cloned()) {
            self.open(Path::new(&r));
        }
    }

    fn close_repo_state(&mut self) {
        self.repo = None;
        self.docs = None;
        self.branch.clear();
        self.ahead_behind = None;
        self.commits.clear();
        self.rows.clear();
        self.branches.clear();
        self.tags.clear();
        self.stashes.clear();
        self.reflog.clear();
        self.selected_ref = None;
        self.worktrees.clear();
        self.staged.clear();
        self.unstaged.clear();
        self.selected = None;
        self.picked.clear();
        self.commit_body.clear();
        self.commit_files.clear();
        self.diff_source = None;
        self.image_preview = None;
        self.image_viewer = None;
        self.diff.clear();
        self.filter.clear();
    }

    /// Parks the current repo's chat so it comes back when the repo is reopened.
    fn stash_chat(&mut self) {
        if let Some(r) = self.running.take() {
            r.stop();
            self.chat.push(Item::Info("Stopped (switched repository).".into()));
        }
        if let Some(repo) = self.repo.clone() {
            let save = ChatSave { items: std::mem::take(&mut self.chat), session: self.session.take(), cost: self.cost };
            self.chats.insert((self.store.active.clone(), repo), save);
        }
        self.chat.clear();
        self.session = None;
        self.cost = 0.0;
    }

    fn open_clone_dialog(&mut self, ctx: &egui::Context) {
        let parent = dialogs::dest_parent();
        let p = self.profile();
        let creds: Vec<api::Creds> = p
            .accounts
            .iter()
            .filter_map(|(&pr, a)| {
                let token = self.tokens.get(&pr)?.clone();
                Some(api::Creds { provider: pr, host: a.host.clone(), user: a.auth_user.clone(), token })
            })
            .collect();
        let loading = (!creds.is_empty()).then(|| {
            let (tx, rx) = mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let (mut repos, mut errors) = (vec![], vec![]);
                for c in &creds {
                    match api::list_repos(c) {
                        Ok(r) => repos.extend(r),
                        Err(e) => errors.push(format!("{}: {e}", c.provider.label())),
                    }
                }
                let _ = tx.send((repos, errors));
                ctx.request_repaint();
            });
            rx
        });
        self.dialog = Some(Dialog::Clone(CloneDlg {
            url: String::new(),
            parent,
            filter: String::new(),
            repos: vec![],
            errors: vec![],
            loading,
            cloning: None,
            error: None,
        }));
    }

    fn ok(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), false, self.now));
    }
    fn err(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), true, self.now));
    }

    fn changes_count(&self) -> usize {
        let mut paths: HashSet<&str> = self.staged.iter().map(|f| f.path.as_str()).collect();
        paths.extend(self.unstaged.iter().map(|f| f.path.as_str()));
        paths.len()
    }

    fn open(&mut self, path: &Path) {
        match git::toplevel(path) {
            Ok(root) => {
                if self.repo.as_ref() != Some(&root) {
                    self.stash_chat();
                    if let Some(c) = self.chats.remove(&(self.store.active.clone(), root.clone())) {
                        (self.chat, self.session, self.cost) = (c.items, c.session, c.cost);
                    }
                }
                self.close_repo_state();
                self.repo = Some(root.clone());
                let s = root.display().to_string();
                let p = self.profile_mut();
                if !p.repos.contains(&s) {
                    p.repos.push(s.clone());
                }
                p.active_repo = Some(s);
                self.refresh();
                self.cleanup_branches(false);
                if self.changes_count() > 0 {
                    self.select_working();
                } else if !self.commits.is_empty() {
                    self.select_commit(0);
                }
            }
            Err(_) => self.err(format!("{} is not a git repository", path.display())),
        }
    }

    /// Deletes local branches idle for the profile's number of days, if cleanup is on (or `manual`).
    /// `git branch -d` refuses unmerged branches, so no commits are lost.
    fn cleanup_branches(&mut self, manual: bool) {
        let c = self.profile().cleanup.clone();
        let Some(repo) = self.repo.clone() else { return };
        if !c.enabled && !manual {
            return;
        }
        let pins = self.pins();
        let keep: Vec<&str> = self.worktrees.iter().filter_map(|w| w.branch.as_deref()).chain(pins.iter().map(String::as_str)).collect();
        let stale = git::stale_branches(&repo, c.days, &keep);
        let (deleted, kept): (Vec<String>, Vec<String>) = stale.into_iter().partition(|b| git::run(&repo, &["branch", "-d", b]).is_ok());
        let kept_note = if kept.is_empty() { String::new() } else { format!(" ({} not merged, kept)", kept.len()) };
        if !deleted.is_empty() {
            self.refresh();
            let s = if deleted.len() == 1 { "" } else { "es" };
            self.ok(format!("Deleted {} stale branch{s}: {}{kept_note}", deleted.len(), deleted.join(", ")));
        } else if manual {
            self.ok(format!("No merged branches older than {} days{kept_note}", c.days));
        }
    }

    fn refresh(&mut self) {
        let Some(repo) = self.repo.clone() else { return };
        self.fingerprint.clear(); // the next background check records the new state without refreshing again
        if let Some(d) = &mut self.docs {
            d.stale = true; // rescanned when the Docs view is next shown
        }
        let sel_hash = self.selected.and_then(|i| self.commits.get(i)).map(|c| c.hash.clone());

        let branch = git::run(&repo, &["branch", "--show-current"]).unwrap_or_default();
        self.branch = if branch.trim().is_empty() { "detached HEAD".into() } else { branch.trim().into() };
        self.ahead_behind = git::ahead_behind(&repo);
        self.rebasing = git::rebase_in_progress(&repo);
        self.branches = git::branches(&repo).unwrap_or_default();
        self.tags = git::tags(&repo);
        self.stashes = git::stashes(&repo);
        self.reflog = git::reflog(&repo, if branch.trim().is_empty() { "HEAD" } else { branch.trim() }, 30);
        self.worktrees = git::worktrees(&repo);
        match git::status(&repo) {
            Ok((s, u)) => (self.staged, self.unstaged) = (s, u),
            Err(e) => self.err(e),
        }
        match git::log(&repo, LOG_LIMIT) {
            Ok(mut c) => {
                git::insert_stashes(&mut c, &self.stashes);
                self.commits = c;
            }
            Err(e) => {
                self.commits.clear();
                self.err(e);
            }
        }
        (self.rows, self.lanes) = graph::build(&self.commits);

        self.selected = sel_hash.and_then(|h| self.commits.iter().position(|c| c.hash == h));
        if self.selected.is_none() {
            self.commit_files.clear();
            self.commit_body.clear();
        }
        // Working-copy diffs go stale when files change; commit diffs don't.
        if let Some(src) = self.diff_source.clone() {
            if !matches!(src, DiffSource::Commit { .. }) {
                self.load_diff(src);
            }
        }
    }

    fn load_diff(&mut self, src: DiffSource) {
        let Some(repo) = self.repo.clone() else { return };
        match git::diff(&repo, &src) {
            Ok(text) => {
                self.diff = parse_diff(&text);
                self.diff_width = diff_width(&self.diff);
                self.diff_raw = text;
            }
            Err(e) => {
                self.diff.clear();
                self.err(e);
            }
        }
        self.diff_sel.clear(); // line indices are only valid for the diff they were picked in
        self.image_viewer = None;
        self.image_preview = image_view::is_image(src.path()).then(|| {
            let (before, after) = git::file_versions(&repo, &src);
            ImagePreview::load(&self.ctx, before, after)
        });
        self.diff_source = Some(src);
    }

    fn select_commit(&mut self, i: usize) {
        let Some(repo) = self.repo.clone() else { return };
        let hash = self.commits[i].hash.clone();
        self.selected = Some(i);
        self.tab = Tab::Changes;
        self.commit_body = git::run(&repo, &["show", "-s", "--format=%B", &hash]).unwrap_or_default();
        self.commit_files = git::commit_files(&repo, &hash).unwrap_or_default();
        match self.commit_files.first() {
            Some((_, p)) => {
                let p = p.clone();
                self.load_diff(DiffSource::Commit { hash, path: p });
            }
            None => {
                self.diff.clear();
                self.diff_source = None;
        self.image_preview = None;
        self.image_viewer = None;
            }
        }
    }

    /// Select a commit from the sidebar: show its changes, scroll it to the middle, flash it.
    fn jump_to(&mut self, hit: Option<usize>, label: String) {
        match hit {
            Some(i) => {
                self.filter.clear();
                self.select_commit(i);
                self.scroll_to = Some(i);
                self.flash = Some((i, self.now));
                self.selected_ref = Some(label);
            }
            None => self.err(format!("{label} is older than the {LOG_LIMIT} loaded commits")),
        }
    }

    fn select_working(&mut self) {
        self.tab = Tab::Commit;
        let first = self
            .unstaged
            .first()
            .map(|f| DiffSource::Unstaged { path: f.path.clone(), untracked: f.code == '?' })
            .or_else(|| self.staged.first().map(|f| DiffSource::Staged(f.path.clone())));
        match first {
            Some(src) => self.load_diff(src),
            None => {
                self.diff.clear();
                self.diff_source = None;
        self.image_preview = None;
        self.image_viewer = None;
            }
        }
    }

    /// Stages, unstages or discards the chosen lines of the shown working-copy diff.
    fn apply_lines(&mut self, lines: &BTreeSet<usize>, discard: bool) {
        let (Some(repo), Some(src)) = (self.repo.clone(), self.diff_source.clone()) else { return };
        // (git apply flags, reverse, message): staged diffs come off the index; discards off the working tree.
        let (args, reverse, done): (&[&str], bool, &str) = match (&src, discard) {
            (DiffSource::Commit { .. }, _) => return,
            (DiffSource::Staged(_), _) => (&["--cached", "-R"], true, "Unstaged"),
            (_, true) => (&["-R"], true, "Discarded"),
            _ => (&["--cached"], false, "Staged"),
        };
        let Some(patch) = git::select_patch(&self.diff_raw, |i| lines.contains(&i), reverse) else { return };
        match git::apply_patch(&repo, &patch, args) {
            Ok(_) => self.ok(format!("{done} {} line{}", lines.len(), if lines.len() == 1 { "" } else { "s" })),
            Err(e) => self.err(e),
        }
        self.refresh();
    }

    fn run_git(&mut self, args: &[String]) -> bool {
        let Some(repo) = self.repo.clone() else { return false };
        let argv: Vec<&str> = args.iter().map(String::as_str).collect();
        let ok = match git::run(&repo, &argv) {
            Ok(out) => {
                let first = out.lines().next().unwrap_or("").to_string();
                self.ok(if first.is_empty() { format!("git {}", args.join(" ")) } else { first });
                true
            }
            Err(e) => {
                self.err(e);
                false
            }
        };
        self.refresh();
        ok
    }

    /// Runs git commands in order on a thread, stopping at the first failure.
    fn run_git_bg(&mut self, label: &'static str, cmds: Vec<Vec<String>>, ctx: &egui::Context) {
        let Some(repo) = self.repo.clone() else { return };
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = cmds.iter().try_fold(String::new(), |_, args| {
                let argv: Vec<&str> = args.iter().map(String::as_str).collect();
                git::run(&repo, &argv)
            });
            let _ = tx.send(res);
            ctx.request_repaint();
        });
        self.bg_job = Some((label, rx));
    }

    fn new_chat(&mut self) {
        if let Some(r) = &self.running {
            r.stop();
        }
        self.running = None;
        self.chat.clear();
        self.session = None;
        self.cost = 0.0;
    }

    fn send(&mut self, ctx: &egui::Context) {
        let prompt = self.input.trim().to_string();
        if prompt.is_empty() || self.running.is_some() {
            return;
        }
        self.chat_open = true;
        let Some(repo) = self.repo.clone() else {
            self.chat.push(Item::Error("Open a repository first.".into()));
            return;
        };
        self.chat.push(Item::User(prompt.clone()));
        self.input.clear();
        let ctx = ctx.clone();
        let opts = claude::Opts {
            cwd: &repo,
            prompt: &prompt,
            session: self.session.as_deref(),
            model: self.model,
            mode: self.mode,
            ephemeral: false,
            env: self.profile().claude_env(),
        };
        match claude::start(opts, move || ctx.request_repaint()) {
            Ok(r) => {
                self.running = Some(r);
                self.stopping = false;
            }
            Err(e) => self.chat.push(Item::Error(e)),
        }
    }

    fn gen_commit_msg(&mut self, ctx: &egui::Context) {
        let Some(repo) = self.repo.clone() else { return };
        let diff = git::run(&repo, &["diff", "--cached", "--no-color"]).unwrap_or_default();
        if diff.trim().is_empty() {
            self.err("Stage some changes first");
            return;
        }
        let mut end = diff.len().min(60_000);
        while !diff.is_char_boundary(end) {
            end -= 1;
        }
        let prompt = format!(
            "Write a git commit message for the staged diff below. Subject line under 72 characters in the imperative mood, \
             then a blank line and a short body only if the change needs explaining. Output only the message, no code fences.\n\n{}",
            &diff[..end]
        );
        let ctx = ctx.clone();
        let opts = claude::Opts { cwd: &repo, prompt: &prompt, session: None, model: "haiku", mode: "plan", ephemeral: true, env: self.profile().claude_env() };
        match claude::start(opts, move || ctx.request_repaint()) {
            Ok(r) => self.gen_msg = Some((r, String::new())),
            Err(e) => self.err(e),
        }
    }

    /// Refreshes when the repository changed outside Kestrel: checks every 3 s and when the window
    /// gets focus, on a thread, and refreshes only if the state differs from the last refresh.
    fn watch_repo(&mut self, ctx: &egui::Context) {
        let Some(repo) = self.repo.clone() else { return };
        let focused = ctx.input(|i| i.focused);
        if focused && !self.focused {
            self.watch_next = 0.0;
        }
        self.focused = focused;
        ctx.request_repaint_after(std::time::Duration::from_secs(3));
        if let Some((for_repo, rx)) = &self.watch {
            let Ok(fp) = rx.try_recv() else { return };
            let current = *for_repo == repo;
            self.watch = None;
            // Skip while Kestrel itself is changing the repository; its own refresh follows.
            if !current || self.bg_job.is_some() {
                return;
            }
            if self.fingerprint.is_empty() {
                self.fingerprint = fp;
            } else if fp != self.fingerprint {
                self.refresh();
                self.fingerprint = fp;
            }
            return;
        }
        if self.now < self.watch_next {
            return;
        }
        self.watch_next = self.now + 3.0;
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let r = repo.clone();
        std::thread::spawn(move || {
            let _ = tx.send(git::fingerprint(&r));
            ctx.request_repaint();
        });
        self.watch = Some((repo, rx));
    }

    fn poll(&mut self) {
        if let Some((label, rx)) = &self.bg_job {
            if let Ok(res) = rx.try_recv() {
                let label = *label;
                self.bg_job = None;
                match res {
                    Ok(_) => self.ok(format!("{label} finished")),
                    Err(e) => self.err(format!("{label} failed: {e}")),
                }
                self.refresh();
            }
        }

        let evs: Vec<Ev> = self.running.as_ref().map(|r| r.rx.try_iter().collect()).unwrap_or_default();
        for ev in evs {
            match ev {
                Ev::Session(s) => self.session = Some(s),
                Ev::Text(t) => match self.chat.last_mut() {
                    Some(Item::Assistant(s)) => s.push_str(&t),
                    _ => self.chat.push(Item::Assistant(t)),
                },
                Ev::ToolUse { id, name, summary } => self.chat.push(Item::Tool { id, name, summary, result: None }),
                Ev::ToolResult { id, text, is_error } => {
                    for item in self.chat.iter_mut().rev() {
                        if let Item::Tool { id: tid, result, .. } = item {
                            if *tid == id {
                                *result = Some((text, is_error));
                                break;
                            }
                        }
                    }
                }
                Ev::Done { cost, error } => {
                    self.running = None;
                    self.cost += cost.unwrap_or(0.0);
                    if self.stopping {
                        self.chat.push(Item::Info("Stopped.".into()));
                    } else if let Some(e) = error {
                        self.chat.push(Item::Error(e));
                    }
                    self.refresh(); // Claude may have edited files or committed
                }
            }
        }

        let evs: Vec<Ev> = self.gen_msg.as_ref().map(|(r, _)| r.rx.try_iter().collect()).unwrap_or_default();
        for ev in evs {
            match ev {
                Ev::Text(t) => {
                    if let Some((_, buf)) = &mut self.gen_msg {
                        buf.push_str(&t);
                    }
                }
                Ev::Done { error, .. } => {
                    if let Some((_, buf)) = self.gen_msg.take() {
                        match error {
                            Some(e) => self.err(e),
                            None => self.commit_msg = buf.trim().to_string(),
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn apply(&mut self, act: Act, ctx: &egui::Context) {
        match act {
            Act::Open => {
                if let Some(p) = rfd::FileDialog::new().set_title("Open repository").pick_folder() {
                    self.open(&p);
                }
            }
            Act::OpenPath(p) => self.open(&p),
            Act::OpenClone => self.open_clone_dialog(ctx),
            Act::OpenCreate => self.open_create_dialog(),
            Act::SwitchRepo(r) => self.open(Path::new(&r)),
            Act::CloseRepo(r) => {
                let p = self.profile_mut();
                p.repos.retain(|x| x != &r);
                if p.active_repo.as_deref() == Some(r.as_str()) {
                    p.active_repo = None;
                }
                self.chats.remove(&(self.store.active.clone(), PathBuf::from(&r)));
                if self.repo.as_ref().map(|x| x.display().to_string()) == Some(r) {
                    if let Some(run) = self.running.take() {
                        run.stop();
                    }
                    self.close_repo_state(); // repo is None now, so open() won't park this chat
                    self.chat.clear();
                    self.session = None;
                    self.cost = 0.0;
                    if let Some(next) = self.profile().repos.first().cloned() {
                        self.open(Path::new(&next));
                    }
                }
            }
            Act::SwitchProfile(id) => {
                self.activate_profile(&id);
                let name = self.profile().name.clone();
                self.ok(format!("Switched to {name}"));
            }
            Act::NewProfile => {
                self.store.profiles.push(Profile::new("New profile"));
                let sel = self.store.profiles.len() - 1;
                self.dialog = Some(Dialog::Profiles(ProfilesDlg { sel, drafts: BTreeMap::new(), verifying: None, confirm_delete: false, auth: None, auth_rx: None, active_dir: self.profile().claude.config_path(), ai_key: String::new(), ai_key_saved: BTreeMap::new() }));
            }
            Act::ManageProfiles => {
                let sel = self.active_idx();
                self.dialog = Some(Dialog::Profiles(ProfilesDlg { sel, drafts: BTreeMap::new(), verifying: None, confirm_delete: false, auth: None, auth_rx: None, active_dir: self.profile().claude.config_path(), ai_key: String::new(), ai_key_saved: BTreeMap::new() }));
            }
            Act::Git(args) => {
                self.run_git(&args);
            }
            Act::GitBg(label, args) => self.run_git_bg(label, vec![args], ctx),
            Act::GitBgSeq(label, cmds) => self.run_git_bg(label, cmds, ctx),
            Act::Commit { no_verify } => {
                let mut args = vec!["commit".to_string(), "-m".into(), self.commit_msg.trim().to_string()];
                if no_verify {
                    args.push("--no-verify".into());
                }
                if self.run_git(&args) {
                    self.commit_msg.clear();
                    if self.changes_count() == 0 && !self.commits.is_empty() {
                        self.select_commit(0);
                    }
                }
            }
            Act::Select(i) => {
                self.selected_ref = None;
                self.picked.clear();
                self.select_commit(i);
            }
            Act::SelectRef(name) => {
                let hit = self.commits.iter().position(|c| {
                    c.refs.iter().any(|r| {
                        r == &name || r.strip_prefix("HEAD -> ") == Some(&name) || r.strip_prefix("tag: ") == Some(&name)
                    })
                });
                self.jump_to(hit, name);
            }
            Act::SelectHash(hash, label) => {
                let hit = self.commits.iter().position(|c| c.hash == hash);
                self.jump_to(hit, label);
            }
            Act::SelectWorking => {
                self.selected_ref = None;
                self.select_working();
            }
            Act::SetTab(Tab::Commit) => self.select_working(),
            Act::SetTab(Tab::Changes) => {
                if let Some(i) = self.selected.or((!self.commits.is_empty()).then_some(0)) {
                    self.select_commit(i);
                }
            }
            Act::Diff(src) => {
                if !matches!(src, DiffSource::Commit { .. }) {
                    self.tab = Tab::Commit;
                }
                self.load_diff(src);
            }
            Act::ToggleLine(i) => {
                if !self.diff_sel.remove(&i) {
                    self.diff_sel.insert(i);
                }
            }
            Act::ClearLines => self.diff_sel.clear(),
            Act::Patch { lines, discard } => self.apply_lines(&lines, discard),
            Act::Copy(s) => {
                ctx.copy_text(s);
                self.ok("Copied");
            }
            Act::Ask(prompt) => {
                self.input = prompt;
                self.send(ctx);
            }
            Act::Send => self.send(ctx),
            Act::Stop => {
                if let Some(r) = &self.running {
                    self.stopping = true;
                    r.stop();
                }
            }
            Act::NewChat => self.new_chat(),
            Act::GenMsg => self.gen_commit_msg(ctx),
            Act::ToggleFolder(k) => {
                if !self.collapsed.remove(&k) {
                    self.collapsed.insert(k);
                }
            }
            Act::TogglePin(b) => {
                let Some(repo) = self.repo.as_ref().map(|r| r.display().to_string()) else { return };
                let pins = self.profile_mut().pinned.entry(repo).or_default();
                match pins.iter().position(|p| *p == b) {
                    Some(i) => _ = pins.remove(i),
                    None => pins.push(b),
                }
            }
            Act::ToggleSidebar => self.sidebar_open = !self.sidebar_open,
            Act::ToggleChat => self.chat_open = !self.chat_open,
            Act::SetView(v) => self.view = v,
            Act::SelectDoc(i, center) => {
                if let Some(st) = &mut self.docs {
                    st.selected = Some(i);
                    if center {
                        let size = st.scene.size();
                        st.scene = Rect::from_center_size(st.node_rect(i).center(), size);
                    }
                }
            }
            Act::CloseDoc => {
                if let Some(st) = &mut self.docs {
                    st.selected = None;
                }
            }
            Act::RescanDocs => {
                if let Some(st) = &mut self.docs {
                    st.stale = true;
                }
            }
            Act::Prefill(text) => {
                self.input = text;
                self.chat_open = true;
                ctx.memory_mut(|m| m.request_focus(Id::new("chat_input")));
            }
            Act::CleanupBranches => self.cleanup_branches(true),
            Act::NewRelease(target) => self.open_release_dialog(target),
            Act::OpenRebase(from) => self.open_rebase_dialog(&from),
            Act::TogglePick(i) => {
                // The first Ctrl-click keeps the already selected commit in the selection.
                if let Some(s) = self.selected.filter(|&s| self.picked.is_empty() && s != i && self.tab == Tab::Changes && self.commits[s].stash.is_none()) {
                    self.picked.push(self.commits[s].hash.clone());
                }
                let hash = self.commits[i].hash.clone();
                match self.picked.iter().position(|p| *p == hash) {
                    Some(k) => drop(self.picked.remove(k)),
                    None => self.picked.push(hash),
                }
            }
            Act::OpenSquash => self.open_squash_dialog(),
            Act::FileHistory(path, rev) => self.open_file_history(path, rev),
            Act::Rebase { base, todo, msgs } => {
                let Some(repo) = self.repo.clone() else { return };
                let paths: Result<Vec<PathBuf>, String> = msgs
                    .iter()
                    .map(|(hash, msg)| {
                        let p = git::reword_msg_path(&repo, hash)?;
                        std::fs::write(&p, msg).map_err(|e| format!("Can't save the new message: {e}"))?;
                        Ok(p)
                    })
                    .collect();
                self.picked.clear(); // hashes change with the rebase
                match paths.and_then(|_| git::rebase(&repo, &base, &todo)) {
                    Ok(_) => self.ok("Rebase done"),
                    Err(e) if git::rebase_in_progress(&repo) => self.err(format!("Rebase paused: {e}")),
                    Err(e) => self.err(e),
                }
                self.refresh();
                if !self.rebasing {
                    // shortcut: when the rebase pauses, the message files stay in the git dir (small, harmless); clean up on finish only.
                    for (hash, _) in &msgs {
                        if let Ok(p) = git::reword_msg_path(&repo, hash) {
                            let _ = std::fs::remove_file(p);
                        }
                    }
                }
            }
            Act::SetTheme(t) => self.store.theme = t.into(),
            Act::RefreshPrs => self.load_prs(ctx),
            Act::ToggleCommitBody => self.body_open = !self.body_open,
            Act::OpenPr(pr) => {
                self.open_pr(pr, ctx);
                self.view = View::PullRequests;
            }
            Act::NewPr(branch) => self.open_new_pr_dialog(branch),
            Act::NewIssue => self.open_issue_dialog(),
            Act::LinkIssue(branch, n) => {
                let Some(repo) = self.repo.as_ref().map(|r| r.display().to_string()) else { return };
                // shortcut: links of deleted branches stay in the profile (a few bytes each); prune if it ever matters.
                self.profile_mut().issue_links.entry(repo).or_default().insert(branch.clone(), n);
                self.ok(format!("{branch} linked to #{n}"));
            }
            Act::OpenImage => {
                if self.image_preview.is_some() {
                    self.image_viewer = Some(image_view::Viewer::new());
                }
            }
            Act::OpenFile(p) => {
                if !p.exists() {
                    self.err(format!("{} not found", p.display()));
                } else if let Err(e) = crate::platform::open_path(&p) {
                    self.err(e);
                }
            }
        }
    }

    // ---------- sidebar ----------

    // ---------- dialogs ----------

    // ---------- toolbar ----------

    // ---------- chat ----------

    // ---------- graph ----------

    // ---------- bottom detail ----------

}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Ok(json) = serde_json::to_string(&self.store) {
            storage.set_string("profiles", json);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.now = ctx.input(|i| i.time);
        let dark = match self.store.theme.as_str() {
            "dark" => true,
            "light" => false,
            _ => ctx.system_theme() == Some(egui::Theme::Dark),
        };
        if dark != is_dark() {
            set_dark(ctx, dark);
        }
        self.poll();
        self.poll_alerts(ctx);
        self.poll_prs(ctx);
        self.watch_repo(ctx);
        let mut acts = Vec::new();
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            acts.push(Act::OpenPath(p));
        }
        if self.welcome.is_some() && self.repo.is_some() {
            self.finish_welcome();
        }
        if self.welcome.is_some() {
            self.welcome(ctx, &mut acts);
            self.dialogs(ctx, &mut acts);
            self.toast(ctx);
            for a in acts {
                self.apply(a, ctx);
            }
            return;
        }
        let scroll_to = self.scroll_to.take();
        if self.sidebar_open {
            self.sidebar(ctx, &mut acts);
        }
        if self.chat_open {
            self.chat_panel(ctx, &mut acts);
        }
        self.toolbar(ctx, &mut acts);
        if self.rebasing {
            self.rebase_bar(ctx, &mut acts);
        }
        self.repo_tabs(ctx, &mut acts);
        if self.repo.is_some() && self.view == View::Docs {
            self.docs_view(ctx, &mut acts);
        } else if self.repo.is_some() && self.view == View::PullRequests && self.prs.as_ref().is_some_and(|s| s.has_open()) {
            self.prs_view(ctx, &mut acts);
        } else {
            if self.repo.is_some() {
                self.detail_panel(ctx, &mut acts);
            }
            self.graph_panel(ctx, &mut acts, scroll_to);
        }
        self.dialogs(ctx, &mut acts);
        if let (Some(v), Some(p), Some(src)) = (&mut self.image_viewer, &self.image_preview, &self.diff_source) {
            if !image_view::viewer(ctx, v, p, src.path()) {
                self.image_viewer = None;
            }
        }
        self.toast(ctx);
        for a in acts {
            self.apply(a, ctx);
        }
    }
}
