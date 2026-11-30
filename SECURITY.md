# Security policy

## Supported versions

Only the [latest release](https://github.com/bilenko-ha1305/kestrel/releases/latest) gets security
fixes. Please update before reporting.

## Reporting a vulnerability

**Don't open a public issue.** Report it privately through GitHub:
[Security → Report a vulnerability](https://github.com/bilenko-ha1305/kestrel/security/advisories/new).

Include:

- what an attacker can do, and what they need (a malicious repository, a crafted remote URL, local
  access, …);
- steps to reproduce, ideally with a minimal repository or file;
- the Kestrel version (or commit) and your OS.

Don't include real tokens, passwords or private repository contents; use throwaway values.

## What to expect

- An acknowledgement within 7 days.
- An assessment and, if confirmed, a plan for a fix within 30 days.
- A fixed release, followed by a published GitHub security advisory. You'll be credited unless you
  prefer not to be.

Please give us that time before disclosing the issue publicly.

## Scope

Kestrel is a desktop git client. Things we especially want to hear about:

- **Credentials:** GitHub, GitLab and Bitbucket tokens leaking out of the OS credential store, into
  command-line arguments, logs, settings files, exported profiles, or to Claude Code. By design they
  only reach git, through environment variables, for the matching host.
- **Untrusted repositories:** opening, viewing or diffing a repository (file names, commit messages,
  Markdown docs, images) that runs code or commands, reads files outside the repository, or crashes
  Kestrel in a way an attacker can control.
- **Remote URLs and API responses:** a crafted remote or server response that makes Kestrel send
  credentials to the wrong host or run unintended commands.
- **Release builds:** problems with the published binaries or the release workflow.

Out of scope:

- What Claude Code does with the permissions you give it: Kestrel runs it in the open repository with
  the permission mode you choose. Report issues in Claude Code itself to Anthropic.
- Behavior of `git` itself, git hooks or git config in a repository you open (git runs them as it
  would in a terminal).
- Attacks that need control of your user account or machine.
- Unsigned builds triggering macOS Gatekeeper or Windows SmartScreen warnings (a known limitation, see
  [Releasing](docs/releasing.md#signing)).
