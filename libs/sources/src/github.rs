//! Reads the user's own repos from GitHub's REST API. Every request here is a GET.

mod comments;

use crate::Source;
use anyhow::{Context, Result};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use davandi_history::db::{Db, Event, Referrer, Repo, RepoUpdate, Traffic, TrafficDay};
use serde::{Deserialize, de::DeserializeOwned};
use std::sync::Mutex;

/// How far back the first sync reads commits. Everything after that is kept for good.
const FIRST_COMMIT_DAYS: i64 = 366;
const PER_PAGE: usize = 100;
/// A stop for very large repos, so that one of them can't use up GitHub's hourly limit.
const MAX_PAGES: usize = 50;
/// Titles and commit messages are cut to this many characters.
const MAX_TITLE: usize = 200;
/// What a sync fails with once the key no longer works.
pub const KEY_REFUSED: &str = "GitHub didn't accept the key. It may have expired or been removed.";

pub struct GitHub {
    agent: ureq::Agent,
    base: String,
    key: String,
}

/// Why a request failed, in the terms the sync needs to decide what to do next.
#[derive(Debug)]
enum Fail {
    /// The whole sync has to stop: bad key, no network, or GitHub asked us to wait.
    Stop(anyhow::Error),
    /// Only this part of this repo is affected.
    Part(String),
    /// GitHub has nothing here, such as commits in an empty repo.
    Nothing,
}

type Got<T> = Result<T, Fail>;

impl From<anyhow::Error> for Fail {
    fn from(e: anyhow::Error) -> Self {
        Fail::Stop(e)
    }
}

pub struct Account {
    pub login: String,
    /// When GitHub will stop accepting the key, if it has an end date.
    pub key_expires: Option<String>,
}

