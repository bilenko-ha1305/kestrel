//! Profiles: commit identity, open repositories and hosting accounts.
//! Settings are stored as JSON with the app's state; tokens live in the OS keychain.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Kept from the app's old name so saved tokens keep working.
const KEYCHAIN_SERVICE: &str = "ai-git-app";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Provider {
    GitHub,
    GitLab,
    Bitbucket,
}

impl Provider {
    pub const ALL: [Provider; 3] = [Provider::GitHub, Provider::GitLab, Provider::Bitbucket];

    pub fn label(self) -> &'static str {
        match self {
            Provider::GitHub => "GitHub",
            Provider::GitLab => "GitLab",
            Provider::Bitbucket => "Bitbucket",
        }
    }

    pub fn default_host(self) -> &'static str {
        match self {
            Provider::GitHub => "github.com",
            Provider::GitLab => "gitlab.com",
            Provider::Bitbucket => "bitbucket.org",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Provider::GitHub => "github",
            Provider::GitLab => "gitlab",
            Provider::Bitbucket => "bitbucket",
        }
    }

    pub fn token_help(self) -> &'static str {
        match self {
            Provider::GitHub => "Personal access token with the repo scope (Settings → Developer settings → Tokens).",
            Provider::GitLab => "Personal access token with api and write_repository scopes (Preferences → Access tokens).",
            Provider::Bitbucket => "Your username and an app password with repository read/write and account read.",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    pub host: String,
    /// Account name reported by the provider.
    pub login: String,
    /// Username for basic auth (Bitbucket); empty for token-only providers.
    #[serde(default)]
    pub auth_user: String,
}

