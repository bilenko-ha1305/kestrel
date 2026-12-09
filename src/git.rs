//! Thin wrapper over the `git` CLI.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Extra environment for every git call: the active profile's identity and
/// credential helpers (as GIT_CONFIG_* pairs, so tokens never hit argv).
static PROFILE_ENV: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

pub fn set_profile_env(env: Vec<(String, String)>) {
    *PROFILE_ENV.lock().unwrap() = env;
}

/// Portable strftime (git on Windows has no `%-d`); leading zeros are trimmed by `tidy_date`.
const DATE_FORMAT: &str = "--date=format-local:%b %d, %Y at %I:%M %p";

/// "Nov 05, 2026 at 09:05 PM" -> "Nov 5, 2026 at 9:05 PM"
fn tidy_date(d: &str) -> String {
    d.split(' ').map(|w| if w.len() > 1 && w.starts_with('0') && w.as_bytes()[1].is_ascii_digit() { &w[1..] } else { w }).collect::<Vec<_>>().join(" ")
}

fn output(repo: &Path, args: &[&str], ok_codes: &[i32], env: &[(&str, &str)]) -> Result<String, String> {
    let out = crate::platform::command("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0") // fail instead of hanging on a credential prompt
        .env("GIT_EDITOR", "true") // no terminal to edit in: keep git's default message (merge, squash, rebase --continue)
        .envs(PROFILE_ENV.lock().unwrap().iter().map(|(k, v)| (k, v)))
        .envs(env.iter().copied())
        .output()
        .map_err(|e| format!("failed to run git: {e}"))?;
    let code = out.status.code().unwrap_or(-1);
    if ok_codes.contains(&code) {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() { format!("git {} failed ({code})", args.join(" ")) } else { err })
    }
}

pub fn run(repo: &Path, args: &[&str]) -> Result<String, String> {
    output(repo, args, &[0], &[])
}

/// Starts `git rebase -i` onto `base` (a commit, or `--root`) with `todo` as the plan, no editor involved.
pub fn rebase(repo: &Path, base: &str, todo: &str) -> Result<String, String> {
    let editor = r#"printf '%s\n' "$KESTREL_TODO" >"#; // git runs it as `sh -c '<editor> "$@"' <todo file>`
    output(repo, &["rebase", "-i", "--autostash", base], &[0], &[("GIT_SEQUENCE_EDITOR", editor), ("KESTREL_TODO", todo)])
}

/// Where a reworded commit's new message waits until the rebase reaches it (inside the git dir).
pub fn reword_msg_path(repo: &Path, hash: &str) -> Result<PathBuf, String> {
    run(repo, &["rev-parse", "--git-path", &format!("kestrel-reword-{hash}")]).map(|p| repo.join(p.trim()))
}

/// A rebase stopped partway (conflict, or an `exec` that failed) and waits for continue / skip / abort.
pub fn rebase_in_progress(repo: &Path) -> bool {
    ["rebase-merge", "rebase-apply"].iter().any(|d| run(repo, &["rev-parse", "--git-path", d]).is_ok_and(|p| repo.join(p.trim()).is_dir()))
}

/// (hash, subject, full message)
pub type RebaseCommit = (String, String, String);

/// Commits from `from` up to HEAD, oldest first, and the base to rebase onto.
pub fn rebase_commits(repo: &Path, from: &str) -> Result<(String, Vec<RebaseCommit>), String> {
    run(repo, &["merge-base", "--is-ancestor", from, "HEAD"]).map_err(|_| "Pick a commit on the current branch.".to_string())?;
    let parent = format!("{from}^");
    let (base, range) = match run(repo, &["rev-parse", "--verify", "--quiet", &parent]) {
        Ok(p) => (p.trim().to_string(), format!("{parent}..HEAD")),
        Err(_) => ("--root".to_string(), "HEAD".to_string()),
    };
    let out = run(repo, &["log", "--reverse", "--format=%H%x1f%P%x1f%s%x1f%B%x1e", &range])?;
    let mut commits = vec![];
    for rec in out.split('\x1e') {
        let f: Vec<&str> = rec.trim_start_matches('\n').splitn(4, '\x1f').collect();
        if f.len() < 4 {
            continue;
        }
        if f[1].split_whitespace().count() > 1 {
            return Err("There are merge commits after this one; only a straight line of commits can be rebased here.".into());
        }
        commits.push((f[0].to_string(), f[2].to_string(), f[3].trim_end().to_string()));
    }
    Ok((base, commits))
}

/// The rebase plan, oldest first, from (verb, hash) pairs; verbs are git's: pick, reword, squash, fixup, drop.
/// A reword becomes a pick plus an amend from `reword_msg_path`, so it needs no editor and survives a conflict stop.
pub fn rebase_todo(steps: &[(&str, &str)]) -> Result<String, String> {
    let mut todo = String::new();
    let mut kept = false;
    for &(verb, hash) in steps {
        match verb {
            "squash" | "fixup" if !kept => return Err("The first kept commit can't be squashed or fixed up: there's no commit above it to meld into.".into()),
            "drop" => {}
            _ => kept = true,
        }
        if verb == "reword" {
            todo += &format!("pick {hash}\nexec git commit --amend --no-verify --cleanup=strip -F \"$(git rev-parse --git-path kestrel-reword-{hash})\"\n");
        } else {
            todo += &format!("{verb} {hash}\n");
        }
    }
    Ok(todo + "noop\n") // keeps the plan non-empty when everything is dropped
}

