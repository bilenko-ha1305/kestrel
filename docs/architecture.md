---
title: Architecture
type: reference
---
# Architecture

Kestrel is a single Rust binary built on [egui/eframe](https://github.com/emilk/egui) (immediate-mode
UI). It does not link libgit2: every repository operation runs the `git` CLI, and the assistant is the
Claude Code CLI driven in headless mode.

## Modules

| Module | Responsibility |
|---|---|
| `main.rs` | Window setup, icon, settings migration from the old "AI Git" name |
| `app/mod.rs` | `App` state, the `Act` enum, applying actions, repo open/refresh, profile switching, the frame loop |
| `app/theme.rs` | Design tokens (colors, sizes), fonts per OS, egui style |
| `app/sidebar.rs` | Profile switcher, branch/remote/worktree/pull request/tag/stash lists, repo tabs and History/Docs switch |
| `app/toolbar.rs` | Toolbar and status toast |
| `app/graph_view.rs` | Commit graph rows, lanes and ref badges |
| `app/detail.rs` | Right panel: commit view, working copy (stage/commit); the diff viewer shown in the center |
| `app/terminal.rs` | Claude Code in embedded terminals (`egui_term`): several sessions per repository, as tabs or side by side |
| `app/dialogs.rs` | Profiles dialog (identity, Claude Code, integrations) and Clone dialog |
| `app/docs_view.rs` | Docs view: list, pan/zoom graph, Markdown reader |
| `app/prs_view.rs` | Pull requests and issues: sidebar sections, and one PR in detail: checks, merge, description, files with line comments, review |
| `app/compose.rs` | Create pull request and New issue dialogs |
| `app/alerts.rs` | Background check for review requests and approvals; system notifications |
| `app/create_repo.rs` | Create repository dialog |
| `app/release.rs` | Create release dialog |
| `app/rebase.rs` | Interactive rebase dialog (drag to reorder; pick / reword / squash / fixup / drop) |
| `app/file_history.rs` | File history (`git log --follow`) and blame dialog; a click jumps to the commit in the graph |
| `app/welcome.rs` | First-run start screen: setup checks, identity, open or clone |
| `app/widgets.rs` | Small shared widgets |
| `git.rs` | `git` CLI calls and parsing (log, status, branches, stashes, diffs) |
| `graph.rs` | Commit graph lane layout |
| `docs.rs` | Doc scanning, classification, dependency resolution and layered layout |
| `templates.rs` | New repository files (.gitignore per stack, README, bundled licenses in `assets/licenses/`) and creating it |
| `claude.rs` | Runs `claude -p --output-format stream-json` and turns its events into `Ev`s |
| `profiles.rs` | Profiles, Claude settings, credential env for git, token storage |
| `api.rs` | GitHub / GitLab / Bitbucket REST: verify a token, list repositories, create releases and repositories, pull requests (list, detail, checks, reviews, line comments, create, merge), issues |
| `platform.rs` | OS differences: home folder, console-less processes, opening files and terminals, notifications |

## UI pattern: collect actions, apply afterwards

Each frame, panels draw from `&self` (or `&mut` for their own text fields) and push `Act` values for
anything that changes state: `Act::Select(i)`, `Act::Git(args)`, `Act::SelectDoc(i, center)`, …
`App::update` applies them after all panels are drawn. This keeps borrows simple and puts every state
change in one `match` (`App::apply`).

## git

`git::output` runs `git -C <repo> …` with `GIT_TERMINAL_PROMPT=0` (fail instead of hanging on a prompt)
and the active profile's environment. Formats use `%x1f`/`%x1e` separators and `-z` so any file name or
message parses safely. Long operations (fetch, pull, push, clone) run on a thread and report back via a
channel (`bg_job`).

### Credentials

A profile's tokens are injected per host without touching the user's git config, through
`GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_n` / `GIT_CONFIG_VALUE_n`:

1. `credential.https://<host>.helper` = *(empty)*, which clears other helpers for that host only.
2. `credential.https://<host>.helper` = a shell helper that prints `username=$AIGIT_<P>_USER` and
   `password=$AIGIT_<P>_TOKEN`.

Tokens travel in environment variables, never in arguments. Identity uses `GIT_AUTHOR_*` /
`GIT_COMMITTER_*`.

## Claude Code

The Claude button runs interactive `claude [--model <m>] [--permission-mode <mode>] [prompt]` in an
embedded terminal (`app/terminal.rs`), one per repository, through `platform::with_env` because the
terminal crate takes no environment. `claude::start` runs `claude -p --output-format stream-json` for
one-off text (Write message). Both get the profile's identity and `CLAUDE_CONFIG_DIR`, never tokens.

## Docs view

`docs::scan` lists Markdown files with `git ls-files -co --exclude-standard`, `docs::build` classifies
them and resolves references (see [Docs view](docs-view.md)), and `docs::layout` places them:

1. split into connected groups, largest first;
2. drop edges that close a cycle (DFS back edges);
3. column = longest path from a source, so dependencies sit to the left;
4. order each column by the average row of its neighbours (6 alternating sweeps) to reduce crossings;
5. stack the groups; files with no relations go in a grid underneath.

The view draws inside an `egui::Scene` (pan and zoom) and renders Markdown with `egui_commonmark`. Link
clicks are intercepted from egui's output commands so links to other docs navigate in-app.

## Settings and data

Profiles, open repositories and per-repo state are serialized as JSON into eframe storage under the key
`profiles`. Tokens are in the OS credential store via the `keyring` crate (service `ai-git-app`, entry
`<profile id>/<provider>`).