impl Account {
    /// Username git sends together with the token over HTTPS.
    fn git_user(&self, p: Provider) -> &str {
        match p {
            Provider::GitHub => &self.login,
            Provider::GitLab => "oauth2",
            Provider::Bitbucket => &self.auth_user,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub git_name: String,
    #[serde(default)]
    pub git_email: String,
    #[serde(default)]
    pub repos: Vec<String>,
    #[serde(default)]
    pub active_repo: Option<String>,
    #[serde(default)]
    pub accounts: BTreeMap<Provider, Account>,
    #[serde(default)]
    pub claude: ClaudeSettings,
    #[serde(default)]
    pub cleanup: BranchCleanup,
    /// Pull request events already notified ("review <url>", "approved <url>"); None until the first check.
    #[serde(default)]
    pub notified: Option<Vec<String>>,
    /// Pinned local branches per repository path: listed first, never auto-deleted.
    #[serde(default)]
    pub pinned: BTreeMap<String, Vec<String>>,
    /// Branches linked to an issue by hand, per repository path: branch -> issue number.
    #[serde(default)]
    pub issue_links: BTreeMap<String, BTreeMap<String, u64>>,
}

/// Delete local branches with no new commits for `days` (merged ones only).
#[derive(Clone, Serialize, Deserialize)]
pub struct BranchCleanup {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_days")]
    pub days: u32,
}

fn default_days() -> u32 {
    90
}

impl Default for BranchCleanup {
    fn default() -> Self {
        BranchCleanup { enabled: false, days: default_days() }
    }
}

/// How Claude Code runs for a profile.
#[derive(Clone, Serialize, Deserialize)]
pub struct ClaudeSettings {
    /// CLAUDE_CONFIG_DIR: its own sign-in, settings, MCP servers and sessions.
    /// Empty = whatever Claude Code uses when started normally.
    #[serde(default)]
    pub config_dir: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_mode")]
    pub mode: String,
}

fn default_mode() -> String {
    "acceptEdits".into()
}

impl Default for ClaudeSettings {
    fn default() -> Self {
        ClaudeSettings { config_dir: String::new(), model: String::new(), mode: default_mode() }
    }
}

impl ClaudeSettings {
    /// The config folder with `~` expanded, if one is set.
    pub fn config_path(&self) -> Option<String> {
        let d = self.config_dir.trim();
        if d.is_empty() {
            return None;
        }
        let home = crate::platform::home().display().to_string();
        Some(match d.strip_prefix("~/") {
            Some(rest) => format!("{home}/{rest}"),
            None if d == "~" => home,
            None => d.to_string(),
        })
    }
}

impl Profile {
    pub fn new(name: &str) -> Self {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        Profile {
            id: format!("p{nanos:x}"),
            name: name.into(),
            git_name: String::new(),
            git_email: String::new(),
            repos: vec![],
            active_repo: None,
            accounts: BTreeMap::new(),
            claude: ClaudeSettings::default(),
            cleanup: BranchCleanup::default(),
            notified: None,
            pinned: BTreeMap::new(),
            issue_links: BTreeMap::new(),
        }
    }

    /// JSON for sharing or moving to another machine: identity, repositories and Claude settings.
    /// Integrations are left out: their tokens stay in this machine's keychain.
    pub fn export(&self) -> String {
        let mut p = self.clone();
        p.id.clear();
        p.accounts.clear();
        p.notified = None;
        serde_json::to_string_pretty(&p).unwrap_or_default()
    }

    /// A new profile (fresh id) from `export` output; repositories missing on this machine are dropped.
    pub fn import(json: &str) -> Result<Profile, String> {
        let mut p: Profile = serde_json::from_str(json).map_err(|e| format!("Not a Kestrel profile: {e}"))?;
        p.id = Profile::new("").id;
        p.accounts.clear();
        p.repos.retain(|r| std::path::Path::new(r).is_dir());
        if !p.active_repo.as_ref().is_some_and(|r| p.repos.contains(r)) {
            p.active_repo = p.repos.first().cloned();
        }
        Ok(p)
    }

    /// Commit identity; empty fields fall back to the user's git config.
    pub fn identity_env(&self) -> Vec<(String, String)> {
        let mut env = vec![];
        let name = self.git_name.trim();
        let email = self.git_email.trim();
        if !name.is_empty() {
            env.push(("GIT_AUTHOR_NAME".into(), name.into()));
            env.push(("GIT_COMMITTER_NAME".into(), name.into()));
        }
        if !email.is_empty() {
            env.push(("GIT_AUTHOR_EMAIL".into(), email.into()));
            env.push(("GIT_COMMITTER_EMAIL".into(), email.into()));
        }
        env
    }

    /// Environment for Claude Code: commit identity and config folder. Never git tokens.
    pub fn claude_env(&self) -> Vec<(String, String)> {
        let mut env = self.identity_env();
        if let Some(dir) = self.claude.config_path() {
            env.push(("CLAUDE_CONFIG_DIR".into(), dir));
        }
        env
    }

    /// Identity plus a credential helper per connected host. The helper reads the
    /// token from an env var, and an empty helper first clears other helpers (e.g. the
    /// macOS keychain) for that host only, so other hosts behave as before.
    pub fn git_env(&self, tokens: &BTreeMap<Provider, String>) -> Vec<(String, String)> {
        let mut env = self.identity_env();
        let mut config: Vec<(String, String)> = vec![];
        for (p, acct) in &self.accounts {
            let Some(token) = tokens.get(p) else { continue };
            let n = p.key().to_uppercase();
            env.push((format!("AIGIT_{n}_USER"), acct.git_user(*p).into()));
            env.push((format!("AIGIT_{n}_TOKEN"), token.clone()));
            let key = format!("credential.https://{}.helper", acct.host);
            config.push((key.clone(), String::new()));
            config.push((
                key,
                format!("!f() {{ test \"$1\" = get && echo \"username=$AIGIT_{n}_USER\" && echo \"password=$AIGIT_{n}_TOKEN\"; }}; f"),
            ));
        }
        if !config.is_empty() {
            env.push(("GIT_CONFIG_COUNT".into(), config.len().to_string()));
            for (i, (k, v)) in config.into_iter().enumerate() {
                env.push((format!("GIT_CONFIG_KEY_{i}"), k));
                env.push((format!("GIT_CONFIG_VALUE_{i}"), v));
            }
        }
        env
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Store {
    pub profiles: Vec<Profile>,
    pub active: String,
    /// The start screen was opened past (a repo opened, or skipped).
    #[serde(default)]
    pub welcomed: bool,
    /// "light", "dark", or empty to follow the system.
    #[serde(default)]
    pub theme: String,
    /// Also write the active profile's identity to the global git config (`git config --global`),
    /// so other tools and terminals commit as that profile.
    #[serde(default)]
    pub system_identity: bool,
}

fn entry(profile_id: &str, p: Provider) -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYCHAIN_SERVICE, &format!("{profile_id}/{}", p.key())).map_err(|e| e.to_string())
}

pub fn token(profile_id: &str, p: Provider) -> Option<String> {
    entry(profile_id, p).ok()?.get_password().ok()
}

pub fn set_token(profile_id: &str, p: Provider, token: &str) -> Result<(), String> {
    entry(profile_id, p)?.set_password(token).map_err(|e| format!("Keychain: {e}"))
}

pub fn delete_token(profile_id: &str, p: Provider) {
    if let Ok(e) = entry(profile_id, p) {
        let _ = e.delete_credential();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn export_import_round_trip_without_accounts() {
        let mut p = Profile::new("Work");
        p.git_email = "me@work.example".into();
        p.claude.config_dir = "~/.claude-work".into();
        let here = std::env::temp_dir().display().to_string();
        p.repos = vec!["/no/such/repo".into(), here.clone()];
        p.active_repo = Some("/no/such/repo".into());
        p.accounts.insert(Provider::GitHub, Account { host: "github.com".into(), login: "me".into(), auth_user: String::new() });
        let json = p.export();
        assert!(!json.contains("github.com") && !json.contains(&p.id));
        let q = Profile::import(&json).unwrap();
        assert_ne!(q.id, p.id);
        assert_eq!((q.name.as_str(), q.git_email.as_str(), q.claude.config_dir.as_str()), ("Work", "me@work.example", "~/.claude-work"));
        assert_eq!(q.repos, vec![here.clone()]);
        assert_eq!(q.active_repo, Some(here));
        assert!(q.accounts.is_empty());
        assert!(Profile::import("{}").is_err());
    }

    #[test]
    fn claude_env_points_at_profile_config_folder_without_tokens() {
        let mut p = Profile::new("t");
        assert!(!p.claude_env().iter().any(|(k, _)| k == "CLAUDE_CONFIG_DIR"));
        p.claude.config_dir = "~/.claude-work".into();
        let home = crate::platform::home().display().to_string();
        assert!(p.claude_env().contains(&("CLAUDE_CONFIG_DIR".into(), format!("{home}/.claude-work"))));
        p.accounts.insert(Provider::GitHub, Account { host: "github.com".into(), login: "o".into(), auth_user: String::new() });
        assert!(!p.claude_env().iter().any(|(k, _)| k.contains("TOKEN")));
    }

    /// git must get the profile token for the connected host, and nothing for other hosts.
    #[test]
    fn credential_helper_serves_token_for_connected_host_only() {
        let mut p = Profile::new("t");
        p.git_name = "Test User".into();
        p.accounts.insert(Provider::GitHub, Account { host: "github.com".into(), login: "octo".into(), auth_user: String::new() });
        let tokens = BTreeMap::from([(Provider::GitHub, "tok123".to_string())]);
        let env = p.git_env(&tokens);
        let fill = |host: &str| {
            let mut c = Command::new("git");
            c.args(["credential", "fill"])
                .env("GIT_TERMINAL_PROMPT", "0")
                .env("GIT_ASKPASS", "") // never prompt during tests
                .env("SSH_ASKPASS", "")
                .envs(env.iter().map(|(k, v)| (k, v)))
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null());
            let mut child = c.spawn().unwrap();
            use std::io::Write;
            child.stdin.take().unwrap().write_all(format!("protocol=https\nhost={host}\n\n").as_bytes()).unwrap();
            String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
        };
        let out = fill("github.com");
        assert!(out.contains("username=octo") && out.contains("password=tok123"), "{out}");
        assert!(!fill("example.invalid").contains("tok123"));
        assert!(env.contains(&("GIT_AUTHOR_NAME".into(), "Test User".into())));
    }
}
