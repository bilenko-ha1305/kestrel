---
title: User guide
type: guide
---
# User guide

Kestrel is a desktop git client with Claude Code built in. It runs on macOS, Windows and Linux.

## Requirements

- **git** on your `PATH`.
- **Claude Code CLI** (`claude`) for the chat panel. Kestrel finds it on `PATH`, in `~/.local/bin`,
  `~/.claude/local`, Homebrew and npm locations, or wherever `CLAUDE_BIN` points.

## First launch

A start screen checks that git and Claude Code are installed and signed in (with links to install or
sign in), and asks for the name and email to put on commits (empty = your global git config). Open or
clone a repository, or **Skip for now**; it isn't shown again after that.

## The window

| Area | What it does |
|---|---|
| **Sidebar** (left) | Profile switcher, local branches, remotes, worktrees, tags and stashes |
| **Toolbar** (top) | Fetch, Pull (fast-forward only), Push (with an "ahead" badge), Stash, Branch, commit filter, Claude toggle |
| **Repo tabs** | The profile's open repositories, the **+** to open or clone one, and the **History / Docs** switch |
| **Center** | The commit graph (History) or the docs graph (Docs) |
| **Bottom panel** | Commit details and diffs, or the working copy (stage and commit), or the doc reader |
| **Claude panel** (right) | Chat with Claude Code running in the open repository |

Drop a folder onto the window to open it as a repository.

## Creating a repository

**Create repository…** (in the **+** menu of the repo tabs, on the empty window and on the start screen)
makes a new folder with:

- **.gitignore** for the stacks you pick (Rust, Node, Python, Go, Java, Kotlin / Android, .NET,
  Swift / Xcode, C / C++, Ruby, PHP, Flutter / Dart), always including OS and editor files
  (`.DS_Store`, `.idea/`, `.vscode/`, `.env`);
- **LICENSE**: MIT, Apache 2.0, GNU GPL v3, BSD 3-Clause, Mozilla Public 2.0, The Unlicense, or none,
  with the year and your name (the profile's commit name, else git's `user.name`) filled in. The GPL
  text is downloaded from GitHub's license list; the others come with Kestrel;
- **README.md** with the name, description and license;
- `git init` on `main` and an **Initial commit**.

**Publish** can also create the repository on a connected GitHub or GitLab account (private by
default), add it as `origin` and push. If publishing fails, the local repository is kept and the error
is shown. Kestrel never writes into an existing folder.

Changes made outside Kestrel (commits in a terminal, edits in an editor, another git tool) show up on
their own within a few seconds, and right away when you switch back to the window.

## History

- The graph shows every branch, with ref badges, author, short hash and date. Stashes appear as side
  branches off the commit they were made on.
- **Click a commit** to see its files and diffs in the **Changes** tab. Its description is collapsed;
  **Show description** next to the author and date expands it (and keeps it open for other commits).
- **Images** (PNG, JPEG, GIF, WebP, BMP, ICO, TIFF) show as pictures instead of a diff: *Before* and
  *After* side by side, with size and dimensions. This works in the Commit tab too.
  **Click an image** to open it large: *Side by side*, *Swipe* (drag the divider) or *Onion skin*
  (fade *After* over *Before*), fitted to the window or at actual size. Esc closes it.
- **Click a branch, tag or stash in the sidebar** to jump to it: the row is centered, flashes, and
  its changes open in the bottom panel.
- **Right-click a commit** to copy its hash, check it out (detached), cherry-pick it onto the current
  branch, revert it, or have Claude explain it. The commit header in the bottom panel has **Explain** too.
- **Interactive rebase from here…** (right-click a commit on the current branch) lists it and every
  commit after it, oldest first. Drag rows to reorder; set each to Pick, Reword (edit the message
  inline), Squash or Fixup (meld into the row above) or Drop. Uncommitted changes are stashed and
  restored around it. If git stops on a conflict, a bar offers **Continue**, **Skip commit** and **Abort**.
- `main` / `master` is always listed first. **Pin** a local branch (right-click) to keep it at the top
  too, under `main`; pins are per repository and protect the branch from branch cleanup.
- **Right-click a branch** to check it out, merge it, delete it (only if merged), copy its name, or
  check it out in a **New worktree** (a folder next to the repository, `../<repo>-<branch>`).
  On a remote branch, **Delete from origin…** deletes it on the server (`git push origin --delete`)
  after you confirm.