/// Plan for squashing the `picked` commits into the oldest of them, as (index into `hashes`, verb), oldest first.
/// `hashes` is the rebase range, oldest first; the other picked commits move up to sit right after the oldest one.
pub fn squash_plan(hashes: &[&str], picked: &[String]) -> Result<Vec<(usize, &'static str)>, String> {
    if picked.iter().any(|p| !hashes.contains(&p.as_str())) {
        return Err("Pick commits on the current branch only.".into());
    }
    let is = |i: &usize| picked.iter().any(|p| p == hashes[*i]);
    let first = (0..hashes.len()).find(is).ok_or("Pick at least two commits to squash.")?;
    let rest = first + 1..hashes.len();
    let mut plan: Vec<_> = (0..=first).map(|i| (i, "pick")).collect();
    plan.extend(rest.clone().filter(is).map(|i| (i, "squash")));
    plan.extend(rest.filter(|i| !is(i)).map(|i| (i, "pick")));
    Ok(plan)
}

pub fn toplevel(path: &Path) -> Result<PathBuf, String> {
    run(path, &["rev-parse", "--show-toplevel"]).map(|s| PathBuf::from(s.trim()))
}

#[derive(Clone)]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub date: String,
    pub refs: Vec<String>,
    pub subject: String,
    /// Set for stash entries, e.g. "stash@{0}".
    pub stash: Option<String>,
}

pub fn log(repo: &Path, limit: usize) -> Result<Vec<Commit>, String> {
    let n = format!("-n{limit}");
    let out = run(
        repo,
        &["log", "--exclude=refs/stash", "--all", "--topo-order", &n, DATE_FORMAT, LOG_FORMAT],
    )?;
    Ok(parse_log(&out))
}

const LOG_FORMAT: &str = "--format=%H%x1f%P%x1f%an%x1f%ad%x1f%D%x1f%s%x1e";

/// Commits that changed `path`, following renames, newest first; up to `rev` (HEAD when None).
pub fn file_log(repo: &Path, path: &str, rev: Option<&str>, limit: usize) -> Result<Vec<Commit>, String> {
    let n = format!("-n{limit}");
    let mut args = vec!["log", "--follow", &n, DATE_FORMAT, LOG_FORMAT];
    args.extend(rev);
    args.extend(["--", path]);
    Ok(parse_log(&run(repo, &args)?))
}

fn parse_log(out: &str) -> Vec<Commit> {
    out
        .split('\x1e')
        .filter_map(|rec| {
            let f: Vec<&str> = rec.trim_start_matches('\n').splitn(6, '\x1f').collect();
            if f.len() < 6 {
                return None;
            }
            Some(Commit {
                hash: f[0].into(),
                parents: f[1].split_whitespace().map(Into::into).collect(),
                author: f[2].into(),
                date: tidy_date(f[3]),
                refs: if f[4].is_empty() { vec![] } else { f[4].split(", ").map(Into::into).collect() },
                subject: f[5].trim_end().into(),
                stash: None,
            })
        })
        .collect()
}

/// One line of `git blame`: the commit that last changed it (all zeros when not committed yet).
#[derive(Clone, Debug, PartialEq)]
pub struct BlameLine {
    pub hash: String,
    pub author: String,
    pub summary: String,
    pub text: String,
}

/// Blames `path` at `rev`, or the working tree file when None.
pub fn blame(repo: &Path, path: &str, rev: Option<&str>) -> Result<Vec<BlameLine>, String> {
    let mut args = vec!["blame", "--porcelain"];
    args.extend(rev);
    args.extend(["--", path]);
    Ok(parse_blame(&run(repo, &args)?))
}

/// `--porcelain` gives author and summary only the first time a commit appears, so they are remembered.
fn parse_blame(out: &str) -> Vec<BlameLine> {
    let mut info: std::collections::HashMap<String, (String, String)> = Default::default();
    let mut cur = String::new();
    let mut lines = vec![];
    for l in out.lines() {
        if let Some(text) = l.strip_prefix('\t') {
            let (author, summary) = info.get(&cur).cloned().unwrap_or_default();
            let text = text.trim_end_matches('\r').replace('\t', "    ");
            lines.push(BlameLine { hash: cur.clone(), author, summary, text });
        } else if let Some(a) = l.strip_prefix("author ") {
            info.entry(cur.clone()).or_default().0 = a.into();
        } else if let Some(s) = l.strip_prefix("summary ") {
            info.entry(cur.clone()).or_default().1 = s.into();
        } else if let Some(h) = l.split(' ').next().filter(|h| h.len() >= 40 && h.bytes().all(|b| b.is_ascii_hexdigit())) {
            cur = h.into();
        }
    }
    lines
}

