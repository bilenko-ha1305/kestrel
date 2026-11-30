//! System notifications for pull requests: a review is requested from you, or your PR gets approved.
//! Polls the active profile's GitHub / GitLab accounts in the background.

use super::*;

/// Seconds between checks (GitHub's search API allows 30 requests a minute).
const EVERY: f64 = 180.0;

pub(super) struct Alert {
    /// Identifies the event: "review <url>" or "approved <url>".
    key: String,
    title: String,
    body: String,
}

/// Profile id, current alerts, and whether every account answered.
type Polled = (String, Vec<Alert>, bool);

#[derive(Default)]
pub(super) struct Alerts {
    rx: Option<mpsc::Receiver<Polled>>,
    next: f64,
}

/// Alerts not seen before. The very first check (`seen` is None) only records what exists.
fn fresh<'a>(seen: Option<&[String]>, now: &'a [Alert]) -> Vec<&'a Alert> {
    match seen {
        None => vec![],
        Some(seen) => now.iter().filter(|a| !seen.contains(&a.key)).collect(),
    }
}

/// What to remember: the current alerts (so an event that goes away and comes back notifies again),
/// keeping the old ones too when an account failed to answer.
fn remember(seen: Option<Vec<String>>, now: &[Alert], complete: bool) -> Vec<String> {
    let mut keys: Vec<String> = now.iter().map(|a| a.key.clone()).collect();
    if !complete {
        let old: Vec<String> = seen.unwrap_or_default().into_iter().filter(|k| !keys.contains(k)).collect();
        keys.extend(old);
    }
    keys
}

fn short(repo: &str) -> &str {
    repo.split_once('/').map(|(_, r)| r).filter(|r| r.contains('/')).unwrap_or(repo)
}

impl App {
    /// Call every frame: starts a check when due and notifies about new events.
    pub(super) fn poll_alerts(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(std::time::Duration::from_secs(30)); // keep checking while idle
        if let Some(rx) = &self.alerts.rx {
            let Ok((pid, now, complete)) = rx.try_recv() else { return };
            self.alerts.rx = None;
            let Some(p) = self.store.profiles.iter_mut().find(|p| p.id == pid) else { return };
            let new = fresh(p.notified.as_deref(), &now);
            if new.len() > 3 {
                crate::platform::notify("Pull requests".into(), format!("{} new review requests and approvals", new.len()));
            } else {
                for a in new {
                    crate::platform::notify(a.title.clone(), a.body.clone());
                }
            }
            p.notified = Some(remember(p.notified.take(), &now, complete));
            return;
        }
        if self.now < self.alerts.next {
            return;
        }
        self.alerts.next = self.now + EVERY;
        let p = self.profile();
        let accounts: Vec<(api::Creds, String)> = p
            .accounts
            .iter()
            .filter(|(pr, _)| **pr != Provider::Bitbucket)
            .filter_map(|(&pr, a)| {
                let token = self.tokens.get(&pr)?.clone();
                Some((api::Creds { provider: pr, host: a.host.clone(), user: a.auth_user.clone(), token }, a.login.clone()))
            })
            .collect();
        if accounts.is_empty() {
            return;
        }
        let pid = p.id.clone();
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let (mut now, mut complete) = (vec![], true);
            for (c, login) in &accounts {
                match api::pull_requests(c, login, None) {
                    Ok((_, review)) => now.extend(review.into_iter().map(|r| Alert {
                        key: format!("review {}", r.url),
                        title: "Review requested".into(),
                        body: format!("{} · {} #{}: {}", r.author, short(&r.repo), r.number, r.title),
                    })),
                    Err(_) => complete = false,
                }
                match api::approved_prs(c) {
                    Ok(list) => now.extend(list.into_iter().map(|r| Alert {
                        key: format!("approved {}", r.url),
                        title: "Pull request approved".into(),
                        body: format!("{} #{}: {}", short(&r.repo), r.number, r.title),
                    })),
                    Err(_) => complete = false,
                }
            }
            let _ = tx.send((pid, now, complete));
            ctx.request_repaint();
        });
        self.alerts.rx = Some(rx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alert(key: &str) -> Alert {
        Alert { key: key.into(), title: String::new(), body: String::new() }
    }

    #[test]
    fn first_check_is_silent_then_only_new_events_notify() {
        let now = [alert("review a"), alert("approved b")];
        assert!(fresh(None, &now).is_empty(), "first check only records");
        let seen = remember(None, &now, true);
        let later = [alert("review a"), alert("approved b"), alert("review c")];
        let new: Vec<&str> = fresh(Some(&seen), &later).iter().map(|a| a.key.as_str()).collect();
        assert_eq!(new, ["review c"]);
    }

    #[test]
    fn failed_accounts_keep_their_old_events() {
        let seen = vec!["review a".to_string(), "review gone".to_string()];
        let now = [alert("review a")];
        assert_eq!(remember(Some(seen.clone()), &now, true), ["review a"]);
        assert_eq!(remember(Some(seen), &now, false), ["review a", "review gone"]);
    }

    #[test]
    fn short_repo_drops_the_host() {
        assert_eq!(short("github.com/acme/shop"), "acme/shop");
        assert_eq!(short("acme/shop"), "acme/shop");
    }
}
