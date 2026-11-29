---
title: Releasing
type: guide
depends_on: [Development]
---
# Releasing

## Workflows

| Workflow | Runs on | Does |
|---|---|---|
| **Tests** (`.github/workflows/ci.yml`) | push and pull request to `main` / `master` | clippy (`-D warnings`) and tests on macOS, Linux and Windows |
| **Release** (`.github/workflows/release.yml`) | push to `release` or `release/**`, or run by hand | tests, packages for all three platforms, GitHub Release `v<version>` |

Both use the toolchain from `rust-toolchain.toml`.

## Making a release

1. Bump `version` in `Cargo.toml` and run any `cargo` command so `Cargo.lock` follows.
2. Commit and push to the main branch; wait for **Tests** to pass.
3. Push that commit to the release branch:

   ```sh
   git push origin master:release
   ```

The **Release** workflow reads the version, stops early if `v<version>` already exists, builds, then
creates the tag on the pushed commit and publishes the release with install notes.

## What gets published

| File | Contents |
|---|---|
| `Kestrel-<v>-macos-universal.zip` | `Kestrel.app` for Apple Silicon and Intel (`scripts/bundle-macos.sh`, `UNIVERSAL=1`) |
| `Kestrel-<v>-linux-x64.tar.gz` | binary, icon, `.desktop` entry and `install.sh` (`scripts/package-linux.sh`) |
| `Kestrel-<v>-windows-x64.zip` | `Kestrel.exe` with the icon embedded (`scripts/package-windows.ps1`) |

## Signing

Builds are not signed. macOS users right-click → **Open** (or remove the quarantine attribute) on first
launch; Windows SmartScreen shows **More info → Run anyway**. Signing and notarization need an Apple
Developer ID and a Windows code-signing certificate, added as repository secrets and steps in the
release workflow.

## When CI fails

The `kestrel-ci-failure` skill in `.claude/skills/` describes how to find the failing step (with or
without the GitHub CLI) and reproduce it locally with the pinned toolchain.
