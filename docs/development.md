---
title: Development
type: guide
depends_on: [Architecture]
---
# Development

## Setup

- [rustup](https://rustup.rs). The toolchain is pinned in `rust-toolchain.toml` (currently 1.100.1,
  with clippy), so `cargo` picks the right version automatically. Run `rustup toolchain install` if it
  isn't installed yet.
- git, and the Claude Code CLI to try the Claude terminal.
- **Linux only:** `sudo apt-get install pkg-config libgtk-3-dev libdbus-1-dev libxkbcommon-dev
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev` (file dialogs, Secret Service, windowing).

## Everyday commands

```sh
cargo run                                         # debug build
cargo run --release -- /path/to/repo              # open a repository directly
cargo clippy --locked --all-targets -- -D warnings  # what CI runs
cargo test --locked
scripts/bundle-macos.sh                           # dist/Kestrel.app + zip
```

## Project layout

```
src/            the app (see Architecture)
assets/         logo.svg, generated icons (Kestrel.icns, icon.png, kestrel.ico)
scripts/        packaging and icon scripts
docs/           this documentation
.github/        CI and release workflows
.claude/skills/ Claude Code skills for working on this repo
```

## Conventions

- **Warnings are errors** in CI (`-D warnings`). New lints arrive when the pinned toolchain is
  bumped on purpose.
- **Float literals for egui sizes need a type** when the parameter is `impl Into<f32>`:
  `Stroke::new(1.0_f32, BORDER)` (lint `float_literal_f32_fallback`).
- **State changes go through `Act`.** Panels push actions; `App::apply` performs them.
- **OS differences live in `platform.rs`** (or behind `cfg!`). Spawn child processes with
  `platform::command`, which hides console windows on Windows.
- **Run git through `git::run` / `git::output`**, which add the profile environment and disable
  prompts.
- **Colors come from the palette** in `app/theme.rs`: `pal().text`, `pal().border`, … Each field has a
  light and a dark value; add a field (to both `LIGHT` and `DARK`) instead of writing a color literal
  in a panel. Sizes are constants there too.
- **Tests** sit next to the code (`#[cfg(test)]`). Parsing and layout logic is kept UI-free so it can be
  tested.

## Claude Code setup

`.claude/settings.json` enables the [ponytail](https://github.com/DietrichGebert/ponytail) plugin for
everyone working in this repo (Claude Code asks to install it on first open). Project skills live in
`.claude/skills/`: `kestrel-check`, `kestrel-ui-snapshot`, `kestrel-ci-failure`, `kestrel-release`,
`kestrel-icons` and the vendored `ui-ux-pro-max`. `CLAUDE.md` has the rules Claude follows here.

## Checking UI changes

Screenshots of the running app may be unavailable (for example without screen-recording permission).
The `kestrel-ui-snapshot` skill in `.claude/skills/` renders any view off-screen to a PNG with
`egui_kittest` so the result can be inspected, then removes the temporary test.

## Platforms

CI builds and tests on macOS, Linux (Ubuntu 22.04, for older glibc) and Windows. Cross-compiling from
macOS is not practical (the `ring` crate needs the target's C headers), so rely on CI for Windows and
Linux. See [Releasing](releasing.md).

## Icons

The logo is `assets/logo.svg`. After editing it, run `scripts/make-icons.sh` (needs `resvg`:
`cargo install resvg`) and commit the generated `Kestrel.icns`, `icon.png` and `kestrel.ico`.