pub struct FileChange {
    pub path: String,
    pub code: char,
}

/// Returns (staged, unstaged). Untracked files are unstaged with code '?'.
pub fn status(repo: &Path) -> Result<(Vec<FileChange>, Vec<FileChange>), String> {
    let out = run(repo, &["status", "--porcelain=v1", "-z", "--untracked-files=all"])?;
    let (mut staged, mut unstaged) = (vec![], vec![]);
    let mut it = out.split('\0');
    while let Some(e) = it.next() {
        if e.len() < 4 {
            continue;
        }
        let b = e.as_bytes();
        let (x, y) = (b[0] as char, b[1] as char);
        let path = e[3..].to_string();
        if x == 'R' || x == 'C' {
            it.next(); // original path
        }
        if x == '?' {
            unstaged.push(FileChange { path, code: '?' });
            continue;
        }
        if x != ' ' {
            staged.push(FileChange { path: path.clone(), code: x });
        }
        if y != ' ' {
            unstaged.push(FileChange { path, code: y });
        }
    }
    Ok((staged, unstaged))
}

pub struct Branch {
    pub name: String,
    pub remote: bool,
    pub head: bool,
    pub ahead: u32,
    pub behind: u32,
    /// Fully merged into HEAD (local branches only, never the current one).
    pub merged: bool,
}

pub fn branches(repo: &Path) -> Result<Vec<Branch>, String> {
    let out = run(
        repo,
        &["for-each-ref", "--format=%(HEAD)%1f%(refname:short)%1f%(refname)%1f%(upstream:track,nobracket)", "refs/heads", "refs/remotes"],
    )?;
    let merged = run(repo, &["branch", "--merged", "HEAD", "--format=%(refname:short)"]).unwrap_or_default();
    let merged: Vec<&str> = merged.lines().collect();
    Ok(out
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\x1f').collect();
            if f.len() < 4 || f[2].ends_with("/HEAD") {
                return None;
            }
            // track looks like "ahead 1, behind 2" (or "gone", or empty)
            let count = |key: &str| {
                f[3].split(", ").find_map(|p| p.strip_prefix(key)).and_then(|n| n.trim().parse().ok()).unwrap_or(0)
            };
            let (remote, head) = (f[2].starts_with("refs/remotes/"), f[0] == "*");
            Some(Branch {
                name: f[1].into(),
                remote,
                head,
                ahead: count("ahead "),
                behind: count("behind "),
                merged: !remote && !head && merged.contains(&f[1]),
            })
        })
        .collect())
}

/// Cheap summary of the repository state: refs (HEAD, branches, tags, stash), index and working tree.
/// Two equal fingerprints mean nothing visible in Kestrel changed.
pub fn fingerprint(repo: &Path) -> String {
    [
        &["rev-parse", "HEAD"][..],
        &["for-each-ref", "--format=%(objectname) %(refname)"],
        &["status", "--porcelain=v2", "--branch", "--untracked-files=all"],
        &["diff", "--numstat"], // content edits to files that were already modified
        &["stash", "list", "--format=%H"],
    ]
    .iter()
    .map(|args| run(repo, args).unwrap_or_default())
    .collect::<Vec<_>>()
    .join("\x1e")
}

/// Never cleaned up automatically.
const LONG_LIVED: [&str; 5] = ["main", "master", "develop", "dev", "trunk"];

/// Local branches whose last commit is older than `days`; skips the current branch, long-lived
/// names and `keep` (e.g. branches checked out in worktrees).
pub fn stale_branches(repo: &Path, days: u32, keep: &[&str]) -> Vec<String> {
    let out = run(repo, &["for-each-ref", "--format=%(HEAD)%1f%(refname:short)%1f%(committerdate:unix)", "refs/heads"]).unwrap_or_default();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    stale(&out, now, days, keep)
}

fn stale(refs: &str, now: i64, days: u32, keep: &[&str]) -> Vec<String> {
    let cutoff = now - i64::from(days) * 86_400;
    refs.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\x1f').collect();
            let (head, name, when) = (f.first()? == &"*", *f.get(1)?, f.get(2)?.parse::<i64>().ok()?);
            (!head && when < cutoff && !LONG_LIVED.contains(&name) && !keep.contains(&name)).then(|| name.to_string())
        })
        .collect()
}

/// Tags, newest first.
pub fn tags(repo: &Path) -> Vec<String> {
    run(repo, &["for-each-ref", "--sort=-creatordate", "--format=%(refname:short)", "refs/tags"])
        .map(|s| s.lines().map(String::from).collect())
        .unwrap_or_default()
}