impl GitHub {
    pub fn new(key: String) -> Self {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(std::time::Duration::from_secs(30)))
            // A renamed repo answers with a redirect. Keep the key on GitHub's own host.
            .redirect_auth_headers(ureq::config::RedirectAuthHeaders::SameHost)
            .user_agent(concat!("davandi/", env!("CARGO_PKG_VERSION")))
            .build()
            .new_agent();
        Self {
            agent,
            base: api_base(),
            key,
        }
    }

    pub fn account(&self) -> Result<Account> {
        #[derive(Deserialize)]
        struct User {
            login: String,
        }
        let (user, expires) = self.request::<User>("/user", ACCEPT).map_err(|f| match f {
            Fail::Stop(e) => e,
            Fail::Part(m) => anyhow::anyhow!(m),
            Fail::Nothing => anyhow::anyhow!("GitHub sent an empty answer"),
        })?;
        Ok(Account {
            login: user.login,
            key_expires: expires,
        })
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Got<T> {
        Ok(self.request(path, ACCEPT)?.0)
    }

    fn request<T: DeserializeOwned>(&self, path: &str, accept: &str) -> Got<(T, Option<String>)> {
        let mut res = self
            .agent
            .get(format!("{}{path}", self.base))
            .header("Authorization", format!("Bearer {}", self.key))
            .header("Accept", accept)
            .header("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .context("couldn't reach GitHub")?;
        let header = |name: &str| {
            res.headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        };
        let status = res.status().as_u16();
        let limited = header("retry-after").is_some()
            || header("x-ratelimit-remaining").as_deref() == Some("0");
        match status {
            200..=299 => {}
            401 => {
                return Err(Fail::Stop(anyhow::anyhow!(KEY_REFUSED)));
            }
            403 | 429 if limited => {
                return Err(Fail::Stop(anyhow::anyhow!(
                    "GitHub asked Davandi to slow down. It will try again later."
                )));
            }
            // GitHub answers 404 rather than 403 where a key may not know that something exists.
            403 | 404 => {
                return Err(Fail::Part(match header("x-accepted-github-permissions") {
                    Some(p) if status == 403 => {
                        format!("The key needs this permission: {}", permission_name(&p))
                    }
                    _ => "The key can't read this repo. Check which repos it covers.".into(),
                }));
            }
            // 409: the repo has no commits yet. 410: the feature is switched off for this repo.
            409 | 410 => return Err(Fail::Nothing),
            500..=599 => {
                return Err(Fail::Part(format!(
                    "GitHub had a problem (error {status})."
                )));
            }
            _ => return Err(Fail::Part(format!("GitHub answered with error {status}."))),
        }
        let expires = header("github-authentication-token-expiration");
        let body = res
            .body_mut()
            .with_config()
            .limit(20 * 1024 * 1024)
            .read_json()
            .context("GitHub sent an answer Davandi couldn't read")?;
        Ok((body, expires))
    }

    /// Follows pages until one comes back short, `enough` says stop, or the page cap is hit.
    /// The flag is false when the cap cut the list off.
    fn pages<T: DeserializeOwned>(
        &self,
        path: &str,
        accept: &str,
        mut enough: impl FnMut(&[T]) -> bool,
    ) -> Got<(Vec<T>, bool)> {
        let sep = if path.contains('?') { '&' } else { '?' };
        let mut all = Vec::new();
        for page in 1..=MAX_PAGES {
            let batch: Vec<T> = self
                .request(
                    &format!("{path}{sep}per_page={PER_PAGE}&page={page}"),
                    accept,
                )?
                .0;
            let last = batch.len() < PER_PAGE || enough(&batch);
            all.extend(batch);
            if last {
                return Ok((all, true));
            }
        }
        Ok((all, false))
    }

    fn list_repos(&self) -> Got<Vec<RepoUpdate>> {
        let (repos, _) = self.pages::<ApiRepo>(
            "/user/repos?affiliation=owner&sort=full_name",
            ACCEPT,
            |_| false,
        )?;
        Ok(repos
            .into_iter()
            .map(|r| RepoUpdate {
                id: r.id,
                full_name: r.full_name,
                description: r.description,
                private: r.private,
                fork: r.fork,
                archived: r.archived,
                created_at: r.created_at,
                pushed_at: r.pushed_at,
                stars: r.stargazers_count,
                forks: r.forks_count,
            })
            .collect())
    }

    fn views(&self, db: &Mutex<Db>, repo: &Repo) -> Got<()> {
        let v: ApiViews = self.get(&format!("/repos/{}/traffic/views", repo.name))?;
        save_traffic(db, repo, Traffic::Views, v.views, v.uniques)
    }

    fn clones(&self, db: &Mutex<Db>, repo: &Repo) -> Got<()> {
        let c: ApiClones = self.get(&format!("/repos/{}/traffic/clones", repo.name))?;
        save_traffic(db, repo, Traffic::Clones, c.clones, c.uniques)
    }

    fn referrers(&self, db: &Mutex<Db>, repo: &Repo) -> Got<()> {
        let list: Vec<ApiReferrer> =
            self.get(&format!("/repos/{}/traffic/popular/referrers", repo.name))?;
        let list: Vec<_> = list
            .into_iter()
            .map(|r| Referrer {
                referrer: cut(&r.referrer),
                views: r.count,
                visitors: r.uniques,
            })
            .collect();
        lock(db).save_referrers(repo.id, &today(), &list)?;
        Ok(())
    }

    fn stars(&self, db: &Mutex<Db>, repo: &Repo) -> Got<()> {
        let known = lock(db).event_times(Some(repo.id), "star", "")?.len() as i64;
        if known == repo.stars {
            return Ok(());
        }
        let (list, complete) = self.pages::<ApiStar>(
            &format!("/repos/{}/stargazers", repo.name),
            "application/vnd.github.star+json",
            |_| false,
        )?;
        let events: Vec<_> = list
            .into_iter()
            .filter_map(|s| {
                let login = s.user?.login;
                Some(Event {
                    kind: "star",
                    key: login.clone(),
                    at: s.starred_at,
                    actor: Some(login),
                    title: None,
                    state: None,
                })
            })
            .collect();
        if complete {
            lock(db).save_all_stars(repo.id, &events)?;
            Ok(())
        } else {
            // GitHub lists the oldest stars first, so past the cap the newest can't be reached.
            lock(db).save_events(repo.id, &events)?;
            Err(Fail::Part(format!(
                "Too many stars to list one by one. Totals are right, but only the first {} have dates.",
                MAX_PAGES * PER_PAGE
            )))
        }
    }

    fn forks(&self, db: &Mutex<Db>, repo: &Repo) -> Got<()> {
        let (list, _) = self.pages::<ApiFork>(
            &format!("/repos/{}/forks?sort=newest", repo.name),
            ACCEPT,
            |page| {
                page.last().is_some_and(|f| {
                    lock(db)
                        .has_event(repo.id, "fork", &f.full_name)
                        .unwrap_or(false)
                })
            },
        )?;
        let events: Vec<_> = list
            .into_iter()
            .map(|f| Event {
                kind: "fork",
                actor: f.owner.map(|o| o.login),
                key: f.full_name,
                at: f.created_at,
                title: None,
                state: None,
            })
            .collect();
        lock(db).save_events(repo.id, &events)?;
        Ok(())
    }

    fn commits(&self, db: &Mutex<Db>, repo: &Repo) -> Got<()> {
        if repo.pushed_at.is_none() || repo.commits_seen_push == repo.pushed_at {
            return Ok(());
        }
        // A push can carry commits made weeks earlier, so look back a month each time.
        let since = match repo.commits_seen_push.as_deref().and_then(parse) {
            Some(t) => t - Duration::days(30),
            None => Utc::now() - Duration::days(FIRST_COMMIT_DAYS),
        };
        // A fork also holds the original project's history, which isn't this user's work.
        let since = match parse(&repo.created_at) {
            Some(made) if repo.fork => since.max(made),
            _ => since,
        };
        let path = format!("/repos/{}/commits?since={}", repo.name, stamp(since));
        let (list, complete) = match self.pages::<ApiCommit>(&path, ACCEPT, |_| false) {
            Err(Fail::Nothing) => (Vec::new(), true),
            other => other?,
        };
        let events: Vec<_> = list
            .into_iter()
            .filter_map(|c| {
                let at = c.commit.committer.or(c.commit.author.clone())?.date;
                Some(Event {
                    kind: "commit",
                    key: c.sha,
                    at,
                    actor: c
                        .author
                        .map(|a| a.login)
                        .or(c.commit.author.map(|a| a.name)),
                    title: Some(cut(c.commit.message.lines().next().unwrap_or_default())),
                    state: None,
                })
            })
            .collect();
        let mut db = lock(db);
        db.save_events(repo.id, &events)?;
        // Only after the commits are safely in, so that a failure is tried again.
        db.set_commits_seen_push(repo.id, repo.pushed_at.as_deref())?;
        if complete {
            Ok(())
        } else {
            Err(Fail::Part(format!(
                "Only the newest {} commits were read.",
                MAX_PAGES * PER_PAGE
            )))
        }
    }

    fn issues(&self, db: &Mutex<Db>, repo: &Repo) -> Got<()> {
        let started = Utc::now();
        let mut path = format!(
            "/repos/{}/issues?state=all&sort=updated&direction=desc",
            repo.name
        );
        if let Some(last) = repo.issues_synced_at.as_deref().and_then(parse) {
            path += &format!("&since={}", stamp(last - Duration::hours(1)));
        }
        let (list, complete) = self.pages::<ApiIssue>(&path, ACCEPT, |_| false)?;
        let events: Vec<_> = list
            .into_iter()
            .filter(|i| i.pull_request.is_none())
            .map(|i| Event {
                kind: "issue",
                key: i.number.to_string(),
                at: i.created_at,
                actor: i.user.map(|u| u.login),
                title: Some(cut(&i.title)),
                state: Some(i.state),
            })
            .collect();
        let mut db = lock(db);
        db.save_events(repo.id, &events)?;
        db.set_issues_synced_at(repo.id, &stamp(started))?;
        if complete {
            Ok(())
        } else {
            Err(Fail::Part(format!(
                "Only the {} most recently updated issues were read.",
                MAX_PAGES * PER_PAGE
            )))
        }
    }

    fn releases(&self, db: &Mutex<Db>, repo: &Repo) -> Got<()> {
        let (list, _) =
            self.pages::<ApiRelease>(&format!("/repos/{}/releases", repo.name), ACCEPT, |page| {
                page.last().is_some_and(|r| {
                    lock(db)
                        .has_event(repo.id, "release", &r.tag_name)
                        .unwrap_or(false)
                })
            })?;
        let events: Vec<_> = list
            .into_iter()
            .filter_map(|r| {
                Some(Event {
                    kind: "release",
                    // Unpublished drafts have no date and aren't out yet.
                    at: r.published_at?,
                    title: Some(cut(r
                        .name
                        .as_deref()
                        .filter(|n| !n.is_empty())
                        .unwrap_or(&r.tag_name))),
                    key: r.tag_name,
                    actor: r.author.map(|a| a.login),
                    state: None,
                })
            })
            .collect();
        lock(db).save_events(repo.id, &events)?;
        Ok(())
    }
}

impl Source for GitHub {
    fn sync(&self, db: &Mutex<Db>) -> Result<()> {
        let account = self.account()?;
        {
            let db = lock(db);
            db.set_meta("github_login", Some(&account.login))?;
            db.set_meta("github_key_expires", account.key_expires.as_deref())?;
        }
        let repos = self.list_repos().map_err(|f| match f {
            Fail::Stop(e) => e,
            Fail::Part(m) => anyhow::anyhow!("couldn't list your repos: {m}"),
            Fail::Nothing => anyhow::anyhow!("GitHub sent no repo list"),
        })?;
        lock(db).save_repos(&repos, &today())?;

        type Part = fn(&GitHub, &Mutex<Db>, &Repo) -> Got<()>;
        let parts: [(&str, Part); 8] = [
            // Traffic first: it's the only part GitHub deletes.
            ("views", GitHub::views),
            ("clones", GitHub::clones),
            ("visitor sources", GitHub::referrers),
            ("stars", GitHub::stars),
            ("forks", GitHub::forks),
            ("commits", GitHub::commits),
            ("issues", GitHub::issues),
            ("releases", GitHub::releases),
        ];
        let repos = lock(db).repos()?;
        for (name, part) in parts {
            for repo in repos.iter().filter(|r| r.visible) {
                let problem = match part(self, db, repo) {
                    Ok(()) | Err(Fail::Nothing) => None,
                    Err(Fail::Part(message)) => Some(message),
                    Err(Fail::Stop(e)) => return Err(e),
                };
                lock(db).set_problem(repo.id, name, problem.as_deref())?;
            }
        }
        Ok(())
    }
}

const ACCEPT: &str = "application/vnd.github+json";

/// Tests and screenshots point a debug build at a stand-in for GitHub. A release build always
/// talks to GitHub itself, so nothing in the environment can send the key somewhere else.
pub(crate) fn api_base() -> String {
    if cfg!(debug_assertions)
        && let Ok(base) = std::env::var("DAVANDI_FAKE_GITHUB")
    {
        return base;
    }
    "https://api.github.com".into()
}

fn save_traffic(
    db: &Mutex<Db>,
    repo: &Repo,
    what: Traffic,
    days: Vec<ApiDay>,
    uniques: i64,
) -> Got<()> {
    let days: Vec<_> = days
        .into_iter()
        .filter_map(|d| {
            Some(TrafficDay {
                day: d.timestamp.get(..10)?.to_owned(),
                count: d.count,
                uniques: d.uniques,
            })
        })
        .collect();
    lock(db).save_traffic(repo.id, what, &days, uniques)?;
    Ok(())
}

/// `administration=read` becomes `Administration (read)`, as GitHub's key page words it.
fn permission_name(header: &str) -> String {
    let one = header.split([',', ';']).next().unwrap_or(header).trim();
    let (name, level) = one.split_once('=').unwrap_or((one, "read"));
    let mut name = name.replace('_', " ");
    if let Some(first) = name.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    format!("{name} ({level})")
}

fn lock(db: &Mutex<Db>) -> std::sync::MutexGuard<'_, Db> {
    davandi_history::lock(db)
}

