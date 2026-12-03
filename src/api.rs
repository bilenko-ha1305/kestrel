//! Minimal GitHub / GitLab / Bitbucket REST calls: who am I, which repos can I clone, create a release,
//! which pull requests are mine or wait for my review, a pull request's files, checks and line comments,
//! reviews, creating and merging pull requests, issues.

use serde_json::Value;

use crate::profiles::Provider;

#[derive(Clone)]
pub struct Creds {
    pub provider: Provider,
    pub host: String,
    pub user: String,
    pub token: String,
}

pub struct RemoteRepo {
    pub provider: Provider,
    pub name: String,
    pub url: String,
    pub private: bool,
}

fn api_base(c: &Creds) -> String {
    match c.provider {
        Provider::GitHub if c.host == "github.com" => "https://api.github.com".into(),
        Provider::GitHub => format!("https://{}/api/v3", c.host), // GitHub Enterprise
        Provider::GitLab => format!("https://{}/api/v4", c.host),
        Provider::Bitbucket => "https://api.bitbucket.org/2.0".into(),
    }
}

fn get(c: &Creds, path: &str) -> Result<Value, String> {
    request(c, "GET", path, None)
}

fn request(c: &Creds, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    // DELETE and some PUTs answer 204 with no body.
    let text = request_text(c, method, path, body)?;
    if text.trim().is_empty() { Ok(Value::Null) } else { serde_json::from_str(&text).map_err(|e| e.to_string()) }
}

fn request_text(c: &Creds, method: &str, path: &str, body: Option<Value>) -> Result<String, String> {
    let url = format!("{}{path}", api_base(c));
    let req = ureq::request(method, &url).set("User-Agent", "kestrel").set("Accept", "application/json");
    let req = match c.provider {
        Provider::GitHub => req.set("Authorization", &format!("Bearer {}", c.token)),
        Provider::GitLab => req.set("PRIVATE-TOKEN", &c.token),
        Provider::Bitbucket => req.set("Authorization", &format!("Basic {}", base64(&format!("{}:{}", c.user, c.token)))),
    };
    let req = req.timeout(std::time::Duration::from_secs(20));
    let res = match body {
        Some(b) => req.send_json(b),
        None => req.call(),
    };
    match res {
        Ok(resp) => resp.into_string().map_err(|e| e.to_string()),
        Err(ureq::Error::Status(401, _)) | Err(ureq::Error::Status(403, _)) => {
            Err("The token was rejected. Check it and its permissions.".into())
        }
        Err(ureq::Error::Status(code, resp)) => {
            // GitHub/GitLab explain 4xx errors (e.g. "tag_name already_exists") in the body.
            let v: Value = resp.into_json().unwrap_or_default();
            let why = [&v["errors"][0]["code"], &v["errors"][0]["field"], &v["message"]]
                .iter()
                .filter_map(|x| x.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            Err(if why.is_empty() { format!("{} returned HTTP {code}", c.provider.label()) } else { format!("{}: {why}", c.provider.label()) })
        }
        Err(e) => Err(format!("Could not reach {}: {e}", c.host)),
    }
}

/// Checks the credentials and returns the account name.
pub fn verify(c: &Creds) -> Result<String, String> {
    let v = get(c, "/user")?;
    let key = match c.provider {
        Provider::GitHub => "login",
        Provider::GitLab | Provider::Bitbucket => "username",
    };
    v[key].as_str().map(String::from).ok_or_else(|| "Unexpected response from the server".into())
}

/// Most recently updated repos the account can access (first 100).
pub fn list_repos(c: &Creds) -> Result<Vec<RemoteRepo>, String> {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let repo = |name: String, url: String, private: bool| RemoteRepo { provider: c.provider, name, url, private };
    Ok(match c.provider {
        Provider::GitHub => get(c, "/user/repos?per_page=100&sort=updated")?
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| repo(s(&r["full_name"]), s(&r["clone_url"]), r["private"].as_bool().unwrap_or(false)))
            .collect(),
        Provider::GitLab => get(c, "/projects?membership=true&simple=true&per_page=100&order_by=last_activity_at")?
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| repo(s(&r["path_with_namespace"]), s(&r["http_url_to_repo"]), r["visibility"] != "public"))
            .collect(),
        Provider::Bitbucket => get(c, "/repositories?role=member&pagelen=100&sort=-updated_on")?["values"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                let href = r["links"]["clone"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|l| l["name"] == "https")
                    .map(|l| s(&l["href"]))
                    .unwrap_or_default();
                // Drop the "user@" Bitbucket puts in the URL; the profile's helper supplies it.
                let url = match href.strip_prefix("https://").and_then(|h| h.split_once('@')) {
                    Some((_, rest)) => format!("https://{rest}"),
                    None => href,
                };
                repo(s(&r["full_name"]), url, r["is_private"].as_bool().unwrap_or(false))
            })
            .collect(),
    })
}