/// Stashes, newest first, as graph rows hanging off the commit they were made on.
pub fn stashes(repo: &Path) -> Vec<Commit> {
    let out = run(repo, &["stash", "list", DATE_FORMAT, "--format=%H%x1f%P%x1f%an%x1f%ad%x1f%s"]).unwrap_or_default();
    // Newest first, so the position is the stash index. (%gd can't be used: with
    // --date it turns into a date-based selector.)
    out.lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let f: Vec<&str> = l.splitn(5, '\x1f').collect();
            if f.len() < 5 {
                return None;
            }
            Some(Commit {
                hash: f[0].into(),
                // Only the base commit: the index/untracked parents are stash internals.
                parents: f[1].split_whitespace().take(1).map(Into::into).collect(),
                author: f[2].into(),
                date: tidy_date(f[3]),
                refs: vec![],
                subject: f[4].into(),
                stash: Some(format!("stash@{{{i}}}")),
            })
        })
        .collect()
}

/// One reflog entry: the state `hash` that `action` (e.g. "rebase (finish): …") left behind.
#[derive(Clone, Debug, PartialEq)]
pub struct ReflogEntry {
    pub hash: String,
    pub action: String,
    /// Relative time, e.g. "5 minutes ago".
    pub when: String,
}

/// The reflog of `refname` (the current branch, or HEAD when detached), newest first; entry 0 is the current state.
pub fn reflog(repo: &Path, refname: &str, limit: usize) -> Vec<ReflogEntry> {
    let n = format!("-n{limit}");
    parse_reflog(&run(repo, &["log", "-g", &n, "--date=relative", "--format=%H%x1f%gd%x1f%gs", refname, "--"]).unwrap_or_default())
}

fn parse_reflog(out: &str) -> Vec<ReflogEntry> {
    out.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(3, '\x1f').collect();
            // With --date, %gd is "main@{5 minutes ago}".
            let when = f.get(1)?.split_once('{')?.1.trim_end_matches('}');
            Some(ReflogEntry { hash: f[0].into(), action: f.get(2)?.to_string(), when: when.into() })
        })
        .collect()
}

/// Puts each stash right above its base commit so the graph draws it as a short side branch.
pub fn insert_stashes(commits: &mut Vec<Commit>, stashes: &[Commit]) {
    for s in stashes.iter().rev() {
        if let Some(i) = s.parents.first().and_then(|b| commits.iter().position(|c| &c.hash == b)) {
            commits.insert(i, s.clone());
        }
    }
}

pub struct Worktree {
    pub path: String,
    /// Checked-out branch; None when detached.
    pub branch: Option<String>,
    /// The repository's main working tree (can't be removed).
    pub main: bool,
}