fn cut(text: &str) -> String {
    text.chars().take(MAX_TITLE).collect()
}

fn parse(t: &str) -> Option<DateTime<Utc>> {
    t.parse().ok()
}

fn stamp(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn today() -> String {
    Utc::now().date_naive().to_string()
}

#[derive(Deserialize)]
struct ApiRepo {
    id: i64,
    full_name: String,
    description: Option<String>,
    private: bool,
    fork: bool,
    archived: bool,
    created_at: String,
    pushed_at: Option<String>,
    stargazers_count: i64,
    forks_count: i64,
}

#[derive(Deserialize)]
struct ApiDay {
    timestamp: String,
    count: i64,
    uniques: i64,
}

#[derive(Deserialize)]
struct ApiViews {
    uniques: i64,
    views: Vec<ApiDay>,
}

#[derive(Deserialize)]
struct ApiClones {
    uniques: i64,
    clones: Vec<ApiDay>,
}

#[derive(Deserialize)]
struct ApiReferrer {
    referrer: String,
    count: i64,
    uniques: i64,
}

#[derive(Deserialize)]
struct ApiUser {
    login: String,
}

#[derive(Deserialize)]
struct ApiStar {
    starred_at: String,
    /// Null once the account is deleted.
    user: Option<ApiUser>,
}

#[derive(Deserialize)]
struct ApiFork {
    full_name: String,
    created_at: String,
    owner: Option<ApiUser>,
}

#[derive(Deserialize)]
struct ApiCommit {
    sha: String,
    commit: ApiCommitBody,
    author: Option<ApiUser>,
}

#[derive(Deserialize)]
struct ApiCommitBody {
    message: String,
    author: Option<ApiPerson>,
    committer: Option<ApiPerson>,
}

#[derive(Deserialize, Clone)]
struct ApiPerson {
    name: String,
    date: String,
}

#[derive(Deserialize)]
struct ApiIssue {
    number: i64,
    title: String,
    state: String,
    created_at: String,
    user: Option<ApiUser>,
    /// Present only when the "issue" is really a pull request.
    pull_request: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    name: Option<String>,
    published_at: Option<String>,
    author: Option<ApiUser>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_permissions_as_github_does() {
        assert_eq!(
            permission_name("administration=read"),
            "Administration (read)"
        );
        assert_eq!(
            permission_name("metadata=read; contents=write"),
            "Metadata (read)"
        );
    }
}