/// Host and "owner/repo" path of a remote URL (https, ssh or scp-like).
pub fn remote_project(url: &str) -> Option<(String, String)> {
    let u = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let rest = match u.split_once("://") {
        Some((_, r)) => r.to_string(),
        None => u.replacen(':', "/", 1), // git@host:owner/repo
    };
    // Drop "user@" before the host.
    let rest = match (rest.find('@'), rest.find('/')) {
        (Some(at), Some(slash)) if at < slash => rest[at + 1..].to_string(),
        _ => rest,
    };
    let (host, path) = rest.split_once('/')?;
    let host = host.split(':').next()?.to_string(); // drop a port
    (!host.is_empty() && path.contains('/')).then(|| (host, path.to_string()))
}

pub struct NewRelease {
    pub tag: String,
    /// Commit hash or existing tag the release points at.
    pub target: String,
    pub title: String,
    pub notes: String,
    pub draft: bool,
    pub prerelease: bool,
}

/// Creates the release (and its tag, if new) on the host; returns its web page.
pub fn create_release(c: &Creds, project: &str, r: &NewRelease) -> Result<String, String> {
    let s = |v: &Value| v.as_str().map(String::from);
    match c.provider {
        Provider::GitHub => {
            let body = serde_json::json!({
                "tag_name": r.tag, "target_commitish": r.target, "name": r.title,
                "body": r.notes, "draft": r.draft, "prerelease": r.prerelease,
            });
            let v = request(c, "POST", &format!("/repos/{project}/releases"), Some(body))?;
            s(&v["html_url"]).ok_or_else(|| "Unexpected response from GitHub".into())
        }
        Provider::GitLab => {
            let body = serde_json::json!({ "tag_name": r.tag, "ref": r.target, "name": r.title, "description": r.notes });
            let id = enc(project);
            let v = request(c, "POST", &format!("/projects/{id}/releases"), Some(body))?;
            Ok(s(&v["_links"]["self"]).unwrap_or_else(|| format!("https://{}/{project}/-/releases", c.host)))
        }
        Provider::Bitbucket => Err("Bitbucket has no releases. Create and push a tag instead.".into()),
    }
}

#[derive(Clone)]
pub struct PullRequest {
    /// "owner/repo" (GitLab: "group/project").
    pub repo: String,
    pub number: u64,
    pub title: String,
    pub author: String,
    pub url: String,
    /// "YYYY-MM-DD" of the last update.
    pub updated: String,
    pub draft: bool,
}