/// All working trees of the repository, main one first.
pub fn worktrees(repo: &Path) -> Vec<Worktree> {
    let out = run(repo, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    out.split("\n\n")
        .filter_map(|block| {
            let path = block.lines().find_map(|l| l.strip_prefix("worktree "))?;
            let branch = block.lines().find_map(|l| l.strip_prefix("branch refs/heads/")).map(String::from);
            Some(Worktree { path: path.into(), branch, main: false })
        })
        .enumerate()
        .map(|(i, w)| Worktree { main: i == 0, ..w })
        .collect()
}

/// (behind, ahead) relative to upstream, None when there is no upstream.
pub fn ahead_behind(repo: &Path) -> Option<(u32, u32)> {
    let out = run(repo, &["rev-list", "--left-right", "--count", "@{upstream}...HEAD"]).ok()?;
    let mut it = out.split_whitespace().map(|n| n.parse().unwrap_or(0));
    Some((it.next()?, it.next()?))
}

#[derive(Clone, PartialEq)]
pub enum DiffSource {
    Unstaged { path: String, untracked: bool },
    Staged(String),
    Commit { hash: String, path: String },
}

impl DiffSource {
    pub fn path(&self) -> &str {
        match self {
            DiffSource::Unstaged { path, .. } | DiffSource::Staged(path) | DiffSource::Commit { path, .. } => path,
        }
    }
}

pub fn diff(repo: &Path, src: &DiffSource) -> Result<String, String> {
    match src {
        // `--no-index` exits 1 when files differ, which is always the case here.
        DiffSource::Unstaged { path, untracked: true } => {
            output(repo, &["diff", "--no-color", "--no-index", "--", "/dev/null", path], &[0, 1], &[])
        }
        DiffSource::Unstaged { path, .. } => run(repo, &["diff", "--no-color", "--", path]),
        DiffSource::Staged(path) => run(repo, &["diff", "--no-color", "--cached", "--", path]),
        DiffSource::Commit { hash, path } => {
            run(repo, &["show", "--no-color", "--format=", "--diff-merges=first-parent", hash, "--", path])
        }
    }
}

/// One file's `git diff` cut down to the chosen `+`/`-` lines (`keep` gets each line's index in the
/// diff). A forward patch is applied to the old side, so unchosen `-` lines stay as context and
/// unchosen `+` lines go; a `reverse` one (applied with `-R` to the new side) the other way round.
/// `None` if nothing is chosen.
pub fn select_patch(diff: &str, keep: impl Fn(usize) -> bool, reverse: bool) -> Option<String> {
    let lines: Vec<&str> = diff.split_terminator('\n').collect(); // keeps `\r` of CRLF files
    let mut i = lines.iter().position(|l| l.starts_with("@@"))?;
    let mut out: String = lines[..i].iter().map(|l| format!("{l}\n")).collect();
    let mut shift = 0i64; // (new - old) line count of the hunks written so far
    let mut any = false;
    while i < lines.len() {
        let mut parts = lines[i].split_whitespace().skip(1);
        let start = |p: Option<&str>| p.and_then(|p| p.get(1..)?.split(',').next()?.parse::<i64>().ok()).unwrap_or(1);
        let (old_start, new_start) = (start(parts.next()), start(parts.next()));
        let (mut body, mut old_n, mut new_n, mut changed, mut prev_kept) = (String::new(), 0i64, 0i64, false, true);
        i += 1;
        while i < lines.len() && !lines[i].starts_with("@@") {
            let l = lines[i];
            i += 1;
            let text = match l.as_bytes().first() {
                Some(b'+' | b'-') => {
                    let add = l.starts_with('+');
                    prev_kept = keep(i - 1) || add == reverse;
                    if keep(i - 1) {
                        changed = true;
                        if add { new_n += 1 } else { old_n += 1 }
                        l.to_string()
                    } else if prev_kept {
                        (old_n, new_n) = (old_n + 1, new_n + 1);
                        format!(" {}", &l[1..]) // unchosen line that exists on the side being patched
                    } else {
                        continue;
                    }
                }
                // "\ No newline at end of file" belongs to the line before it
                Some(b'\\') if prev_kept => l.to_string(),
                Some(b'\\') => continue,
                _ => {
                    prev_kept = true;
                    (old_n, new_n) = (old_n + 1, new_n + 1);
                    l.to_string()
                }
            };
            body += &text;
            body.push('\n');
        }
        if changed {
            let (o, n) = if reverse { (new_start - shift, new_start) } else { (old_start, old_start + shift) };
            out += &format!("@@ -{o},{old_n} +{n},{new_n} @@\n{body}");
            shift += new_n - old_n;
            any = true;
        }
    }
    any.then_some(out)
}

/// Runs `git apply <args>` with `patch` (passed as a file in the git dir: no stdin plumbing needed).
pub fn apply_patch(repo: &Path, patch: &str, args: &[&str]) -> Result<String, String> {
    let file = run(repo, &["rev-parse", "--git-path", "kestrel.patch"]).map(|p| repo.join(p.trim()))?;
    std::fs::write(&file, patch).map_err(|e| format!("can't write {}: {e}", file.display()))?;
    let path = file.to_string_lossy();
    let argv: Vec<&str> = ["apply"].into_iter().chain(args.iter().copied()).chain([path.as_ref()]).collect();
    let r = run(repo, &argv);
    let _ = std::fs::remove_file(&file);
    r
}

/// Raw stdout of a git command, if it succeeds (file contents may not be UTF-8).
fn bytes(repo: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = crate::platform::command("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .envs(PROFILE_ENV.lock().unwrap().iter().map(|(k, v)| (k, v)))
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}

/// The file's contents before and after the change; `None` where it doesn't exist
/// (added, deleted, or renamed from another path).
pub fn file_versions(repo: &Path, src: &DiffSource) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let blob = |spec: String| bytes(repo, &["cat-file", "blob", &spec]);
    let worktree = |p: &str| std::fs::read(repo.join(p)).ok();
    match src {
        DiffSource::Unstaged { path, untracked: true } => (None, worktree(path)),
        DiffSource::Unstaged { path, .. } => (blob(format!(":{path}")), worktree(path)),
        DiffSource::Staged(path) => (blob(format!("HEAD:{path}")), blob(format!(":{path}"))),
        DiffSource::Commit { hash, path } => (blob(format!("{hash}^:{path}")), blob(format!("{hash}:{path}"))),
    }
}

/// Files changed in a commit as (status letter, path).
pub fn commit_files(repo: &Path, hash: &str) -> Result<Vec<(char, String)>, String> {
    let out = run(repo, &["show", "--format=", "--name-status", "--diff-merges=first-parent", "-z", hash])?;
    let mut files = vec![];
    let mut it = out.split('\0').filter(|s| !s.is_empty());
    while let Some(st) = it.next() {
        let code = st.chars().next().unwrap_or('M');
        if code == 'R' || code == 'C' {
            it.next(); // old path
        }
        if let Some(p) = it.next() {
            files.push((code, p.to_string()));
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Before/after bytes for every kind of change, from a real repository.
    #[test]
    fn file_versions_for_each_change_kind() {
        let dir = std::env::temp_dir().join(format!("kestrel-versions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let st = std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap();
            assert!(st.status.success(), "{}", String::from_utf8_lossy(&st.stderr));
            String::from_utf8_lossy(&st.stdout).trim().to_string()
        };
        let write = |name: &str, b: &[u8]| std::fs::write(dir.join(name), b).unwrap();
        let v = |b: &[u8]| Some(b.to_vec());
        git(&["init", "-q"]);
        write("a.png", b"\x89v1");
        git(&["add", "a.png"]);
        git(&["commit", "-qm", "one"]);
        write("a.png", b"\x89v2");
        git(&["add", "a.png"]);
        assert_eq!(file_versions(&dir, &DiffSource::Staged("a.png".into())), (v(b"\x89v1"), v(b"\x89v2")));
        git(&["commit", "-qm", "two"]);
        let head = git(&["rev-parse", "HEAD"]);
        let first = git(&["rev-parse", "HEAD^"]);
        assert_eq!(file_versions(&dir, &DiffSource::Commit { hash: head, path: "a.png".into() }), (v(b"\x89v1"), v(b"\x89v2")));
        assert_eq!(file_versions(&dir, &DiffSource::Commit { hash: first, path: "a.png".into() }), (None, v(b"\x89v1")), "root commit adds it");
        write("a.png", b"\x89v3");
        assert_eq!(file_versions(&dir, &DiffSource::Unstaged { path: "a.png".into(), untracked: false }), (v(b"\x89v2"), v(b"\x89v3")));
        write("new.png", b"\x89n");
        assert_eq!(file_versions(&dir, &DiffSource::Unstaged { path: "new.png".into(), untracked: true }), (None, v(b"\x89n")));
        std::fs::remove_file(dir.join("a.png")).unwrap();
        assert_eq!(file_versions(&dir, &DiffSource::Unstaged { path: "a.png".into(), untracked: false }), (v(b"\x89v2"), None), "deleted");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Stage, unstage and discard single lines and hunks in a real repository.
    #[test]
    fn partial_stage_unstage_discard() {
        let dir = std::env::temp_dir().join(format!("kestrel-hunks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let st = std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap();
            assert!(st.status.success(), "{}", String::from_utf8_lossy(&st.stderr));
        };
        let lines = |f: &dyn Fn(usize) -> String| (1..=20).map(f).collect::<Vec<_>>().join("\n") + "\n";
        let base = lines(&|n| format!("l{n}"));
        std::fs::write(dir.join("f"), &base).unwrap();
        git(&["init", "-q"]);
        // Git for Windows defaults to autocrlf, which would write the discarded file back with CRLF.
        git(&["config", "core.autocrlf", "false"]);
        git(&["add", "f"]);
        git(&["commit", "-qm", "one"]);
        // Two hunks: line 2 replaced and a line added after 3; line 18 replaced.
        let edited = base.replace("l2\n", "L2\n").replace("l3\n", "l3\nnew\n").replace("l18\n", "L18\n");
        std::fs::write(dir.join("f"), &edited).unwrap();
        let cached = || bytes(&dir, &["show", ":f"]).map(|b| String::from_utf8(b).unwrap()).unwrap();
        let diff = || self::diff(&dir, &DiffSource::Unstaged { path: "f".into(), untracked: false }).unwrap();
        let idx = |d: &str, line: &str| d.lines().position(|l| l == line).unwrap();

        // Only the added line of the first hunk: "l2" stays as it was.
        let d = diff();
        let p = select_patch(&d, |i| i == idx(&d, "+new"), false).unwrap();
        apply_patch(&dir, &p, &["--cached"]).unwrap();
        assert_eq!(cached(), base.replace("l3\n", "l3\nnew\n"));

        // The second hunk only.
        let d = diff();
        let (from, to) = (idx(&d, "-l18"), idx(&d, "+L18"));
        apply_patch(&dir, &select_patch(&d, |i| (from..=to).contains(&i), false).unwrap(), &["--cached"]).unwrap();
        assert_eq!(cached(), base.replace("l3\n", "l3\nnew\n").replace("l18\n", "L18\n"));

        // Unstage the added line again; L18 stays staged.
        let d = self::diff(&dir, &DiffSource::Staged("f".into())).unwrap();
        apply_patch(&dir, &select_patch(&d, |i| i == idx(&d, "+new"), true).unwrap(), &["--cached", "-R"]).unwrap();
        assert_eq!(cached(), base.replace("l18\n", "L18\n"));

        // Discard just "+L2" from the working tree (the "-l2" removal is kept, so the line goes away).
        let d = diff();
        apply_patch(&dir, &select_patch(&d, |i| i == idx(&d, "+L2"), true).unwrap(), &["-R"]).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("f")).unwrap(), edited.replace("L2\n", ""));

        assert_eq!(select_patch(&diff(), |_| false, false), None);

        // One line of an untracked file.
        std::fs::write(dir.join("n"), "a\nb\nc\n").unwrap();
        let d = self::diff(&dir, &DiffSource::Unstaged { path: "n".into(), untracked: true }).unwrap();
        apply_patch(&dir, &select_patch(&d, |i| i == idx(&d, "+b"), false).unwrap(), &["--cached"]).unwrap();
        assert_eq!(bytes(&dir, &["show", ":n"]).unwrap(), b"b\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn c(hash: &str, parents: &[&str]) -> Commit {
        Commit {
            hash: hash.into(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            author: String::new(),
            date: String::new(),
            refs: vec![],
            subject: String::new(),
            stash: None,
        }
    }

    #[test]
    fn worktrees_lists_main_and_linked() {
        let base = std::env::temp_dir().join(format!("kestrel-wt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("main");
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["commit", "-q", "--allow-empty", "-m", "a"]);
        git(&["worktree", "add", "-q", "-b", "feature/x", "../linked"]);
        git(&["worktree", "add", "-q", "--detach", "../detached"]);
        let wts = worktrees(&dir);
        let _ = std::fs::remove_dir_all(&base);
        let got: Vec<(&str, Option<&str>, bool)> = wts
            .iter()
            .map(|w| (Path::new(&w.path).file_name().unwrap().to_str().unwrap(), w.branch.as_deref(), w.main))
            .collect();
        assert_eq!(got, [("main", Some("main"), true), ("detached", None, false), ("linked", Some("feature/x"), false)]);
    }

    #[test]
    fn stale_skips_recent_current_long_lived_and_kept_branches() {
        let day = 86_400;
        let now = 1_000 * day;
        let refs = [
            (" ", "old", now - 100 * day),
            (" ", "fresh", now - 10 * day),
            ("*", "current-old", now - 100 * day),
            (" ", "main", now - 500 * day),
            (" ", "in-worktree", now - 100 * day),
            (" ", "feature/old", now - 31 * day),
        ]
        .iter()
        .map(|(h, n, t)| format!("{h}\x1f{n}\x1f{t}"))
        .collect::<Vec<_>>()
        .join("\n");
        assert_eq!(stale(&refs, now, 30, &["in-worktree"]), ["old", "feature/old"]);
        assert!(stale(&refs, now, 365, &[]).is_empty());
    }

    #[test]
    fn fingerprint_changes_with_commits_edits_and_branches() {
        let dir = std::env::temp_dir().join(format!("kestrel-fp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(dir.join("a.txt"), "1\n").unwrap();
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "a"]);
        let mut seen = vec![fingerprint(&dir)];
        assert_eq!(fingerprint(&dir), seen[0], "stable when nothing changes");
        let mut step = |f: &dyn Fn()| {
            f();
            let fp = fingerprint(&dir);
            assert!(!seen.contains(&fp), "state change not detected");
            seen.push(fp);
        };
        step(&|| std::fs::write(dir.join("a.txt"), "2\n").unwrap()); // modified
        step(&|| std::fs::write(dir.join("a.txt"), "2\n3\n").unwrap()); // modified again
        step(&|| git(&["commit", "-q", "-am", "b"])); // committed outside the app
        step(&|| git(&["branch", "feature"]));
        step(&|| std::fs::write(dir.join("new.txt"), "x").unwrap()); // untracked
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn squash_plan_moves_picked_commits_under_the_oldest() {
        let picked = vec!["d".to_string(), "b".to_string()];
        assert_eq!(squash_plan(&["a", "b", "c", "d", "e"], &picked).unwrap(), [(0, "pick"), (1, "pick"), (3, "squash"), (2, "pick"), (4, "pick")]);
        assert!(squash_plan(&["a", "b"], &["x".to_string()]).is_err());
    }

    #[test]
    fn rebase_todo_rejects_squash_without_a_commit_above() {
        assert!(rebase_todo(&[("drop", "a"), ("fixup", "b")]).is_err());
        assert_eq!(rebase_todo(&[("drop", "a"), ("pick", "b"), ("squash", "c")]).unwrap(), "drop a\npick b\nsquash c\nnoop\n");
    }

    /// Reorder, reword, squash, fixup and drop on a real repository, then a conflict stop.
    #[test]
    fn interactive_rebase_applies_the_plan() {
        let dir = std::env::temp_dir().join(format!("kestrel-rebase-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git").arg("-C").arg(&dir).args(args).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        git(&["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "t"), ("user.email", "t@t"), ("commit.gpgsign", "false")] {
            git(&["config", k, v]);
        }
        for f in ["a", "b", "c", "d", "e"] {
            std::fs::write(dir.join(f), f).unwrap();
            git(&["add", f]);
            git(&["commit", "-qm", f]);
        }
        let (base, commits) = rebase_commits(&dir, &git(&["rev-parse", "HEAD~3"])).unwrap();
        assert_eq!(base, git(&["rev-parse", "HEAD~4"]));
        let h: Vec<&str> = commits.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(commits.iter().map(|c| c.1.as_str()).collect::<Vec<_>>(), ["b", "c", "d", "e"]);
        std::fs::write(reword_msg_path(&dir, h[3]).unwrap(), "E reworded\n\nbody").unwrap();
        let todo = rebase_todo(&[("reword", h[3]), ("squash", h[0]), ("drop", h[1]), ("pick", h[2])]).unwrap();
        rebase(&dir, &base, &todo).unwrap();
        assert!(!rebase_in_progress(&dir));
        assert_eq!(git(&["log", "--format=%s"]), "d\nE reworded\na");
        assert_eq!(git(&["show", "-s", "--format=%B", "HEAD~"]).lines().filter(|l| !l.is_empty()).collect::<Vec<_>>(), ["E reworded", "body", "b"]);
        assert_eq!(git(&["ls-files"]), "a\nb\nd\ne", "c was dropped");

        let (base, commits) = rebase_commits(&dir, &git(&["rev-parse", "HEAD~2"])).unwrap();
        assert_eq!(base, "--root");
        let todo = rebase_todo(&[("pick", &commits[0].0), ("fixup", &commits[2].0), ("drop", &commits[1].0)]).unwrap();
        rebase(&dir, &base, &todo).unwrap();
        assert_eq!(git(&["log", "--format=%s"]), "a");
        let commit_x = || {
            std::fs::write(dir.join("x"), "1").unwrap();
            git(&["add", "x"]);
            git(&["commit", "-qm", "x1"]);
            std::fs::write(dir.join("x"), "2").unwrap();
            git(&["commit", "-qam", "x2"]);
        };
        commit_x();
        let (base, commits) = rebase_commits(&dir, &git(&["rev-parse", "HEAD~"])).unwrap();
        rebase(&dir, &base, &rebase_todo(&[("drop", &commits[0].0), ("drop", &commits[1].0)]).unwrap()).unwrap();
        assert_eq!(git(&["log", "--format=%s"]), "a", "everything dropped");
        commit_x();
        let (base, commits) = rebase_commits(&dir, &git(&["rev-parse", "HEAD~"])).unwrap();
        rebase(&dir, &base, &rebase_todo(&[("pick", &commits[1].0), ("pick", &commits[0].0)]).unwrap()).unwrap_err();
        assert!(rebase_in_progress(&dir), "stops on the conflict");
        git(&["rebase", "--abort"]);
        assert!(!rebase_in_progress(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dates_lose_leading_zeros_only() {
        assert_eq!(tidy_date("Nov 05, 2026 at 09:05 PM"), "Nov 5, 2026 at 9:05 PM");
        assert_eq!(tidy_date("Nov 29, 2026 at 10:30 AM"), "Nov 29, 2026 at 10:30 AM");
    }

    #[test]
    fn stashes_sit_right_above_their_base_and_draw_as_a_side_branch() {
        let mut log = vec![c("C", &["B"]), c("B", &["A"]), c("A", &[])];
        let mut s0 = c("S0", &["A"]);
        s0.stash = Some("stash@{0}".into());
        let mut s1 = c("S1", &["B"]);
        s1.stash = Some("stash@{1}".into());
        let orphan = c("S2", &["not-loaded"]); // base older than the log limit: skipped
        insert_stashes(&mut log, &[s0, s1, orphan]);
        let order: Vec<&str> = log.iter().map(|c| c.hash.as_str()).collect();
        assert_eq!(order, ["C", "S1", "B", "S0", "A"]);
        let (rows, _) = crate::graph::build(&log);
        assert_eq!(rows[1].col, 1, "stash gets its own lane");
        assert!(rows[1].bottom.contains(&(1, 0)), "and joins its base's lane");
    }

    #[test]
    fn blame_porcelain_repeats_author_for_later_lines() {
        let a = "a".repeat(40);
        let z = "0".repeat(40);
        let out = format!(
            "{a} 1 1 2\nauthor Ann\nauthor-mail <a@x>\nsummary Add {{x}}\nfilename f.rs\n\tfn x() {{\n\
             {z} 2 2 1\nauthor Not Committed Yet\nsummary Version of f.rs from f.rs\nprevious {a} f.rs\nfilename f.rs\n\t\tnew\r\n\
             {a} 2 3\n\t}}\n"
        );
        let b = parse_blame(&out);
        assert_eq!(b.len(), 3);
        assert_eq!(b[0], BlameLine { hash: a.clone(), author: "Ann".into(), summary: "Add {x}".into(), text: "fn x() {".into() });
        assert_eq!((b[1].hash.as_str(), b[1].author.as_str(), b[1].text.as_str()), (z.as_str(), "Not Committed Yet", "    new"));
        assert_eq!((b[2].hash.as_str(), b[2].author.as_str(), b[2].text.as_str()), (a.as_str(), "Ann", "}"));
    }

    #[test]
    fn reflog_entries_keep_action_and_relative_time() {
        let out = "aaa\x1fmain@{2 minutes ago}\x1frebase (finish): refs/heads/main onto bbb\nccc\x1fmain@{1 hour ago}\x1fcommit: fix {braces}\nbroken line\n";
        let e = parse_reflog(out);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0], ReflogEntry { hash: "aaa".into(), action: "rebase (finish): refs/heads/main onto bbb".into(), when: "2 minutes ago".into() });
        assert_eq!((e[1].action.as_str(), e[1].when.as_str()), ("commit: fix {braces}", "1 hour ago"));
    }
}
