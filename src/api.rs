//! Minimal GitHub / GitLab / Bitbucket REST calls: who am I, which repos can I clone, create a release,
//! which pull requests are mine or wait for my review, a pull request's files and checks, reviews.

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
        Ok(resp) => resp.into_json::<Value>().map_err(|e| e.to_string()),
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
            let id = project.replace('/', "%2F");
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
            let user: String = login.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
            Ok((list("scope=created_by_me")?, list(&format!("scope=all&reviewer_username={user}"))?))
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
}

pub struct PrFile {
    pub path: String,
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
}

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
                .map(|r| Check { name: s(&r["name"]), state: github_check_state(&s(&r["status"]), &s(&r["conclusion"])), url: s(&r["html_url"]) })
                .collect();
            checks.extend(
                list(get(c, &format!("/repos/{project}/commits/{sha}/status")).map(|v| v["statuses"].clone()).unwrap_or_default())
                    .iter()
                    .map(|r| Check { name: s(&r["context"]), state: github_check_state(&s(&r["state"]), ""), url: s(&r["target_url"]) }),
            );
            let state = if pr["merged"].as_bool() == Some(true) { "merged".into() } else { s(&pr["state"]) };
            Ok(PrDetail { body: s(&pr["body"]), head: s(&pr["head"]["label"]), base: s(&pr["base"]["ref"]), state, checks, pipeline_url: None, files })
        }
        Provider::GitLab => {
            let id = project.replace('/', "%2F");
            let mr = get(c, &format!("/projects/{id}/merge_requests/{number}"))?;
            let changes = get(c, &format!("/projects/{id}/merge_requests/{number}/diffs?per_page=100"))
                .or_else(|_| get(c, &format!("/projects/{id}/merge_requests/{number}/changes")).map(|v| v["changes"].clone()))?;
            let files = list(changes)
                .iter()
                .map(|f| PrFile {
                    path: s(&f["new_path"]),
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
                    .map(|j| Check { name: format!("{} · {}", s(&j["stage"]), s(&j["name"])), state: gitlab_job_state(&s(&j["status"])), url: s(&j["web_url"]) })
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
            })
        }
        Provider::Bitbucket => Err("Bitbucket pull requests aren't supported yet.".into()),
    }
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
            let id = project.replace('/', "%2F");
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
    let full = v["references"]["full"].as_str().unwrap_or_default(); // "group/project!12"
    PullRequest {
        repo: full.split('!').next().unwrap_or_default().to_string(),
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
    fn base64_matches_rfc4648() {
        assert_eq!(super::base64("user:pass"), "dXNlcjpwYXNz");
        assert_eq!(super::base64("ab"), "YWI=");
        assert_eq!(super::base64("a"), "YQ==");
    }
}
