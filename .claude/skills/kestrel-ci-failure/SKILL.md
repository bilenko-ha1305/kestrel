---
name: kestrel-ci-failure
description: Diagnose and fix a failing Kestrel GitHub Actions run (Tests or Release) - find the failing job and step with or without the gh CLI, reproduce it locally with the pinned toolchain, fix, and say how to push. Use when given an Actions run/job URL or told CI is red.
---

# Fix a failing CI run

## 1. Find what failed

With the GitHub CLI (best, includes logs):

```sh
gh run view <run-id> --log-failed
```

Without it, the public API still shows jobs, steps and annotations for a public repository (full logs
need authentication):

```sh
R=https://api.github.com/repos/<owner>/<repo>
curl -s $R/actions/runs/<run-id>/jobs | python3 -c "
import json,sys
for j in json.load(sys.stdin)['jobs']:
    print(j['id'], j['name'], j['conclusion'], [s['name'] for s in j['steps'] if s['conclusion']=='failure'])"
curl -s $R/check-runs/<job-id>/annotations   # error annotations, e.g. 'Process completed with exit code 101'
```

A run URL looks like `https://github.com/<owner>/<repo>/actions/runs/<run-id>/job/<job-id>`.

## 2. Read the pattern

- **All platforms fail at the same step (often Clippy), and it passes locally:** a toolchain
  difference. CI uses `rust-toolchain.toml`; check that the pinned version is what runs locally
  (`rustup show active-toolchain`). New lints arrive with new Rust versions.
- **Fails before any step ("configuration … not supported"):** the runner image was retired. Use
  `macos-latest`, `windows-latest`, or a currently supported `ubuntu-XX.04`.
- **Only Linux:** a missing system package (see the apt list in the workflow) or Linux-only code in
  `platform.rs`.
- **Only Windows:** Windows-only code (`cfg(windows)`), paths, or the `build.rs` icon step
  (`winresource`).
- **Release: "vX is already released":** bump `version` in `Cargo.toml` (and `Cargo.lock`).

## 3. Reproduce and fix

Install the exact toolchain CI used without changing the default:

```sh
rustup toolchain install <version> --profile minimal -c clippy
cargo +<version> clippy --locked --all-targets -- -D warnings
```

Fix, then run the `kestrel-check` skill. Machine-applicable lint fixes: `cargo fix --allow-dirty
--all-targets` / `cargo clippy --fix --allow-dirty --all-targets`.

## 4. Hand back

Commit on a branch (not the default branch) and give the user the merge/push command. Don't push
without being asked. After they push, check the new run's job conclusions the same way.