- **Worktrees** in the sidebar lists every working tree of the repository, the one open in this tab in
  bold. Click one to jump to its branch, double-click to open it in its own tab. Right-click to open it,
  reveal it in the file manager, copy its path, or remove it (git refuses if it has uncommitted changes).
- **Create release…** (right-click a commit or a tag) publishes a GitHub or GitLab release using the
  profile's connected account for the remote's host (`origin`). The tag is prefilled with the next
  version after the previous tag (`v1.2.3` → `v1.2.4`), and the notes with the commit subjects since
  that tag. GitHub also has Draft and Pre-release. The host creates the tag if it's new, so the commit
  must be pushed first. The release page opens in the browser and the tag is fetched. Bitbucket has
  no releases.
- **Right-click a stash** to apply, pop or drop it. Its header in the bottom panel has Apply and Pop too.
- The filter box in the toolbar filters commits by message, author or hash prefix.

## Pull requests

The **Pull requests** section of the sidebar lists the open repository's open pull requests (GitLab:
merge requests), found through its `origin` remote and the profile's account for that host. Requests
for your review come first (marked *review*), then your own (with their number, or *draft*). Hover a
row for its number, author and last update; ↻ reloads. The list follows the repository tab you switch
to. Bitbucket isn't supported yet.

**Notifications:** while Kestrel is running it checks the active profile's GitHub and GitLab accounts
every 3 minutes and shows a system notification when a review is requested from you or one of your pull
requests is approved. The first check only records what already exists, so you aren't flooded; after
that, events that happened while Kestrel was closed are notified on the next start. More than three at
once are summarized in one notification. On macOS, allow notifications for Kestrel in System Settings →
Notifications if none appear.

**Click a pull request** to open it in the main area:

