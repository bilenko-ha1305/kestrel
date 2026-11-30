# Kestrel

A desktop git client with Claude Code built in, for macOS, Windows and Linux. Written in Rust with
egui.

- **History:** commit graph with branches, tags and stashes, diffs, staging and commits, cherry-pick,
  revert, fetch / pull / push.
- **Claude Code:** a chat that works in the open repository, plus one-click "explain this commit",
  "review my changes" and "write the commit message".
- **Profiles:** separate identities, each with its own open repositories, commit name and email, GitHub /
  GitLab / Bitbucket accounts and Claude Code config folder.
- **Docs:** the repository's specs, docs and tasks as a dependency graph with a Markdown reader.

## Install

Download the latest build from the repository's **Releases** page:

- **macOS:** `Kestrel-<version>-macos-universal.zip`. Unzip and move Kestrel.app to Applications;
  the first time, right-click → **Open** (the build isn't notarized).
- **Windows:** `Kestrel-<version>-windows-x64.zip`. Unzip and run `Kestrel.exe`.
- **Linux:** `Kestrel-<version>-linux-x64.tar.gz`. Extract and run `./install.sh`.

Kestrel needs `git`, and the Claude Code CLI (`claude`) for the chat.

## Build from source

```sh
cargo run --release
```

The Rust version is pinned in `rust-toolchain.toml`. On Linux, install the packages listed in
[Development](docs/development.md) first.

## Documentation

| | |
|---|---|
| [User guide](docs/user-guide.md) | The window, history, committing, Claude Code, profiles, where data is kept |
| [Docs view](docs/docs-view.md) | Which files it reads and how to declare dependencies between specs and tasks |
| [Architecture](docs/architecture.md) | Modules, the UI action pattern, git and credentials, Claude Code integration |
| [Development](docs/development.md) | Setup, commands, conventions, checking UI changes, icons |
| [Releasing](docs/releasing.md) | CI, publishing a release, what gets built |
| [Contributing](CONTRIBUTING.md) | Reporting bugs, proposing changes, what a pull request needs |
| [Code of conduct](CODE_OF_CONDUCT.md) | How we treat each other, and how to report a problem |
| [Security](SECURITY.md) | Reporting a vulnerability privately, what's in scope |

## Working on Kestrel with Claude Code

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

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
Kestrel by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.
