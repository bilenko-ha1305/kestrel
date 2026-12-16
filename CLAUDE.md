# Kestrel

Desktop git client with Claude Code built in. Rust + egui/eframe 0.31, one binary, macOS / Windows / Linux.

- Architecture and module map: `docs/architecture.md`. Conventions and setup: `docs/development.md`.
- Toolchain is pinned in `rust-toolchain.toml`; CI runs `cargo clippy --locked --all-targets -- -D warnings`
  and `cargo test --locked` on all three OSes.

## Rules

- State changes go through the `Act` enum and `App::apply`; panels only push actions.
- Repository operations use the `git` CLI via `git::run` / `git::output`, never libgit2.
- OS differences belong in `src/platform.rs`; spawn processes with `platform::command`.
- Colors come from the palette in `src/app/theme.rs` (`pal().text`, …), which has light and dark
  versions; never hard-code a color in a panel. The look is minimal, macOS-like.
- Float literals for egui `impl Into<f32>` parameters need `_f32` (`Stroke::new(1.0_f32, …)`).
- Git host tokens never go to Claude or into command arguments; only through env vars to git.
  Claude Code gets only the commit identity and `CLAUDE_CONFIG_DIR` (`Profile::claude_env`).
- Keep parsing/layout logic UI-free and unit-tested (`docs.rs`, `graph.rs`, `git.rs`).

## Skills (`.claude/skills/`)

- `kestrel-check`: before committing.
- `kestrel-ui-snapshot`: after visual changes (screenshots of the live app may be unavailable).
- `kestrel-ci-failure`: when CI is red.
- `kestrel-release`: to publish a version.
- `kestrel-icons`: to change the logo.
- `ui-ux-pro-max`: design guidance for new UI.

Plugin `ponytail` (enabled in `.claude/settings.json`): smallest change that fully solves the task;
`ponytail-review` before committing larger changes, `ponytail-audit` for whole-repo checks,
`ponytail-debt` to list `shortcut:` comments.
