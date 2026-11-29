---
name: kestrel-release
description: Prepare and publish a Kestrel release - bump the version, verify, and push to the release branch that triggers the multi-platform GitHub Release. Use when asked to release, ship a version, or bump the version.
---

# Release Kestrel

Releases are published by `.github/workflows/release.yml` when a commit is pushed to `release` (or
`release/**`). It reads the version from `Cargo.toml`, refuses a version that is already released,
builds macOS (universal), Linux and Windows packages, tags the pushed commit `v<version>` and
publishes the GitHub Release. See `docs/releasing.md`.

## Steps

1. Pick the version (semver: fixes → patch, features → minor). Edit `version` in `Cargo.toml`, then run
   `cargo build` so `Cargo.lock` matches.
2. Run the `kestrel-check` skill (clippy, tests, bundle).
3. Commit (`Release v<version>`) on a branch and get it merged into the main branch; wait for the
   **Tests** workflow to pass there.
4. Publishing is outward-facing: confirm with the user, then
   ```sh
   git push origin <main-branch>:release
   ```
5. Follow the run. With `gh`: `gh run watch`. Without it: list runs at
   `https://api.github.com/repos/<owner>/<repo>/actions/runs?branch=release` and check job conclusions
   (see `kestrel-ci-failure`).
6. When it finishes, the release page has three assets: `Kestrel-<v>-macos-universal.zip`,
   `Kestrel-<v>-linux-x64.tar.gz` and `Kestrel-<v>-windows-x64.zip`.

## Notes

- Builds are unsigned; the release notes tell users how to open them.
- To rebuild the release workflow without a new version, delete the GitHub Release and its tag first
  (ask the user, as this is destructive), then run the workflow again.
