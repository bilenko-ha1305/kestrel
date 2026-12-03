<div align="center">

<img src="assets/icon.png" alt="Kestrel logo" width="128" height="128">

# Kestrel

**A fast, native git client with Claude Code built in.**

[![Tests](https://github.com/bilenko-ha1305/kestrel/actions/workflows/ci.yml/badge.svg)](https://github.com/bilenko-ha1305/kestrel/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/bilenko-ha1305/kestrel?include_prereleases&sort=semver)](https://github.com/bilenko-ha1305/kestrel/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
![Platforms](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.100-orange?logo=rust)

[Download](https://github.com/bilenko-ha1305/kestrel/releases) ·
[User guide](docs/user-guide.md) ·
[Contributing](CONTRIBUTING.md) ·
[Report a bug](https://github.com/bilenko-ha1305/kestrel/issues/new/choose)

</div>

---

Kestrel is a desktop git client for macOS, Windows and Linux. It ships as one small native binary
written in Rust with [egui](https://github.com/emilk/egui), and it runs the real `git` CLI, so it does
exactly what git does. Claude Code works right inside it: ask about the repository, review changes,
explain commits and write commit messages without leaving the history.

## Features

### Git, the way you use it

- **Commit graph** with branches, tags, stashes and worktrees, plus a commit filter.
- **Diffs, staging and commits.** Stage or unstage files and read their diffs. Commit
  descriptions stay collapsed until you open them.
- **Everyday operations:** fetch, pull (fast-forward only), push, cherry-pick, revert, merge, stash,
  check out, create a branch.
- **Branches your way.** `main` always comes first, and pinned branches sit right under it.
  You can delete a branch locally or from the remote.
- **Worktrees:** see every working tree, open one in its own tab, or create one from any branch.
- **Branch cleanup** (optional) removes merged local branches with no commits for a number of days
  you choose. Pinned and long-lived branches are never touched.
- **Auto-refresh:** commits, checkouts and edits made outside Kestrel show up within seconds.

### Claude Code built in

- A **chat panel** that runs Claude Code in the open repository.
- One click to **explain a commit**, **review your changes** or **write the commit message**.
- Choose the model and permission mode per profile.
- **Bring your own provider:** an Anthropic API key, [OpenRouter](https://openrouter.ai) (GPT, Gemini,
  Claude and more), or any Anthropic-compatible endpoint.

### Pull requests and releases

- **Your pull requests** and the ones **waiting for your review**, right in the sidebar, for the open
  repository.
- **Review in the app:** read the description and changed files, see CI checks and pipelines, then
  approve, comment or request changes.
- **System notifications** when someone asks for your review or your pull request is approved.
- **Check out a pull request** locally in one click.
- **Create pull requests** from a branch, with reviewers, labels and draft; the branch is pushed first if needed.
- **Comment on lines** in the Files tab and reply to existing threads.
- **Merge** (merge commit, squash or rebase) and delete the branch, from the app.
- **Issues:** see and create them, start a branch from one (`fix/123-title`) or link one to a branch,
  so its pull request closes the issue.
- **Create releases** on GitHub or GitLab from a commit or tag, with the next version suggested.
- Works with **GitHub**, **GitHub Enterprise** and **GitLab** (including self-hosted).

### Profiles

- **Separate identities** for work and personal projects. Each has its own repositories, commit name
  and email, GitHub / GitLab / Bitbucket accounts and Claude Code config folder.
- Optionally **use the active profile system-wide**, so terminals and other apps commit as that
  profile too.
- **Export and import** profiles to move them between machines.
- Tokens stay in the OS credential store (Keychain, Credential Manager, Secret Service) and never
  reach Claude.

### And more

- **Create a repository** with a `.gitignore` for 12 stacks, a README and a license, and optionally
  publish it to GitHub or GitLab.
- **Clone** from your connected accounts.
- **Docs view:** the repository's specs, docs and tasks as a dependency graph with a Markdown reader.
- **Light and dark themes** that follow the system, or a fixed one.

## Install

Download the latest build from [**Releases**](https://github.com/bilenko-ha1305/kestrel/releases):

| Platform | File | Notes |
|---|---|---|
| macOS (Apple Silicon and Intel) | `Kestrel-<version>-macos-universal.zip` | Unzip and move Kestrel.app to Applications. The first time, right-click it and choose **Open**, because the build isn't notarized. |
| Windows (x64) | `Kestrel-<version>-windows-x64.zip` | Unzip and run `Kestrel.exe`. |
| Linux (x64) | `Kestrel-<version>-linux-x64.tar.gz` | Extract and run `./install.sh`. |

### Requirements

- [git](https://git-scm.com/downloads) on your `PATH`.
- [Claude Code](https://docs.anthropic.com/en/docs/claude-code) (`claude`) for the chat. Everything else
  works without it.

## Build from source

```sh
git clone https://github.com/bilenko-ha1305/kestrel.git
cd kestrel
cargo run --release
```

The Rust version is pinned in [`rust-toolchain.toml`](rust-toolchain.toml), and `rustup` installs it
automatically. On Linux, first install the system packages listed in
[Development](docs/development.md).

## Documentation

| | |
|---|---|
| [User guide](docs/user-guide.md) | The window, history, pull requests, committing, Claude Code, profiles, where data is kept |
| [Docs view](docs/docs-view.md) | Which files it reads and how to declare dependencies between specs and tasks |
| [Architecture](docs/architecture.md) | Modules, the UI action pattern, git and credentials, Claude Code integration |
| [Development](docs/development.md) | Setup, commands, conventions, checking UI changes, icons |
| [Releasing](docs/releasing.md) | CI, publishing a release, what gets built |

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) for how to report bugs, propose
changes and what a pull request needs. Everyone taking part follows the
[Code of conduct](CODE_OF_CONDUCT.md). To report a vulnerability privately, see [SECURITY.md](SECURITY.md).

<details>
<summary><b>Working on Kestrel with Claude Code</b></summary>

<br>

`.claude/skills/` has skills for this repository:

| Skill | For |
|---|---|
| `kestrel-check` | Lint, test and build exactly like CI |
| `kestrel-ui-snapshot` | Render a view to a PNG to check UI changes without screenshots |
| `kestrel-ci-failure` | Find and fix a failing GitHub Actions run |
| `kestrel-release` | Bump the version and publish a release |
| `kestrel-icons` | Change the logo and regenerate the app icons |
| `ui-ux-pro-max` | UI/UX design guidance (third-party, MIT, see its `LICENSE`) |

The project also enables the [ponytail](https://github.com/DietrichGebert/ponytail) plugin
(`.claude/settings.json`; Claude Code offers to install it when you open the repo). It keeps changes
minimal and adds `ponytail-review` (review a change), `ponytail-audit` (audit the repo) and
`ponytail-debt` (list deferred shortcuts).

</details>

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
Kestrel by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.
