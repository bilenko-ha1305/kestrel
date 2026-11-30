//! Minimal GitHub / GitLab / Bitbucket REST calls: who am I, which repos can I clone, create a release.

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