- **Overview:** branches and state; **checks** (GitHub check runs and commit statuses, or the GitLab
  pipeline's jobs) with a summary like *1 failed · 2 passed*, failures first. Click a check's name to
  open it in the browser; a failed GitHub Actions or GitLab job has **Log**, which shows the end of its
  log in the app, and finished jobs have **Re-run** (GitHub needs a token allowed to write Actions); the rendered description; and **your review**: *Approve*, *Request changes* (GitHub)
  or *Comment*, with an optional message.
- **Merge** (open pull requests): *Merge commit*, *Squash* or *Rebase* (GitHub; GitLab uses the
  project's merge method), and *Delete branch* removes the source branch on the host afterwards
  (GitHub: not when it is in a fork). Your local branch is kept.
- **Files:** the changed files and their diffs. **Click a line** to comment on it; existing threads
  show under their line, each with a reply box. Comments on lines that are no longer in the diff are
  listed above it as *Outdated*.
- **Check out** fetches it into a local
  `pr-<number>` branch and switches to it, so you can build and test it. Running it again updates
  the branch (fast-forward only).
- **Open in browser**, ↻ to reload (checks don't refresh on their own), ← back to History.

**Create a pull request** with **+** in the section header (current branch) or **right-click a local
branch → Create pull request…**. Pick the base branch on `origin`; the title and description are
filled from the branch's commits, or the description from the repository's pull request template on the base branch
(`.github/pull_request_template.md` and the other places GitHub looks, or GitLab's
`.gitlab/merge_request_templates/Default.md`), plus *Closes #n* when the branch belongs to an issue. Reviewers are
usernames and labels are comma separated; tick *Draft* if it isn't ready. A branch without an upstream
or with unpushed commits is pushed to `origin` first.

## Issues

The **Issues** section lists the repository's open issues (first 50). Click one to open it in the
browser; **+** creates one (optionally starting a branch for it). **Right-click an issue** to:

- **Start branch** `fix/<number>-<title>` from the current commit and switch to it;
- **Check out** or **Create pull request…** for the branch already working on it;
- **Link to** the current branch, for a branch not named after the issue.

A branch belongs to an issue when it is linked, or when its name starts with the number of an open
issue (`fix/123-…`, `123-…`). Its pull request then says *Closes #123*, which closes the issue on merge.

## Committing

The **Commit** tab lists unstaged and staged files. Click a file to see its diff, stage or unstage it
(one at a time or all), write a message and commit.

- **Right-click Commit** → **Commit without hooks** (`--no-verify`) skips the pre-commit and
  commit-msg hooks; **right-click Push** in the toolbar → **Push without hooks** skips pre-push.
- **Write message** asks Claude (Haiku, read-only) to draft a commit message from the staged diff.
- **Ask Claude to review** has Claude review the uncommitted changes, most important problems first,
  without editing anything.

## Claude Code

The chat runs `claude` in the open repository and streams its answer, tool calls and results. Each
repository keeps its own conversation, per profile, and the session resumes across messages.

- **Model** and **permission mode** are chosen under the input box. The mode decides what Claude may
  do without asking: *Accept edits*, *Auto*, *Plan* (read-only) or *Bypass permissions*.
- **Enter** sends; **Shift+Enter** adds a new line. The square button stops a running answer.

## Profiles

A profile is a separate working identity, for example *Personal* and *Work*. Open **Manage profiles…** from the
profile switcher. Each profile has:

- **Its own open repositories.** Switching profiles switches the repo tabs.
- **A commit identity** (name and email). Leave empty to use your git config.
  **Use the active profile system-wide** (off by default, applies to all profiles) also writes it to
  your global git config (`~/.gitconfig`) whenever you switch profiles, so terminals and other apps
  commit as that profile too. Empty fields leave the global value alone.
- **Claude Code settings:** a config folder (`CLAUDE_CONFIG_DIR`) with its own sign-in, settings, MCP
  servers and chat history, plus a default model and permission mode. **Sign in…** opens a terminal
  for `claude auth login`. Leave the folder empty to use your normal Claude Code setup.
- **AI provider** for the chat and the Claude buttons. Claude Code is always the agent; this picks
  where it sends requests:
  - **Claude account** (default): whoever is signed in to Claude Code.
  - **Anthropic API key**: billed per use on your Anthropic Console account.
  - **OpenRouter**: any OpenRouter model, e.g. `openai/gpt-5` or `anthropic/claude-sonnet-4.5`. Every
    model choice in the chat (Opus, Sonnet, Haiku) uses this model. Models without tool use can't
    edit files.
  - **Custom endpoint**: any Anthropic-compatible API (base URL, model, key). For an OpenAI / ChatGPT
    key, run a proxy such as [LiteLLM](https://docs.litellm.ai/) and point this at it.

  The key is stored in the OS credential store and passed to Claude Code as an environment variable.
- **GitHub, GitLab and Bitbucket accounts.** Kestrel checks the token, stores it in the OS credential store
  (Keychain, Windows Credential Manager, or Secret Service on Linux) and uses it for HTTPS fetch, pull,
  push and clone on that host only. **Clone repository…** lists the account's repositories.
  Self-hosted GitHub Enterprise and GitLab work by changing the host.

Git host tokens never reach Claude: it only gets the profile's commit identity, config folder and the
AI provider's key.

**Branch cleanup** (off by default) deletes local branches with no commits for a set number of days
(90 by default) each time a repository opens; **Clean up now** runs it once. Only merged branches are
deleted (`git branch -d`). The current branch, pinned branches, branches checked out in worktrees, and `main`,
`master`, `develop`, `dev` and `trunk` are always kept. A toast lists what was deleted.

**Export…** (bottom of the profile) saves it as a `.kestrel-profile.json` file; **Import profile…** (under
the profile list) adds it as a new profile. The file has the name, commit identity, repositories and
Claude Code settings. Integrations are not included, because their tokens stay in this machine's
credential store, so connect them again after importing. Repositories that don't exist on the importing
machine are skipped.

## Docs

The **Docs** view shows the repository's specs, documentation and tasks, and how they depend on each
other. See [Docs view](docs-view.md) for what it reads and how to write files it understands.

## Appearance

Light, dark, or matching the system (the default): pick in the profile switcher menu, under
**Appearance**. The choice applies to all profiles.

## Where Kestrel keeps data

| | macOS | Windows | Linux |
|---|---|---|---|
| Settings (profiles, open repos) | `~/Library/Application Support/Kestrel` | `%APPDATA%\Kestrel\data` | `~/.local/share/kestrel` |
| Tokens | Keychain, service `ai-git-app` | Credential Manager | Secret Service (GNOME Keyring, KWallet) |
