---
name: kestrel-check
description: Verify a Kestrel change the way CI does - pinned-toolchain clippy with warnings as errors, tests, release build and macOS bundle - and know what can't be checked locally (Windows/Linux). Use before committing or when asked to check, lint, test or build Kestrel.
---

# Check a Kestrel change like CI

CI (`.github/workflows/ci.yml`) runs clippy and tests on macOS, Linux and Windows with the toolchain
pinned in `rust-toolchain.toml`. Reproduce that locally before committing.

## Steps

1. Make sure the pinned toolchain is active (`rustup show active-toolchain` should name the version in
   `rust-toolchain.toml`; if it isn't installed, `rustup toolchain install`).
2. Lint exactly like CI:
   ```sh
   cargo clippy --locked --all-targets -- -D warnings
   ```
3. Test:
   ```sh
   cargo test --locked
   ```
4. For UI or packaging changes, build and launch the app bundle (macOS):
   ```sh
   scripts/bundle-macos.sh && open dist/Kestrel.app
   ```
   For the universal release build: `rustup target add x86_64-apple-darwin aarch64-apple-darwin`, then
   `UNIVERSAL=1 scripts/bundle-macos.sh` and check `lipo -archs dist/Kestrel.app/Contents/MacOS/kestrel`.
5. For visual changes, use the `kestrel-ui-snapshot` skill to look at the result.

## Common failures

- `float_literal_f32_fallback`: a float literal passed to an `impl Into<f32>` parameter
  (`Stroke::new(1.0, …)`). Write `1.0_f32`. `cargo fix --allow-dirty --all-targets` applies it everywhere.
- `--locked` fails: `Cargo.lock` is out of date. Run `cargo build` and commit the lock file.
- Clippy passes locally but not in CI: the local toolchain isn't the pinned one (check step 1).

## Windows and Linux

Cross-compiling from macOS fails in the `ring` crate's C build (it needs the target's system headers),
so `cargo check --target x86_64-pc-windows-msvc` is not a useful check. Keep OS-specific code in
`src/platform.rs` or behind `cfg`, re-read it carefully, and let CI's Linux and Windows jobs compile it.
Linux needs `pkg-config libgtk-3-dev libdbus-1-dev libxkbcommon-dev libxcb-render0-dev
libxcb-shape0-dev libxcb-xfixes0-dev`.

## Report

State what ran and the result (for example "clippy clean, 11 tests passed, bundle built"), and what wasn't
checked (Windows/Linux until CI runs, visuals unless a snapshot was taken).