/// Open pull requests (GitLab: merge requests) the account created, and those waiting for its review;
/// in one repository ("owner/repo") or across all of them.
pub fn pull_requests(c: &Creds, login: &str, project: Option<&str>) -> Result<(Vec<PullRequest>, Vec<PullRequest>), String> {
    match c.provider {
        Provider::GitHub => {
            let repo = project.map(|p| format!("+repo%3A{p}")).unwrap_or_default();
            let search = |q: &str| -> Result<Vec<PullRequest>, String> {
                let v = get(c, &format!("/search/issues?q={q}{repo}+is%3Apr+is%3Aopen+archived%3Afalse&sort=updated&per_page=50"))?;
                Ok(v["items"].as_array().into_iter().flatten().map(github_pr).collect())
            };
            Ok((search("author%3A%40me")?, search("review-requested%3A%40me")?))
        }
        Provider::GitLab => {
            let base = project.map(|p| format!("/projects/{}", p.replace('/', "%2F"))).unwrap_or_default();
            let list = |q: &str| -> Result<Vec<PullRequest>, String> {
                let v = get(c, &format!("{base}/merge_requests?state=opened&per_page=50&order_by=updated_at&{q}"))?;
                Ok(v.as_array().into_iter().flatten().map(gitlab_mr).collect())
            };
            Ok((list("scope=created_by_me")?, list(&format!("scope=all&reviewer_username={}", enc(login)))?))
        }
        Provider::Bitbucket => Err("Bitbucket pull requests aren't supported yet.".into()),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CheckState {
    Success,
    Failure,
    Running,
    Pending,
    Skipped,
}

pub struct Check {
    pub name: String,
    pub state: CheckState,
    pub url: String,
    /// GitHub Actions or GitLab job id: it has a log and can be re-run.
    pub job: Option<u64>,
}

pub struct PrFile {
    pub path: String,
    /// Path before a rename (same as `path` otherwise).
    pub old_path: String,
    /// A(dded), D(eleted), R(enamed) or M(odified).
    pub status: char,
    /// Unified diff hunks; empty for binary files.
    pub patch: String,
}

pub struct PrDetail {
    pub body: String,
    pub head: String,
    pub base: String,
    /// "open", "merged", "closed".
    pub state: String,
    pub checks: Vec<Check>,
    /// GitLab: the pipeline page.
    pub pipeline_url: Option<String>,
    pub files: Vec<PrFile>,
    /// Base, start and head commits (GitLab needs all three to place a line comment; GitHub the head).
    pub sha: [String; 3],
    pub threads: Vec<Thread>,
}

/// A conversation on one line of a pull request's diff.
pub struct Thread {
    /// GitHub: id of the first comment; GitLab: discussion id.
    pub id: String,
    pub path: String,
    /// Line in the new file, or (removed lines) in the old one; neither = the line is gone (outdated).
    pub new_line: Option<u32>,
    pub old_line: Option<u32>,
    /// (author, text), oldest first.
    pub comments: Vec<(String, String)>,
}

/// Where a new line comment goes: the file and the line's number on each side (a context line has both).
pub struct LineRef {
    pub path: String,
    pub old_path: String,
    pub old: Option<u32>,
    pub new: Option<u32>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum MergeMethod {
    Merge,
    Squash,
    Rebase,
}

pub struct NewPr {
    pub title: String,
    pub body: String,
    pub head: String,
    pub base: String,
    pub draft: bool,
    /// Usernames.
    pub reviewers: Vec<String>,
    pub labels: Vec<String>,
}

/// Issues have the same fields as pull requests (`draft` is always false).
pub type Issue = PullRequest;

#[derive(Clone, Copy, PartialEq)]
pub enum Review {
    Approve,
    RequestChanges,
    Comment,
}

/// GitHub check run (`status` + `conclusion`) or commit status (`state` only, pass it as status).
fn github_check_state(status: &str, conclusion: &str) -> CheckState {
    match (status, conclusion) {
        (_, "success") | ("success", _) => CheckState::Success,
        (_, "failure" | "timed_out" | "action_required" | "startup_failure") | ("failure" | "error", _) => CheckState::Failure,
        (_, "skipped" | "neutral" | "cancelled" | "stale") => CheckState::Skipped,
        ("in_progress", _) => CheckState::Running,
        _ => CheckState::Pending,
    }
}

fn gitlab_job_state(status: &str) -> CheckState {
    match status {
        "success" => CheckState::Success,
        "failed" => CheckState::Failure,
        "running" => CheckState::Running,
        "skipped" | "canceled" | "manual" => CheckState::Skipped,
        _ => CheckState::Pending,
    }
}

/// Description, branches, changed files and checks (GitHub check runs and statuses, GitLab pipeline jobs).
pub fn pr_detail(c: &Creds, project: &str, number: u64) -> Result<PrDetail, String> {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let list = |v: Value| v.as_array().cloned().unwrap_or_default();
    match c.provider {
        Provider::GitHub => {
            let pr = get(c, &format!("/repos/{project}/pulls/{number}"))?;
            let sha = s(&pr["head"]["sha"]);
            let files = list(get(c, &format!("/repos/{project}/pulls/{number}/files?per_page=100"))?)
                .iter()
                .map(|f| PrFile {
                    path: s(&f["filename"]),
                    old_path: f["previous_filename"].as_str().map_or_else(|| s(&f["filename"]), String::from),
                    status: match f["status"].as_str() {
                        Some("added") => 'A',
                        Some("removed") => 'D',
                        Some("renamed") => 'R',
                        _ => 'M',
                    },
                    patch: s(&f["patch"]),
                })
                .collect();
            // Checks are best-effort: a token without checks access still shows the rest.
            let mut checks: Vec<Check> = list(get(c, &format!("/repos/{project}/commits/{sha}/check-runs?per_page=100")).map(|v| v["check_runs"].clone()).unwrap_or_default())
                .iter()
                .map(|r| Check {
                    name: s(&r["name"]),
                    state: github_check_state(&s(&r["status"]), &s(&r["conclusion"])),
                    url: s(&r["html_url"]),
                    // An Actions check run's id is its job id; other apps' checks have no log here.
                    job: r["id"].as_u64().filter(|_| r["app"]["slug"] == "github-actions"),
                })
                .collect();
            checks.extend(
                list(get(c, &format!("/repos/{project}/commits/{sha}/status")).map(|v| v["statuses"].clone()).unwrap_or_default())
                    .iter()
                    .map(|r| Check { name: s(&r["context"]), state: github_check_state(&s(&r["state"]), ""), url: s(&r["target_url"]), job: None }),
            );
            let state = if pr["merged"].as_bool() == Some(true) { "merged".into() } else { s(&pr["state"]) };
            let threads = github_threads(&list(get(c, &format!("/repos/{project}/pulls/{number}/comments?per_page=100")).unwrap_or_default()));
            let sha = [s(&pr["base"]["sha"]), s(&pr["base"]["sha"]), sha];
            Ok(PrDetail { body: s(&pr["body"]), head: s(&pr["head"]["label"]), base: s(&pr["base"]["ref"]), state, checks, pipeline_url: None, files, sha, threads })
        }
        Provider::GitLab => {
            let id = enc(project);
            let mr = get(c, &format!("/projects/{id}/merge_requests/{number}"))?;
            let changes = get(c, &format!("/projects/{id}/merge_requests/{number}/diffs?per_page=100"))
                .or_else(|_| get(c, &format!("/projects/{id}/merge_requests/{number}/changes")).map(|v| v["changes"].clone()))?;
            let files = list(changes)
                .iter()
                .map(|f| PrFile {
                    path: s(&f["new_path"]),
                    old_path: s(&f["old_path"]),
                    status: if f["new_file"] == true {
                        'A'
                    } else if f["deleted_file"] == true {
                        'D'
                    } else if f["renamed_file"] == true {
                        'R'
                    } else {
                        'M'
                    },
                    patch: s(&f["diff"]),
                })
                .collect();
            let pipeline = &mr["head_pipeline"];
            let mut checks: Vec<Check> = match pipeline["id"].as_u64() {
                Some(pid) => list(get(c, &format!("/projects/{id}/pipelines/{pid}/jobs?per_page=100")).unwrap_or_default())
                    .iter()
                    .map(|j| Check { name: format!("{} · {}", s(&j["stage"]), s(&j["name"])), state: gitlab_job_state(&s(&j["status"])), url: s(&j["web_url"]), job: j["id"].as_u64() })
                    .collect(),
                None => vec![],
            };
            checks.reverse(); // the API lists the newest job first
            let state = match mr["state"].as_str() {
                Some("opened") => "open".into(),
                other => other.unwrap_or_default().to_string(),
            };
            Ok(PrDetail {
                body: s(&mr["description"]),
                head: s(&mr["source_branch"]),
                base: s(&mr["target_branch"]),
                state,
                checks,
                pipeline_url: pipeline["web_url"].as_str().map(String::from),
                files,
                sha: ["base_sha", "start_sha", "head_sha"].map(|k| s(&mr["diff_refs"][k])),
                threads: gitlab_threads(&list(get(c, &format!("/projects/{id}/merge_requests/{number}/discussions?per_page=100")).unwrap_or_default())),
            })
        }
        Provider::Bitbucket => Err("Bitbucket pull requests aren't supported yet.".into()),
    }
}

/// A job's log as plain text.
pub fn job_log(c: &Creds, project: &str, job: u64) -> Result<String, String> {
    let raw = match c.provider {
        // Redirects to a signed download; ureq drops the Authorization header when following it.
        Provider::GitHub => request_text(c, "GET", &format!("/repos/{project}/actions/jobs/{job}/logs"), None)?,
        Provider::GitLab => request_text(c, "GET", &format!("/projects/{}/jobs/{job}/trace", enc(project)), None)?,
        Provider::Bitbucket => return Err("Bitbucket pipelines aren't supported yet.".into()),
    };
    Ok(clean_log(&raw))
}

/// Runs a finished job again.
pub fn rerun_job(c: &Creds, project: &str, job: u64) -> Result<(), String> {
    match c.provider {
        Provider::GitHub => request(c, "POST", &format!("/repos/{project}/actions/jobs/{job}/rerun"), None).map(|_| ()),
        Provider::GitLab => request(c, "POST", &format!("/projects/{}/jobs/{job}/retry", enc(project)), None).map(|_| ()),
        Provider::Bitbucket => Err("Bitbucket pipelines aren't supported yet.".into()),
    }
}

/// Drops terminal colors, GitLab's section markers (text before a `\r`) and GitHub's line timestamps.
fn clean_log(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        let line = line.rsplit('\r').next().unwrap_or(line);
        let mut chars = line.chars().peekable();
        let mut clean = String::new();
        while let Some(ch) = chars.next() {
            if ch == '\x1b' {
                // ESC [ params final-letter
                if chars.next_if_eq(&'[').is_some() {
                    while chars.next().is_some_and(|c| !c.is_ascii_alphabetic()) {}
                }
            } else {
                clean.push(ch);
            }
        }
        // "2026-12-03T10:00:00.1234567Z message"
        let stamped = clean.len() > 20 && clean.as_bytes()[4] == b'-' && clean.as_bytes()[10] == b'T';
        let text = match clean.split_once("Z ").filter(|(t, _)| stamped && t.len() < 32) {
            Some((_, rest)) => rest,
            None => &clean,
        };
        out.push_str(text);
        out.push('\n');
    }
    out
}

/// Approve, request changes (GitHub only) or comment, with an optional message.
pub fn submit_review(c: &Creds, project: &str, number: u64, kind: Review, body: &str) -> Result<(), String> {
    match c.provider {
        Provider::GitHub => {
            let event = match kind {
                Review::Approve => "APPROVE",
                Review::RequestChanges => "REQUEST_CHANGES",
                Review::Comment => "COMMENT",
            };
            request(c, "POST", &format!("/repos/{project}/pulls/{number}/reviews"), Some(serde_json::json!({ "event": event, "body": body }))).map(|_| ())
        }
        Provider::GitLab => {
            let id = enc(project);
            if kind == Review::RequestChanges {
                return Err("GitLab has no \"request changes\"; leave a comment instead.".into());
            }
            if kind == Review::Approve {
                request(c, "POST", &format!("/projects/{id}/merge_requests/{number}/approve"), Some(serde_json::json!({})))?;
            }
            if !body.trim().is_empty() {
                request(c, "POST", &format!("/projects/{id}/merge_requests/{number}/notes"), Some(serde_json::json!({ "body": body })))?;
            }
            Ok(())
        }
        Provider::Bitbucket => Err("Bitbucket pull requests aren't supported yet.".into()),
    }
}

/// Starts a thread on one line of the diff.
pub fn comment_line(c: &Creds, project: &str, number: u64, sha: &[String; 3], l: &LineRef, body: &str) -> Result<(), String> {
    match c.provider {
        Provider::GitHub => {
            let (line, side) = match (l.new, l.old) {
                (Some(n), _) => (n, "RIGHT"),
                (None, Some(o)) => (o, "LEFT"),
                _ => return Err("This line can't take a comment".into()),
            };
            let body = serde_json::json!({ "body": body, "commit_id": sha[2], "path": l.path, "line": line, "side": side });
            request(c, "POST", &format!("/repos/{project}/pulls/{number}/comments"), Some(body)).map(|_| ())
        }
        Provider::GitLab => {
            let mut pos = serde_json::json!({
                "position_type": "text", "base_sha": sha[0], "start_sha": sha[1], "head_sha": sha[2],
                "new_path": l.path, "old_path": l.old_path,
            });
            if let Some(n) = l.new {
                pos["new_line"] = n.into();
            }
            if let Some(o) = l.old {
                pos["old_line"] = o.into();
            }
            let id = enc(project);
            request(c, "POST", &format!("/projects/{id}/merge_requests/{number}/discussions"), Some(serde_json::json!({ "body": body, "position": pos }))).map(|_| ())
        }
        Provider::Bitbucket => Err("Bitbucket pull requests aren't supported yet.".into()),
    }
}

/// Answers in an existing line thread.
pub fn reply(c: &Creds, project: &str, number: u64, thread: &str, body: &str) -> Result<(), String> {
    let body = Some(serde_json::json!({ "body": body }));
    match c.provider {
        Provider::GitHub => request(c, "POST", &format!("/repos/{project}/pulls/{number}/comments/{thread}/replies"), body).map(|_| ()),
        Provider::GitLab => request(c, "POST", &format!("/projects/{}/merge_requests/{number}/discussions/{thread}/notes", enc(project)), body).map(|_| ()),
        Provider::Bitbucket => Err("Bitbucket pull requests aren't supported yet.".into()),
    }
}

/// Opens a pull request; returns its web page and, if reviewers or labels couldn't be added, why.
pub fn create_pr(c: &Creds, project: &str, p: &NewPr) -> Result<(String, Option<String>), String> {
    let mut warn = vec![];
    let url = match c.provider {
        Provider::GitHub => {
            let body = serde_json::json!({ "title": p.title, "body": p.body, "head": p.head, "base": p.base, "draft": p.draft });
            let v = request(c, "POST", &format!("/repos/{project}/pulls"), Some(body))?;
            let n = v["number"].as_u64().unwrap_or(0);
            if !p.reviewers.is_empty() {
                if let Err(e) = request(c, "POST", &format!("/repos/{project}/pulls/{n}/requested_reviewers"), Some(serde_json::json!({ "reviewers": p.reviewers }))) {
                    warn.push(format!("reviewers not added ({e})"));
                }
            }
            if !p.labels.is_empty() {
                if let Err(e) = request(c, "POST", &format!("/repos/{project}/issues/{n}/labels"), Some(serde_json::json!({ "labels": p.labels }))) {
                    warn.push(format!("labels not added ({e})"));
                }
            }
            v["html_url"].as_str().unwrap_or_default().to_string()
        }
        Provider::GitLab => {
            let mut ids = vec![];
            for r in &p.reviewers {
                match get(c, &format!("/users?username={}", enc(r))).ok().and_then(|v| v[0]["id"].as_u64()) {
                    Some(id) => ids.push(id),
                    None => warn.push(format!("no GitLab user {r}")),
                }
            }
            let title = if p.draft { format!("Draft: {}", p.title) } else { p.title.clone() };
            let body = serde_json::json!({
                "source_branch": p.head, "target_branch": p.base, "title": title, "description": p.body,
                "labels": p.labels.join(","), "reviewer_ids": ids,
            });
            let v = request(c, "POST", &format!("/projects/{}/merge_requests", enc(project)), Some(body))?;
            v["web_url"].as_str().unwrap_or_default().to_string()
        }
        Provider::Bitbucket => return Err("Bitbucket pull requests aren't supported yet.".into()),
    };
    Ok((url, (!warn.is_empty()).then(|| warn.join("; "))))
}

/// Merges, then deletes the source branch on the host if asked (GitHub: not when it is in a fork).
pub fn merge_pr(c: &Creds, project: &str, number: u64, method: MergeMethod, delete_branch: bool) -> Result<(), String> {
    match c.provider {
        Provider::GitHub => {
            let m = match method {
                MergeMethod::Merge => "merge",
                MergeMethod::Squash => "squash",
                MergeMethod::Rebase => "rebase",
            };
            request(c, "PUT", &format!("/repos/{project}/pulls/{number}/merge"), Some(serde_json::json!({ "merge_method": m })))?;
            if delete_branch {
                let pr = get(c, &format!("/repos/{project}/pulls/{number}"))?;
                let same_repo = pr["head"]["repo"]["full_name"].as_str().is_some_and(|r| r.eq_ignore_ascii_case(project));
                if let Some(branch) = pr["head"]["ref"].as_str().filter(|_| same_repo) {
                    let path: Vec<String> = branch.split('/').map(enc).collect();
                    request(c, "DELETE", &format!("/repos/{project}/git/refs/heads/{}", path.join("/")), None)
                        .map_err(|e| format!("Merged, but the branch wasn't deleted: {e}"))?;
                }
            }
            Ok(())
        }
        Provider::GitLab => {
            if method == MergeMethod::Rebase {
                return Err("GitLab merges with the project's merge method; choose Merge or Squash.".into());
            }
            let body = serde_json::json!({ "squash": method == MergeMethod::Squash, "should_remove_source_branch": delete_branch });
            request(c, "PUT", &format!("/projects/{}/merge_requests/{number}/merge", enc(project)), Some(body)).map(|_| ())
        }
        Provider::Bitbucket => Err("Bitbucket pull requests aren't supported yet.".into()),
    }
}

/// Open issues of the repository (first 50, most recently updated first).
pub fn issues(c: &Creds, project: &str) -> Result<Vec<Issue>, String> {
    match c.provider {
        // GitHub lists pull requests as issues too; drop them.
        Provider::GitHub => Ok(get(c, &format!("/repos/{project}/issues?state=open&sort=updated&per_page=50"))?
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["pull_request"].is_null())
            .map(github_pr)
            .collect()),
        Provider::GitLab => Ok(get(c, &format!("/projects/{}/issues?state=opened&order_by=updated_at&per_page=50", enc(project)))?
            .as_array()
            .into_iter()
            .flatten()
            .map(gitlab_mr)
            .collect()),
        Provider::Bitbucket => Err("Bitbucket issues aren't supported yet.".into()),
    }
}

pub fn create_issue(c: &Creds, project: &str, title: &str, body: &str) -> Result<Issue, String> {
    match c.provider {
        Provider::GitHub => request(c, "POST", &format!("/repos/{project}/issues"), Some(serde_json::json!({ "title": title, "body": body }))).map(|v| github_pr(&v)),
        Provider::GitLab => {
            request(c, "POST", &format!("/projects/{}/issues", enc(project)), Some(serde_json::json!({ "title": title, "description": body }))).map(|v| gitlab_mr(&v))
        }
        Provider::Bitbucket => Err("Bitbucket issues aren't supported yet.".into()),
    }
}

/// Branch name for starting work on an issue: "fix/123-short-title".
pub fn issue_branch(number: u64, title: &str) -> String {
    let mut slug = String::new();
    for ch in title.to_lowercase().chars() {
        if slug.len() >= 40 {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() { format!("fix/{number}") } else { format!("fix/{number}-{slug}") }
}

/// Issue number a branch is named after: "fix/123-title", "123-title", "feature/123".
// shortcut: "release/2024" reads as issue 2024; callers only trust numbers of issues that exist.
pub fn branch_issue(branch: &str) -> Option<u64> {
    let last = branch.rsplit('/').next()?;
    let digits = last.len() - last.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = &last[digits..];
    (digits > 0 && (rest.starts_with('-') || (rest.is_empty() && branch.contains('/')))).then(|| last[..digits].parse().ok())?
}

/// Your open pull requests that have at least one approval.
pub fn approved_prs(c: &Creds) -> Result<Vec<PullRequest>, String> {
    match c.provider {
        Provider::GitHub => {
            let v = get(c, "/search/issues?q=author%3A%40me+review%3Aapproved+is%3Apr+is%3Aopen+archived%3Afalse&sort=updated&per_page=50")?;
            Ok(v["items"].as_array().into_iter().flatten().map(github_pr).collect())
        }
        Provider::GitLab => {
            let mine = get(c, "/merge_requests?state=opened&scope=created_by_me&per_page=20&order_by=updated_at")?;
            Ok(mine
                .as_array()
                .into_iter()
                .flatten()
                .filter(|m| {
                    let path = format!("/projects/{}/merge_requests/{}/approvals", m["project_id"], m["iid"]);
                    get(c, &path).is_ok_and(|a| a["approved_by"].as_array().is_some_and(|l| !l.is_empty()))
                })
                .map(gitlab_mr)
                .collect())
        }
        Provider::Bitbucket => Ok(vec![]),
    }
}

/// Creates an empty repository on the account; returns its HTTPS clone URL.
pub fn create_repo(c: &Creds, name: &str, description: &str, private: bool) -> Result<String, String> {
    match c.provider {
        Provider::GitHub => {
            let v = request(c, "POST", "/user/repos", Some(serde_json::json!({ "name": name, "description": description, "private": private })))?;
            v["clone_url"].as_str().map(String::from).ok_or_else(|| "Unexpected response from GitHub".into())
        }
        Provider::GitLab => {
            let body = serde_json::json!({ "name": name, "path": name, "description": description, "visibility": if private { "private" } else { "public" } });
            let v = request(c, "POST", "/projects", Some(body))?;
            v["http_url_to_repo"].as_str().map(String::from).ok_or_else(|| "Unexpected response from GitLab".into())
        }
        Provider::Bitbucket => Err("Creating Bitbucket repositories isn't supported yet.".into()),
    }
}

/// License text from GitHub's public license list (for licenses not bundled with the app).
pub fn license_text(spdx: &str) -> Result<String, String> {
    let url = format!("https://api.github.com/licenses/{}", spdx.to_lowercase());
    let v: Value = ureq::get(&url)
        .set("User-Agent", "kestrel")
        .timeout(std::time::Duration::from_secs(20))
        .call()
        .map_err(|e| format!("Could not download the {spdx} license: {e}"))?
        .into_json()
        .map_err(|e| e.to_string())?;
    v["body"].as_str().map(String::from).ok_or_else(|| format!("No text for the {spdx} license"))
}

/// Percent-encodes a path segment or query value ("group/project" -> "group%2Fproject").
fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// Review comments, in creation order, grouped into threads by the comment they answer.
fn github_threads(comments: &[Value]) -> Vec<Thread> {
    let mut out: Vec<Thread> = vec![];
    for c in comments {
        let said = (text(&c["user"]["login"]), text(&c["body"]));
        match c["in_reply_to_id"].as_u64() {
            Some(root) => {
                if let Some(t) = out.iter_mut().find(|t| t.id == root.to_string()) {
                    t.comments.push(said);
                }
            }
            None => {
                let line = c["line"].as_u64().map(|l| l as u32);
                let left = c["side"] == "LEFT";
                out.push(Thread { id: c["id"].to_string(), path: text(&c["path"]), new_line: line.filter(|_| !left), old_line: line.filter(|_| left), comments: vec![said] });
            }
        }
    }
    out
}

/// Discussions that sit on a diff line (the others are general comments and system notes).
fn gitlab_threads(discussions: &[Value]) -> Vec<Thread> {
    discussions
        .iter()
        .filter_map(|d| {
            let notes = d["notes"].as_array()?;
            let pos = &notes.first()?["position"];
            let line = |k: &str| pos[k].as_u64().map(|l| l as u32);
            (!pos.is_null()).then(|| Thread {
                id: text(&d["id"]),
                path: text(&pos["new_path"]),
                new_line: line("new_line"),
                old_line: line("old_line"),
                comments: notes.iter().filter(|n| n["system"] != true).map(|n| (text(&n["author"]["username"]), text(&n["body"]))).collect(),
            })
        })
        .collect()
}

fn day(v: &Value) -> String {
    v.as_str().unwrap_or_default().chars().take(10).collect()
}

fn github_pr(v: &Value) -> PullRequest {
    let repo_url = v["repository_url"].as_str().unwrap_or_default();
    PullRequest {
        repo: repo_url.split("/repos/").nth(1).unwrap_or(repo_url).to_string(),
        number: v["number"].as_u64().unwrap_or(0),
        title: v["title"].as_str().unwrap_or_default().to_string(),
        author: v["user"]["login"].as_str().unwrap_or_default().to_string(),
        url: v["html_url"].as_str().unwrap_or_default().to_string(),
        updated: day(&v["updated_at"]),
        draft: v["draft"].as_bool().unwrap_or(false),
    }
}

fn gitlab_mr(v: &Value) -> PullRequest {
    let full = v["references"]["full"].as_str().unwrap_or_default(); // "group/project!12", issues "group/project#12"
    PullRequest {
        repo: full.split(['!', '#']).next().unwrap_or_default().to_string(),
        number: v["iid"].as_u64().unwrap_or(0),
        title: v["title"].as_str().unwrap_or_default().to_string(),
        author: v["author"]["username"].as_str().unwrap_or_default().to_string(),
        url: v["web_url"].as_str().unwrap_or_default().to_string(),
        updated: day(&v["updated_at"]),
        draft: v["draft"].as_bool().unwrap_or(false),
    }
}

fn base64(input: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let b = input.as_bytes();
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for chunk in b.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |acc, (i, &x)| acc | (x as u32) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::CheckState::*;

    #[test]
    fn check_states_normalize_across_github_and_gitlab() {
        let gh = super::github_check_state;
        assert_eq!(gh("completed", "success"), Success);
        assert_eq!(gh("completed", "failure"), Failure);
        assert_eq!(gh("completed", "timed_out"), Failure);
        assert_eq!(gh("completed", "skipped"), Skipped);
        assert_eq!(gh("in_progress", ""), Running);
        assert_eq!(gh("queued", ""), Pending);
        assert_eq!(gh("error", ""), Failure); // commit status
        assert_eq!(gh("pending", ""), Pending);
        let gl = super::gitlab_job_state;
        assert_eq!([gl("success"), gl("failed"), gl("running"), gl("manual"), gl("created")], [Success, Failure, Running, Skipped, Pending]);
    }

    #[test]
    fn pull_requests_parse_from_github_and_gitlab_json() {
        let gh = serde_json::json!({
            "repository_url": "https://api.github.com/repos/acme/shop", "number": 7, "title": "Add cart",
            "user": {"login": "ann"}, "html_url": "https://github.com/acme/shop/pull/7",
            "updated_at": "2026-11-29T10:00:00Z", "draft": true
        });
        let p = super::github_pr(&gh);
        assert_eq!((p.repo.as_str(), p.number, p.author.as_str(), p.updated.as_str(), p.draft), ("acme/shop", 7, "ann", "2026-11-29", true));
        let gl = serde_json::json!({
            "references": {"full": "group/sub/shop!12"}, "iid": 12, "title": "Fix login",
            "author": {"username": "bob"}, "web_url": "https://gitlab.com/group/sub/shop/-/merge_requests/12",
            "updated_at": "2026-11-30T08:00:00.000Z", "draft": false
        });
        let m = super::gitlab_mr(&gl);
        assert_eq!((m.repo.as_str(), m.number, m.author.as_str(), m.updated.as_str()), ("group/sub/shop", 12, "bob", "2026-11-30"));
    }

    #[test]
    fn remote_project_parses_common_url_forms() {
        let p = |u| super::remote_project(u).map(|(h, p)| format!("{h} {p}"));
        assert_eq!(p("https://github.com/acme/shop.git").as_deref(), Some("github.com acme/shop"));
        assert_eq!(p("https://user@bitbucket.org/acme/shop.git").as_deref(), Some("bitbucket.org acme/shop"));
        assert_eq!(p("git@github.com:acme/shop.git").as_deref(), Some("github.com acme/shop"));
        assert_eq!(p("ssh://git@gitlab.example.com:2222/group/sub/shop.git").as_deref(), Some("gitlab.example.com group/sub/shop"));
        assert_eq!(p("https://gitlab.com/group/shop/").as_deref(), Some("gitlab.com group/shop"));
        assert_eq!(p("/local/path/repo"), None);
    }

    #[test]
    fn line_threads_parse_from_github_and_gitlab_json() {
        let gh = serde_json::json!([
            {"id": 1, "path": "a.rs", "line": 5, "side": "RIGHT", "user": {"login": "ann"}, "body": "why?"},
            {"id": 2, "in_reply_to_id": 1, "path": "a.rs", "line": 5, "user": {"login": "bob"}, "body": "because"},
            {"id": 3, "path": "b.rs", "line": 9, "side": "LEFT", "user": {"login": "ann"}, "body": "gone?"},
            {"id": 4, "path": "b.rs", "line": null, "user": {"login": "ann"}, "body": "outdated"}
        ]);
        let t = super::github_threads(gh.as_array().unwrap());
        assert_eq!(t.len(), 3);
        assert_eq!((t[0].id.as_str(), t[0].new_line, t[0].comments.len()), ("1", Some(5), 2));
        assert_eq!((t[1].new_line, t[1].old_line), (None, Some(9)));
        assert_eq!((t[2].new_line, t[2].old_line), (None, None));
        let gl = serde_json::json!([
            {"id": "d1", "notes": [{"body": "general", "author": {"username": "x"}, "position": null}]},
            {"id": "d2", "notes": [
                {"body": "here", "author": {"username": "ann"}, "position": {"new_path": "a.rs", "new_line": 3, "old_line": 2}},
                {"body": "changed the line", "system": true, "author": {"username": "ann"}},
                {"body": "ok", "author": {"username": "bob"}}
            ]}
        ]);
        let t = super::gitlab_threads(gl.as_array().unwrap());
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].id.as_str(), t[0].path.as_str(), t[0].new_line, t[0].old_line, t[0].comments.len()), ("d2", "a.rs", Some(3), Some(2), 2));
    }

    #[test]
    fn issue_branches_round_trip() {
        assert_eq!(super::issue_branch(123, "Crash when saving: \"Untitled\" file!"), "fix/123-crash-when-saving-untitled-file");
        assert_eq!(super::issue_branch(7, "Ошибка"), "fix/7");
        assert!(super::issue_branch(1, &"a ".repeat(60)).len() <= "fix/1-".len() + 40);
        let b = super::branch_issue;
        assert_eq!([b("fix/123-crash"), b("123-crash"), b("feature/45"), b("main"), b("v2"), b("2024"), b("fix/12a")], [Some(123), Some(123), Some(45), None, None, None, None]);
    }

    #[test]
    fn logs_lose_colors_sections_and_timestamps() {
        let gh = "2026-12-03T10:00:00.1234567Z ##[group]Run cargo test\n2026-12-03T10:00:01.0000000Z \x1b[31merror\x1b[0m: failed\n";
        assert_eq!(super::clean_log(gh), "##[group]Run cargo test\nerror: failed\n");
        let gl = "\x1b[0Ksection_start:1700000000:step_script\r\x1b[0K\x1b[32;1m$ make\x1b[0;m\nplain\n";
        assert_eq!(super::clean_log(gl), "$ make\nplain\n");
    }

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(super::base64("user:pass"), "dXNlcjpwYXNz");
        assert_eq!(super::base64("ab"), "YWI=");
        assert_eq!(super::base64("a"), "YQ==");
    }
}
