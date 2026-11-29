# Kestrel

A macOS git client with a built-in Claude Code chat: commit graph, diffs, staging,
stashes, profiles with their own GitHub / GitLab / Bitbucket accounts and Claude Code config.

```
cargo run --release
scripts/bundle-macos.sh   # builds dist/Kestrel.app
```

## CI and releases

- **Tests:** every push and pull request to `main`/`master` runs clippy and the tests on macOS, Linux and Windows.
- **Release:** bump `version` in `Cargo.toml`, then push to the `release` branch
  (`git push origin HEAD:release`). CI builds macOS (universal), Linux and Windows packages
  and publishes them as GitHub Release `v<version>`, tagging the pushed commit.
  Pushing an already released version fails early; bump the version first.
