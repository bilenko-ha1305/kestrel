# Contributing to Kestrel

Thanks for helping. Bug reports, ideas and pull requests are all welcome. Everyone taking part follows
the [code of conduct](CODE_OF_CONDUCT.md).

## Reporting a bug

Open an issue with:

- what you did, what you expected, and what happened instead;
- your OS and Kestrel version (or commit), and `git --version`;
- for Claude terminal problems, `claude --version`;
- a screenshot if it's visual.

Don't paste access tokens or private repository contents.

Found a security problem? Don't open an issue; follow [SECURITY.md](SECURITY.md) instead.

## Suggesting a feature

Open an issue describing the problem it solves before writing a large change, so we can agree on the
approach first. Small fixes can go straight to a pull request.

## Making a change

1. Set up the toolchain: see [Development](docs/development.md#setup). The Rust version is pinned in
   `rust-toolchain.toml`; on Linux, install the listed packages first.
2. Create a branch from `master`.
3. Make the change. Keep it focused: one fix or feature per pull request.
4. Run what CI runs; both must pass:

   ```sh
   cargo clippy --locked --all-targets -- -D warnings
   cargo test --locked
   ```

5. Open a pull request against `master`. Explain what changed and why, and add a screenshot for UI
   changes. CI runs on macOS, Linux and Windows.

## Guidelines

The full list is in [Development → Conventions](docs/development.md#conventions). The ones that matter
most:

- **State changes go through `Act`**: panels push actions, `App::apply` performs them
  ([Architecture](docs/architecture.md)).
- **Repository operations use the `git` CLI** through `git::run` / `git::output`, never libgit2.
- **OS-specific code goes in `src/platform.rs`**; start processes with `platform::command`.
- **Use the palette** in `src/app/theme.rs` (`pal().…`) so colors work in light and dark mode.
- **Tokens never reach Claude or command arguments**: they go to git only through environment
  variables.
- **Add tests** next to the code for parsing and layout logic, which is kept free of UI code.
- **Update the docs** in `docs/` when behavior changes (the [user guide](docs/user-guide.md) for
  anything a user sees).

## Commit messages

Short imperative subject ("Add worktrees section", "Fix diff scroll on Windows"), with a body when the
reason isn't obvious.

## Working with Claude Code

The repository has Claude Code skills in `.claude/skills/` and rules in `CLAUDE.md`. Contributions
made with AI assistance are welcome; you are responsible for reviewing and testing them like any
other change. See [Working on Kestrel with Claude Code](README.md#working-on-kestrel-with-claude-code).

## License

Kestrel is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). Unless you say
otherwise, anything you submit for inclusion is licensed the same way, without additional terms.

## Releases

Maintainers publish releases; see [Releasing](docs/releasing.md).
