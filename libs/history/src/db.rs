//! Every SQL statement in Davandi lives in this module. Nothing else talks to SQLite.
//!
//! GitHub's history is never deleted: a sync only adds rows or corrects the newest ones. YouTube's
//! is kept for as long as the channel's owner lets Davandi read it.

mod performance;
mod planning;
#[cfg(test)]
mod upgrade;
pub use planning::PlanningItem;

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Applied in order. Never edit a step that has shipped; add a new one.
const MIGRATIONS: &[&str] = &[
    "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;

CREATE TABLE github_repos (
  id INTEGER PRIMARY KEY,
  full_name TEXT NOT NULL,
  description TEXT,
  private INTEGER NOT NULL,
  fork INTEGER NOT NULL,
  archived INTEGER NOT NULL,
  created_at TEXT NOT NULL,
  pushed_at TEXT,
  stars INTEGER NOT NULL,
  forks INTEGER NOT NULL,
  pinned INTEGER NOT NULL DEFAULT 0,
  visible INTEGER NOT NULL DEFAULT 1,
  -- GitHub's own unique counts for its last 14 days; daily uniques can't be added up.
  visitors_14d INTEGER,
  cloners_14d INTEGER,
  referrers_day TEXT,
  commits_seen_push TEXT,
  issues_synced_at TEXT
);

-- One row per repo and UTC day. A missing row means nobody recorded that day, not zero.
CREATE TABLE github_traffic (
  repo_id INTEGER NOT NULL REFERENCES github_repos(id),
  day TEXT NOT NULL,
  views INTEGER, view_uniques INTEGER,
  clones INTEGER, clone_uniques INTEGER,
  PRIMARY KEY (repo_id, day)
) WITHOUT ROWID;

CREATE TABLE github_totals (
  repo_id INTEGER NOT NULL REFERENCES github_repos(id),
  day TEXT NOT NULL,
  stars INTEGER NOT NULL, forks INTEGER NOT NULL,
  PRIMARY KEY (repo_id, day)
) WITHOUT ROWID;

-- GitHub's top 10 referrers over its last 14 days, as they stood on each day.
CREATE TABLE github_referrers (
  repo_id INTEGER NOT NULL REFERENCES github_repos(id),
  day TEXT NOT NULL,
  referrer TEXT NOT NULL,
  views INTEGER NOT NULL, visitors INTEGER NOT NULL,
  PRIMARY KEY (repo_id, day, referrer)
) WITHOUT ROWID;

-- kind: star, fork, commit, issue, release. key: login, fork name, sha, number, tag.
CREATE TABLE github_events (
  repo_id INTEGER NOT NULL REFERENCES github_repos(id),
  kind TEXT NOT NULL,
  key TEXT NOT NULL,
  at TEXT NOT NULL,
  actor TEXT,
  title TEXT,
  state TEXT,
  PRIMARY KEY (repo_id, kind, key)
) WITHOUT ROWID;
CREATE INDEX github_events_at ON github_events (at);

CREATE TABLE github_problems (
  repo_id INTEGER NOT NULL REFERENCES github_repos(id),
  part TEXT NOT NULL,
  message TEXT NOT NULL,
  PRIMARY KEY (repo_id, part)
) WITHOUT ROWID;
",
    "
-- Numbers as YouTube reported them. Nothing here is worked out by Davandi: YouTube's rules bar
-- new metrics made from its data. A period is a day (2026-12-25) or a month (2026-12).
CREATE TABLE youtube_periods (
  channel TEXT NOT NULL,
  period TEXT NOT NULL,
  views INTEGER NOT NULL, minutes INTEGER NOT NULL,
  likes INTEGER NOT NULL, comments INTEGER NOT NULL, shares INTEGER NOT NULL,
  subscribers_gained INTEGER NOT NULL, subscribers_lost INTEGER NOT NULL,
  PRIMARY KEY (channel, period)
) WITHOUT ROWID;

-- Replaced as a whole on every update, so titles are never older than the last one.
CREATE TABLE youtube_videos (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  published_at TEXT NOT NULL,
  privacy TEXT NOT NULL,
  views INTEGER, likes INTEGER, comments INTEGER
) WITHOUT ROWID;

-- The last 28 days. kind: video (name is its id) or source (YouTube's own word for it).
CREATE TABLE youtube_tops (
  kind TEXT NOT NULL,
  name TEXT NOT NULL,
  views INTEGER NOT NULL, minutes INTEGER NOT NULL,
  PRIMARY KEY (kind, name)
) WITHOUT ROWID;
",
    "
-- One thing to say, and below it one version for each platform and format it goes to.
CREATE TABLE posts (
  id INTEGER PRIMARY KEY,
  -- The agent that wrote it. NULL for the user.
  author TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  -- Goes up with every change, so that nobody overwrites what they haven't seen.
  revision INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE post_versions (
  id INTEGER PRIMARY KEY,
  post_id INTEGER NOT NULL REFERENCES posts(id),
  platform TEXT NOT NULL,
  format TEXT NOT NULL,
  title TEXT NOT NULL, body TEXT NOT NULL,
  -- A JSON list of texts.
  comments TEXT NOT NULL,
  repo TEXT NOT NULL, tag TEXT NOT NULL,
  -- A file name in the media folder.
  media TEXT,
  -- draft, waiting, scheduled, sending, sent, partly, missed or failed.
  status TEXT NOT NULL DEFAULT 'draft',
  due_at TEXT,
  -- The user said yes to it, by scheduling it or by approving it.
  approved INTEGER NOT NULL DEFAULT 0,
  problem TEXT,
  url TEXT,
  sent_at TEXT,
  -- Whether a notification already told of its status.
  told INTEGER NOT NULL DEFAULT 0,
  UNIQUE (post_id, platform, format)
);
CREATE INDEX post_versions_due ON post_versions (status, due_at);
",
    "
-- The short name that a post's files share.
ALTER TABLE posts ADD COLUMN name TEXT;

-- Where the yes was given (Davandi, Claude, Codex), when, and in an agent's chat the words that the
-- agent passed on.
ALTER TABLE post_versions ADD COLUMN approved_in TEXT;
ALTER TABLE post_versions ADD COLUMN approved_at TEXT;
ALTER TABLE post_versions ADD COLUMN approved_words TEXT;
UPDATE post_versions SET approved_in = 'Davandi' WHERE approved = 1;
-- From here on nothing goes out without a yes.
UPDATE post_versions SET status = 'waiting', told = 0 WHERE status = 'scheduled' AND approved = 0;

-- Its file in the posts folder. NULL before it has one, '' once the user deleted it. The two
-- `seen` columns hold what the file and the row said when they last agreed.
ALTER TABLE post_versions ADD COLUMN file_id TEXT;
ALTER TABLE post_versions ADD COLUMN file TEXT;
ALTER TABLE post_versions ADD COLUMN file_seen TEXT;
ALTER TABLE post_versions ADD COLUMN row_seen TEXT;
-- The picture's name in the folder, if it came from there.
ALTER TABLE post_versions ADD COLUMN media_from TEXT;
CREATE UNIQUE INDEX post_versions_file_id ON post_versions (file_id);

-- Files whose post was deleted, so that they aren't taken for new ones.
CREATE TABLE deleted_post_files (file_id TEXT PRIMARY KEY, file_seen TEXT) WITHOUT ROWID;
",
    "
-- Never infer the recipient of an older approval from today's login.
ALTER TABLE post_versions ADD COLUMN approved_account TEXT;
UPDATE post_versions SET status = 'waiting', approved = 0, told = 0,
  approved_in = NULL, approved_at = NULL, approved_words = NULL
  WHERE status = 'scheduled' AND sent_at IS NULL;
UPDATE post_versions SET status = 'partly', told = 0,
  problem = 'The post is out. Check its comments before continuing.'
  WHERE status IN ('failed', 'sending', 'scheduled') AND sent_at IS NOT NULL;
",
    "
-- Keep the selected destination even before review or while disconnected.
ALTER TABLE post_versions ADD COLUMN account TEXT NOT NULL DEFAULT '';
UPDATE post_versions SET account = approved_account WHERE approved_account IS NOT NULL;
",
    "
ALTER TABLE post_versions ADD COLUMN topic TEXT NOT NULL DEFAULT '';
ALTER TABLE post_versions ADD COLUMN image_url TEXT NOT NULL DEFAULT '';
ALTER TABLE post_versions ADD COLUMN remote_id TEXT;
ALTER TABLE post_versions ADD COLUMN insights TEXT;
-- Keep only the time and opaque account key for capacity, even if the local post is removed.
CREATE TABLE posting_actions (account TEXT NOT NULL, at INTEGER NOT NULL);
CREATE INDEX posting_actions_lookup ON posting_actions(account,at);
INSERT INTO posting_actions SELECT account,unixepoch(coalesce(sent_at,due_at)) FROM post_versions
    WHERE account<>'' AND status IN ('sent','partly','sending','failed') AND unixepoch(coalesce(sent_at,due_at)) IS NOT NULL;
CREATE TABLE social_requests (
    id TEXT PRIMARY KEY, body TEXT, created INTEGER NOT NULL, answer TEXT
);
CREATE TABLE interactions (
    version INTEGER NOT NULL REFERENCES post_versions(id) ON DELETE CASCADE,
    target TEXT NOT NULL, action TEXT NOT NULL, state TEXT NOT NULL,
    at TEXT NOT NULL, agent TEXT, approval TEXT,
    PRIMARY KEY (version, target, action)
);
",
    "
-- What only some platforms take, such as more pictures, as one JSON object.
ALTER TABLE post_versions ADD COLUMN extra TEXT NOT NULL DEFAULT '{}';
",
    "
-- How the picture in the folder stood when it was taken, so that another one with its name counts.
ALTER TABLE post_versions ADD COLUMN media_seen TEXT;
",
];

pub struct Db {
    conn: Connection,
    youtube_session: YouTubeSession,
}

/// In-flight requests only live for this process. Check their connection while
/// holding the same lock that protects the write, including after a reconnect.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct YouTubeSession(u64);

impl YouTubeSession {
    pub fn writer(self, db: &std::sync::Mutex<Db>) -> Result<std::sync::MutexGuard<'_, Db>> {
        let db = crate::lock(db);
        anyhow::ensure!(db.youtube_session == self, "YouTube connection changed.");
        Ok(db)
    }
}

pub struct RepoUpdate {
    pub id: i64,
    pub full_name: String,
    pub description: Option<String>,
    pub private: bool,
    pub fork: bool,
    pub archived: bool,
    pub created_at: String,
    pub pushed_at: Option<String>,
    pub stars: i64,
    pub forks: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Repo {
    #[serde(skip)]
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub private: bool,
    pub fork: bool,
    pub archived: bool,
    pub created_at: String,
    pub pushed_at: Option<String>,
    pub stars: i64,
    pub forks: i64,
    pub pinned: bool,
    /// False once the key can no longer see the repo. Its history stays.
    pub visible: bool,
    pub visitors_14d: Option<i64>,
    pub cloners_14d: Option<i64>,
    #[serde(skip)]
    pub commits_seen_push: Option<String>,
    #[serde(skip)]
    pub issues_synced_at: Option<String>,
}

pub struct Event {
    pub kind: &'static str,
    pub key: String,
    pub at: String,
    pub actor: Option<String>,
    pub title: Option<String>,
    pub state: Option<String>,
}

/// An event as the notifications need it.
pub struct FreshEvent {
    pub repo_id: i64,
    pub repo: String,
    pub key: String,
    pub actor: Option<String>,
    pub title: Option<String>,
}

#[derive(Clone, Copy)]
pub enum Traffic {
    Views,
    Clones,
}

pub struct TrafficDay {
    pub day: String,
    pub count: i64,
    pub uniques: i64,
}

#[derive(Debug, Serialize)]
pub struct DailyTraffic {
    pub day: String,
    pub views: Option<i64>,
    pub clones: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Referrer {
    pub referrer: String,
    pub views: i64,
    pub visitors: i64,
}

#[derive(Debug, Serialize)]
pub struct Activity {
    pub repo: String,
    pub kind: String,
    pub at: String,
    /// More than 1 only for commits, which are grouped by repo and day.
    pub count: i64,
    pub key: String,
    pub actor: Option<String>,
    pub title: Option<String>,
    pub state: Option<String>,
    /// Set only on the last row of a page with more activity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct ActivityCursor {
    at: String,
    repo_id: i64,
    kind: String,
    group_key: String,
}

#[derive(Debug, Serialize)]
pub struct Problem {
    pub repo: String,
    pub part: String,
    pub message: String,
}

#[derive(Default)]
pub struct ActivityFilter<'a> {
    pub repo_id: Option<i64>,
    pub kind: Option<&'a str>,
    pub since: Option<&'a str>,
    pub before: Option<&'a str>,
    /// Minutes east of UTC, so that a "day" of commits is the reader's own day.
    pub utc_offset_min: i32,
    pub limit: u32,
}

const REPO_COLS: &str = "id, full_name, description, private, fork, archived, created_at, \
    pushed_at, stars, forks, pinned, visible, visitors_14d, cloners_14d, commits_seen_push, \
    issues_synced_at";

fn repo_from(r: &Row) -> rusqlite::Result<Repo> {
    Ok(Repo {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        private: r.get(3)?,
        fork: r.get(4)?,
        archived: r.get(5)?,
        created_at: r.get(6)?,
        pushed_at: r.get(7)?,
        stars: r.get(8)?,
        forks: r.get(9)?,
        pinned: r.get(10)?,
        visible: r.get(11)?,
        visitors_14d: r.get(12)?,
        cloners_14d: r.get(13)?,
        commits_seen_push: r.get(14)?,
        issues_synced_at: r.get(15)?,
    })
}

/// Where the database lives, unless `DAVANDI_DATA_DIR` says otherwise.
pub fn default_path() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("DAVANDI_DATA_DIR") {
        return Ok(PathBuf::from(dir).join("davandi.db"));
    }
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
    let dir = if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Davandi")
    } else {
        home.join(".local/share/davandi")
    };
    Ok(dir.join("davandi.db"))
}

/// What YouTube reports for a day, a month or any other stretch of days.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ChannelNumbers {
    pub views: i64,
    pub minutes_watched: i64,
    pub likes: i64,
    pub comments: i64,
    pub shares: i64,
    pub subscribers_gained: i64,
    pub subscribers_lost: i64,
}

#[derive(Debug, Serialize)]
pub struct Period {
    /// A day as YYYY-MM-DD or a month as YYYY-MM, on YouTube's clock (Pacific time).
    pub period: String,
    #[serde(flatten)]
    pub numbers: ChannelNumbers,
}

#[derive(Debug, Clone, Serialize)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub published_at: String,
    /// public, unlisted or private
    pub privacy: String,
    pub views: Option<i64>,
    /// None when the count is hidden or comments are off.
    pub likes: Option<i64>,
    pub comments: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Top {
    pub name: String,
    pub title: Option<String>,
    pub views: i64,
    pub minutes_watched: i64,
}

/// What goes to one platform in one format, as someone wrote it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub platform: String,
    #[serde(default)]
    pub account: String,
    pub format: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub comments: Vec<String>,
    #[serde(default)]
    pub repo: String,
    #[serde(default)]
    pub tag: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub topic: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub image_url: String,
    #[serde(default)]
    pub media: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

/// What only some platforms take. It shares one column, so the next such thing needs no new one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extra {
    /// What the first picture shows, for people who can't see it
    #[serde(skip_serializing_if = "String::is_empty")]
    pub alt: String,
    /// The pictures after the first one, in order
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more_pictures: Vec<Picture>,
    /// The still picture that stands for a video
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    /// Who can see it: public, unlisted or private. Empty until someone chose.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub visibility: String,
    /// Whether a video is made for children. Missing until someone said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made_for_kids: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub media: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub alt: String,
}

impl Draft {
    /// Its pictures in order, or its one video, each with what it shows.
    pub fn attached(&self) -> impl Iterator<Item = (&str, &str)> {
        let first = self.media.iter().map(|m| (&**m, &*self.extra.alt));
        let more = self.extra.more_pictures.iter();
        first.chain(more.map(|p| (&*p.media, &*p.alt)))
    }

    /// Every file it needs, the cover last.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        let cover = self.extra.cover.as_deref();
        self.attached().map(|(file, _)| file).chain(cover)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    /// An agent planned it, and the user hasn't said yes yet.
    Waiting,
    Scheduled,
    Sending,
    Sent,
    /// The post is out, and something that belongs to it isn't, such as a comment.
    Partly,
    /// Its time passed and nothing went out.
    Missed,
    /// The platform refused it.
    Failed,
}

impl Status {
    const ALL: [(Status, &'static str); 8] = [
        (Status::Draft, "draft"),
        (Status::Waiting, "waiting"),
        (Status::Scheduled, "scheduled"),
        (Status::Sending, "sending"),
        (Status::Sent, "sent"),
        (Status::Partly, "partly"),
        (Status::Missed, "missed"),
        (Status::Failed, "failed"),
    ];

    fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(s, _)| *s == self)
            .map_or("", |(_, n)| n)
    }

    fn from_name(name: &str) -> Self {
        Self::ALL
            .iter()
            .find(|(_, n)| *n == name)
            .map_or(Status::Failed, |(s, _)| *s)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Version {
    pub id: i64,
    #[serde(flatten)]
    pub draft: Draft,
    pub status: Status,
    /// None on a waiting one that goes out as soon as the user says yes.
    pub due_at: Option<String>,
    pub approved: bool,
    pub approved_in: Option<String>,
    pub approved_at: Option<String>,
    pub approved_words: Option<String>,
    #[serde(skip)]
    pub approved_account: Option<String>,
    #[serde(skip)]
    pub remote_id: Option<String>,
    pub social_ready: bool,
    pub problem: Option<String>,
    pub url: Option<String>,
    pub sent_at: Option<String>,
    /// Its place in the posts folder
    pub file: Option<String>,
}

/// A yes from the user.
#[derive(Debug, Clone, Copy)]
pub struct Yes<'a> {
    /// `Davandi`, or the agent whose chat it was given in
    pub place: &'a str,
    pub at: &'a str,
    /// What the user said there, as the agent passed it on
    pub words: Option<&'a str>,
    pub account: &'a str,
}

/// How a version and its file stood when they last agreed.
#[derive(Debug, Clone, Default)]
pub struct FileState {
    pub file_id: Option<String>,
    pub file: Option<String>,
    pub file_seen: Option<String>,
    pub row_seen: Option<String>,
    pub media_from: Option<String>,
    pub media_seen: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Post {
    pub id: i64,
    /// The agent that wrote it, or None for the user.
    pub author: Option<String>,
    #[serde(skip)]
    pub name: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub revision: i64,
    pub versions: Vec<Version>,
}

impl Post {
    pub fn version(&self, platform: &str, format: &str) -> Option<&Version> {
        self.versions
            .iter()
            .find(|v| v.draft.platform == platform && v.draft.format == format)
    }
}

const VERSION_COLS: &str = "id, post_id, platform, format, title, body, comments, repo, tag, media, \
    status, due_at, approved, problem, url, sent_at, approved_in, approved_at, approved_words, \
    nullif(file, ''), approved_account, account, topic, image_url, remote_id, extra";

fn version_from(r: &Row) -> rusqlite::Result<(i64, Version)> {
    let platform: String = r.get(2)?;
    let account: String = r.get(21)?;
    let approved_account: Option<String> = r.get(20)?;
    let remote_id: Option<String> = r.get(24)?;
    let social_ready = matches!(platform.as_str(), "threads" | "linkedin" | "bluesky" | "x")
        && remote_id.as_deref().is_some_and(|id| !id.is_empty())
        && !account.is_empty()
        && approved_account.as_ref() == Some(&account);
    Ok((
        r.get(1)?,
        Version {
            id: r.get(0)?,
            draft: Draft {
                platform,
                account,
                topic: r.get(22)?,
                image_url: r.get(23)?,
                format: r.get(3)?,
                title: r.get(4)?,
                text: r.get(5)?,
                comments: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or_default(),
                repo: r.get(7)?,
                tag: r.get(8)?,
                media: r.get(9)?,
                extra: serde_json::from_str(&r.get::<_, String>(25)?).unwrap_or_default(),
            },
            status: Status::from_name(&r.get::<_, String>(10)?),
            due_at: r.get(11)?,
            approved: r.get(12)?,
            problem: r.get(13)?,
            url: r.get(14)?,
            sent_at: r.get(15)?,
            approved_in: r.get(16)?,
            approved_at: r.get(17)?,
            approved_words: r.get(18)?,
            file: r.get(19)?,
            approved_account,
            remote_id,
            social_ready,
        },
    ))
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            create_private_dir(dir)?;
        }
        let conn =
            Connection::open(path).with_context(|| format!("can't open {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::ready(conn)
    }

    /// Used by the MCP connection. SQLite itself refuses any write on this handle.
    pub fn open_read_only(path: &Path) -> Result<Self> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .context("Davandi has no saved data yet. Start Davandi and add a GitHub key first.")?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "query_only", true)?;
        Ok(Self {
            conn,
            youtube_session: YouTubeSession::default(),
        })
    }

    /// Only the dashboard sets up or updates the data. Anything else that did would leave a Davandi
    /// from before the update, which may still run, with posts that it can't read whole.
    pub fn check_current(&self) -> Result<()> {
        let version = version(&self.conn)?;
        anyhow::ensure!(version <= MIGRATIONS.len(), NEWER);
        anyhow::ensure!(
            version == MIGRATIONS.len(),
            "Davandi was updated and has to start again. Ask the user to quit davandi in Activity Monitor or to restart the Mac, and then to open Davandi once."
        );
        Ok(())
    }

    /// For tests, here and in the crates that use this one.
    #[doc(hidden)]
    pub fn in_memory() -> Self {
        Self::ready(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn ready(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        let done = version(&conn)?;
        anyhow::ensure!(done <= MIGRATIONS.len(), NEWER);
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(done) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", i as i64 + 1)?;
            tx.commit()?;
        }
        Ok(Self {
            conn,
            youtube_session: YouTubeSession::default(),
        })
    }

    // ---- meta ----

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_meta(&self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(v) => self.conn.execute(
                "INSERT INTO meta VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2",
                params![key, v],
            )?,
            None => self
                .conn
                .execute("DELETE FROM meta WHERE key = ?1", [key])?,
        };
        Ok(())
    }

    // ---- writing, used only by the GitHub source ----

    /// Saves the full list of repos the key can see, and today's star and fork totals.
    pub fn save_repos(&mut self, repos: &[RepoUpdate], today: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        let first_time: bool =
            tx.query_row("SELECT NOT EXISTS (SELECT 1 FROM github_repos)", [], |r| {
                r.get(0)
            })?;
        tx.execute("UPDATE github_repos SET visible = 0", [])?;
        for r in repos {
            tx.execute(
                "INSERT INTO github_repos (id, full_name, description, private, fork, archived,
                   created_at, pushed_at, stars, forks)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT (id) DO UPDATE SET full_name = ?2, description = ?3, private = ?4,
                   fork = ?5, archived = ?6, pushed_at = ?8, stars = ?9, forks = ?10, visible = 1",
                params![
                    r.id,
                    r.full_name,
                    r.description,
                    r.private,
                    r.fork,
                    r.archived,
                    r.created_at,
                    r.pushed_at,
                    r.stars,
                    r.forks
                ],
            )?;
            tx.execute(
                "INSERT INTO github_totals VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT DO UPDATE SET stars = ?3, forks = ?4",
                params![r.id, today, r.stars, r.forks],
            )?;
        }
        if first_time {
            // A starting point for the sidebar, so it isn't empty. Pins are the user's after this.
            tx.execute(
                "UPDATE github_repos SET pinned = 1 WHERE id IN (
                   SELECT id FROM github_repos WHERE NOT archived AND NOT fork
                   ORDER BY stars DESC, pushed_at DESC LIMIT 3)",
                [],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// GitHub's counts for a day only grow, so the larger number is always the later one.
    pub fn save_traffic(
        &mut self,
        repo_id: i64,
        what: Traffic,
        days: &[TrafficDay],
        uniques_14d: i64,
    ) -> Result<()> {
        let (count, uniq, total) = match what {
            Traffic::Views => ("views", "view_uniques", "visitors_14d"),
            Traffic::Clones => ("clones", "clone_uniques", "cloners_14d"),
        };
        let tx = self.conn.transaction()?;
        for d in days {
            tx.execute(
                &format!(
                    "INSERT INTO github_traffic (repo_id, day, {count}, {uniq})
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT DO UPDATE SET {count} = max(coalesce({count}, 0), ?3),
                       {uniq} = max(coalesce({uniq}, 0), ?4)"
                ),
                params![repo_id, d.day, d.count, d.uniques],
            )?;
        }
        tx.execute(
            &format!("UPDATE github_repos SET {total} = ?2 WHERE id = ?1"),
            params![repo_id, uniques_14d],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn save_referrers(&mut self, repo_id: i64, day: &str, list: &[Referrer]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM github_referrers WHERE repo_id = ?1 AND day = ?2",
            params![repo_id, day],
        )?;
        for r in list {
            tx.execute(
                "INSERT OR REPLACE INTO github_referrers VALUES (?1, ?2, ?3, ?4, ?5)",
                params![repo_id, day, r.referrer, r.views, r.visitors],
            )?;
        }
        tx.execute(
            "UPDATE github_repos SET referrers_day = ?2 WHERE id = ?1",
            params![repo_id, day],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn save_events(&mut self, repo_id: i64, events: &[Event]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for e in events {
            tx.execute(
                "INSERT INTO github_events VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT DO UPDATE SET at = ?4, actor = ?5, title = ?6, state = ?7",
                params![repo_id, e.kind, e.key, e.at, e.actor, e.title, e.state],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Saves a complete star list. Stars that are gone stay as rows but stop counting.
    pub fn save_all_stars(&mut self, repo_id: i64, events: &[Event]) -> Result<()> {
        self.conn.execute(
            "UPDATE github_events SET state = 'removed' WHERE repo_id = ?1 AND kind = 'star'",
            [repo_id],
        )?;
        self.save_events(repo_id, events)
    }

    pub fn has_event(&self, repo_id: i64, kind: &str, key: &str) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM github_events WHERE repo_id = ?1 AND kind = ?2 AND key = ?3)",
            params![repo_id, kind, key],
            |r| r.get(0),
        )?)
    }

    pub fn set_commits_seen_push(&self, repo_id: i64, pushed_at: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE github_repos SET commits_seen_push = ?2 WHERE id = ?1",
            params![repo_id, pushed_at],
        )?;
        Ok(())
    }

    pub fn set_issues_synced_at(&self, repo_id: i64, at: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE github_repos SET issues_synced_at = ?2 WHERE id = ?1",
            params![repo_id, at],
        )?;
        Ok(())
    }

    pub fn set_problem(&self, repo_id: i64, part: &str, message: Option<&str>) -> Result<()> {
        match message {
            Some(m) => self.conn.execute(
                "INSERT INTO github_problems VALUES (?1, ?2, ?3)
                 ON CONFLICT DO UPDATE SET message = ?3",
                params![repo_id, part, m],
            )?,
            None => self.conn.execute(
                "DELETE FROM github_problems WHERE repo_id = ?1 AND part = ?2",
                params![repo_id, part],
            )?,
        };
        Ok(())
    }

    // ---- the one setting the user changes ----

    pub fn set_pinned(&self, name: &str, pinned: bool) -> Result<bool> {
        Ok(self.conn.execute(
            "UPDATE github_repos SET pinned = ?2 WHERE full_name = ?1",
            params![name, pinned],
        )? > 0)
    }

    // ---- reading ----

    pub fn repos(&self) -> Result<Vec<Repo>> {
        let mut q = self.conn.prepare(&format!(
            "SELECT {REPO_COLS} FROM github_repos ORDER BY visible DESC, stars DESC, full_name"
        ))?;
        Ok(q.query_map([], repo_from)?.collect::<Result<_, _>>()?)
    }

    /// Finds a repo by `owner/name`, or by its short name if only one matches.
    pub fn repo(&self, name: &str) -> Result<Option<Repo>> {
        let mut found = self.repos()?;
        if let Some(i) = found.iter().position(|r| r.name.eq_ignore_ascii_case(name)) {
            return Ok(Some(found.swap_remove(i)));
        }
        found.retain(|r| {
            r.name
                .rsplit('/')
                .next()
                .is_some_and(|short| short.eq_ignore_ascii_case(name))
        });
        Ok(if found.len() == 1 { found.pop() } else { None })
    }

    /// The first day with any saved views or clones.
    pub fn first_traffic_day(&self) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT min(day) FROM github_traffic", [], |r| r.get(0))?)
    }

    /// Days with a recorded number, oldest first, summed over all visible repos or one repo.
    pub fn daily_traffic(
        &self,
        repo: Option<i64>,
        from: &str,
        to: &str,
    ) -> Result<Vec<DailyTraffic>> {
        let mut q = self.conn.prepare(
            "SELECT t.day, sum(t.views), sum(t.clones)
             FROM github_traffic t JOIN github_repos r ON r.id = t.repo_id
             WHERE t.day BETWEEN ?2 AND ?3 AND (t.repo_id = ?1 OR (?1 IS NULL AND r.visible))
             GROUP BY t.day ORDER BY t.day",
        )?;
        let rows = q.query_map(params![repo, from, to], |r| {
            Ok(DailyTraffic {
                day: r.get(0)?,
                views: r.get(1)?,
                clones: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Newest saved referrer list for one repo, or added up over all visible repos.
    pub fn referrers(&self, repo: Option<i64>) -> Result<Vec<Referrer>> {
        let mut q = self.conn.prepare(
            "SELECT f.referrer, sum(f.views) AS v, sum(f.visitors)
             FROM github_referrers f
             JOIN github_repos r ON r.id = f.repo_id AND r.referrers_day = f.day
             WHERE f.repo_id = ?1 OR (?1 IS NULL AND r.visible)
             GROUP BY f.referrer ORDER BY v DESC, f.referrer LIMIT 10",
        )?;
        let rows = q.query_map(params![repo], |r| {
            Ok(Referrer {
                referrer: r.get(0)?,
                views: r.get(1)?,
                visitors: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Timestamps of one kind of event since `from`, oldest first.
    pub fn event_times(&self, repo: Option<i64>, kind: &str, from: &str) -> Result<Vec<String>> {
        let mut q = self.conn.prepare(
            "SELECT e.at FROM github_events e JOIN github_repos r ON r.id = e.repo_id
             WHERE e.kind = ?2 AND e.at >= ?3 AND coalesce(e.state, '') <> 'removed'
               AND (e.repo_id = ?1 OR (?1 IS NULL AND r.visible))
             ORDER BY e.at",
        )?;
        let rows = q.query_map(params![repo, kind, from], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Events of one kind at or after a moment, oldest first, in repos the key can still see.
    pub fn events_since(&self, kind: &str, from: &str) -> Result<Vec<FreshEvent>> {
        let mut q = self.conn.prepare(
            "SELECT e.repo_id, r.full_name, e.key, e.actor, e.title
             FROM github_events e JOIN github_repos r ON r.id = e.repo_id
             WHERE e.kind = ?1 AND e.at >= ?2 AND r.visible ORDER BY e.at, e.key",
        )?;
        let rows = q.query_map(params![kind, from], |r| {
            Ok(FreshEvent {
                repo_id: r.get(0)?,
                repo: r.get(1)?,
                key: r.get(2)?,
                actor: r.get(3)?,
                title: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn open_issues(&self, repo_id: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM github_events WHERE repo_id = ?1 AND kind = 'issue' AND state = 'open'",
            [repo_id],
            |r| r.get(0),
        )?)
    }

    pub fn activity(&self, f: &ActivityFilter) -> Result<Vec<Activity>> {
        self.activity_rows(f, None, false)
    }

    pub fn activity_page(
        &self,
        f: &ActivityFilter,
        cursor: Option<&ActivityCursor>,
    ) -> Result<Vec<Activity>> {
        self.activity_rows(f, cursor, true)
    }

    fn activity_rows(
        &self,
        f: &ActivityFilter,
        cursor: Option<&ActivityCursor>,
        paged: bool,
    ) -> Result<Vec<Activity>> {
        // Page whole groups, using the same tuple in HAVING and ORDER BY. Only
        // look up commit details for this page, breaking ties by the commit key.
        let mut q = self.conn.prepare(
            "WITH page AS (
                SELECT e.repo_id, e.kind, max(e.at) AS latest, count(*) AS total,
                       CASE e.kind WHEN 'commit' THEN date(e.at, ?5 || ' minutes') ELSE e.key END AS group_key
                FROM github_events e JOIN github_repos r ON r.id = e.repo_id
                WHERE coalesce(e.state, '') <> 'removed' AND r.visible
                  AND (?1 IS NULL OR e.repo_id = ?1) AND (?2 IS NULL OR e.kind = ?2)
                  AND (?3 IS NULL OR e.at >= ?3)
                GROUP BY e.repo_id, e.kind, group_key
                HAVING (?4 IS NULL OR latest < ?4)
                   AND (?7 IS NULL OR (latest, e.repo_id, e.kind, group_key) < (?7, ?8, ?9, ?10))
                ORDER BY latest DESC, e.repo_id DESC, e.kind DESC, group_key DESC LIMIT ?6
             )
             SELECT r.full_name, p.kind, p.latest, p.total, e.key, e.actor, e.title, e.state,
                    p.repo_id, p.group_key
             FROM page p JOIN github_repos r ON r.id = p.repo_id
             JOIN github_events e ON e.repo_id = p.repo_id AND e.kind = p.kind
               AND e.key = CASE p.kind WHEN 'commit' THEN (
                   SELECT max(key) FROM github_events
                   WHERE repo_id = p.repo_id AND kind = 'commit' AND at = p.latest
                     AND coalesce(state, '') <> 'removed'
               ) ELSE p.group_key END
             ORDER BY p.latest DESC, p.repo_id DESC, p.kind DESC, p.group_key DESC",
        )?;
        let mut rows = q.query(params![
            f.repo_id,
            f.kind,
            f.since,
            f.before,
            f.utc_offset_min,
            i64::from(f.limit) + i64::from(paged && f.limit > 0),
            cursor.map(|c| &c.at),
            cursor.map(|c| c.repo_id),
            cursor.map(|c| &c.kind),
            cursor.map(|c| &c.group_key),
        ])?;
        let mut list = Vec::new();
        while let Some(r) = rows.next()? {
            let mut item = Activity {
                repo: r.get(0)?,
                kind: r.get(1)?,
                at: r.get(2)?,
                count: r.get(3)?,
                key: r.get(4)?,
                actor: r.get(5)?,
                title: r.get(6)?,
                state: r.get(7)?,
                next_cursor: None,
            };
            if paged && list.len() + 1 == f.limit as usize {
                let boundary = ActivityCursor {
                    at: item.at.clone(),
                    repo_id: r.get(8)?,
                    kind: item.kind.clone(),
                    group_key: r.get(9)?,
                };
                if rows.next()?.is_some() {
                    item.next_cursor = Some(serde_json::to_string(&boundary)?);
                }
            }
            list.push(item);
        }
        Ok(list)
    }

    pub fn problems(&self) -> Result<Vec<Problem>> {
        let mut q = self.conn.prepare(
            "SELECT r.full_name, p.part, p.message FROM github_problems p
             JOIN github_repos r ON r.id = p.repo_id WHERE r.visible ORDER BY 1, 2",
        )?;
        let rows = q.query_map([], |r| {
            Ok(Problem {
                repo: r.get(0)?,
                part: r.get(1)?,
                message: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // ---- YouTube ----

    pub fn save_periods(&mut self, channel: &str, list: &[Period]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for p in list {
            let n = p.numbers;
            tx.execute(
                "INSERT OR REPLACE INTO youtube_periods VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    channel,
                    p.period,
                    n.views,
                    n.minutes_watched,
                    n.likes,
                    n.comments,
                    n.shares,
                    n.subscribers_gained,
                    n.subscribers_lost
                ],
            )?;
        }
        Ok(tx.commit()?)
    }

    /// Days or months from a given one on, oldest first.
    pub fn periods(&self, channel: &str, months: bool, from: &str) -> Result<Vec<Period>> {
        let mut q = self.conn.prepare(
            "SELECT period, views, minutes, likes, comments, shares, subscribers_gained,
                    subscribers_lost
             FROM youtube_periods
             WHERE channel = ?1 AND length(period) = ?2 AND period >= ?3 ORDER BY period",
        )?;
        let rows = q.query_map(params![channel, if months { 7 } else { 10 }, from], |r| {
            Ok(Period {
                period: r.get(0)?,
                numbers: ChannelNumbers {
                    views: r.get(1)?,
                    minutes_watched: r.get(2)?,
                    likes: r.get(3)?,
                    comments: r.get(4)?,
                    shares: r.get(5)?,
                    subscribers_gained: r.get(6)?,
                    subscribers_lost: r.get(7)?,
                },
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn save_videos(&mut self, list: &[Video]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM youtube_videos", [])?;
        for v in list {
            tx.execute(
                "INSERT OR REPLACE INTO youtube_videos VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    v.id,
                    v.title,
                    v.published_at,
                    v.privacy,
                    v.views,
                    v.likes,
                    v.comments
                ],
            )?;
        }
        Ok(tx.commit()?)
    }

    /// Newest first.
    pub fn videos(&self, limit: u32) -> Result<Vec<Video>> {
        let mut q = self.conn.prepare(
            "SELECT id, title, published_at, privacy, views, likes, comments
             FROM youtube_videos ORDER BY published_at DESC, id LIMIT ?1",
        )?;
        let rows = q.query_map([limit], |r| {
            Ok(Video {
                id: r.get(0)?,
                title: r.get(1)?,
                published_at: r.get(2)?,
                privacy: r.get(3)?,
                views: r.get(4)?,
                likes: r.get(5)?,
                comments: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn save_tops(&mut self, kind: &str, list: &[Top]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM youtube_tops WHERE kind = ?1", [kind])?;
        for t in list {
            tx.execute(
                "INSERT OR REPLACE INTO youtube_tops VALUES (?1, ?2, ?3, ?4)",
                params![kind, t.name, t.views, t.minutes_watched],
            )?;
        }
        Ok(tx.commit()?)
    }

    pub fn tops(&self, kind: &str) -> Result<Vec<Top>> {
        let mut q = self.conn.prepare(
            "SELECT t.name, v.title, t.views, t.minutes
             FROM youtube_tops t LEFT JOIN youtube_videos v ON t.kind = 'video' AND v.id = t.name
             WHERE t.kind = ?1 ORDER BY t.views DESC, t.name",
        )?;
        let rows = q.query_map([kind], |r| {
            Ok(Top {
                name: r.get(0)?,
                title: r.get(1)?,
                views: r.get(2)?,
                minutes_watched: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn youtube_session(&self) -> YouTubeSession {
        self.youtube_session
    }

    pub fn invalidate_youtube_session(&mut self) {
        self.youtube_session.0 = self.youtube_session.0.wrapping_add(1);
    }

    /// Everything that came from YouTube. Its rules ask for this once access is taken back.
    pub fn delete_youtube(&mut self) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute_batch(
            "DELETE FROM youtube_periods; DELETE FROM youtube_videos; DELETE FROM youtube_tops;
             DELETE FROM meta WHERE key LIKE 'youtube_%';",
        )?;
        tx.commit()?;
        // Rewrites the file, so the deleted rows aren't left behind in it.
        Ok(self.conn.execute_batch("VACUUM")?)
    }

    /// Names and titles, which may be kept for 30 days without being read again. The numbers stay.
    pub fn delete_youtube_titles(&mut self) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute_batch(
            "DELETE FROM youtube_videos; DELETE FROM meta WHERE key = 'youtube_channel';",
        )?;
        Ok(tx.commit()?)
    }
}

/// What the user and their agents write, and what became of it.
impl Db {
    /// Keep profile grants and the rows they govern in one SQLite snapshot.
    /// Deferred transactions also work on the read-only MCP connection.
    pub fn read_snapshot<T>(&self, read: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        let snapshot = self.conn.unchecked_transaction()?;
        let result = read(self)?;
        snapshot.commit()?;
        Ok(result)
    }

    /// Runs several changes as one. The dashboard and the agents' connection are two programs on
    /// one file, so this also keeps the other one from writing in between.
    ///
    /// Inside another one it's a part of that one, which can go on after this part failed.
    pub fn all_or_nothing<T>(&self, f: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        let (begin, commit, back) = if self.conn.is_autocommit() {
            ("BEGIN IMMEDIATE", "COMMIT", "ROLLBACK")
        } else {
            (
                "SAVEPOINT part",
                "RELEASE part",
                "ROLLBACK TO part; RELEASE part",
            )
        };
        self.conn.execute_batch(begin)?;
        let done = f(self).and_then(|v| Ok(self.conn.execute_batch(commit).map(|()| v)?));
        if done.is_err() {
            let _ = self.conn.execute_batch(back);
        }
        done
    }

    /// Newest change first.
    pub fn posts(&self, limit: u32) -> Result<Vec<Post>> {
        self.read_posts(
            "ORDER BY updated_at DESC, id DESC LIMIT ?1",
            i64::from(limit),
        )
    }

    /// Search past the dashboard's recent window, keeping only matching versions.
    pub fn matching_posts(
        &self,
        limit: usize,
        keep: impl Fn(&Version) -> bool,
    ) -> Result<Vec<Post>> {
        let mut result = Vec::new();
        let mut offset = 0;
        while result.len() < limit {
            let batch = self.read_posts(
                "ORDER BY updated_at DESC, id DESC LIMIT 128 OFFSET ?1",
                offset,
            )?;
            let count = batch.len();
            for mut post in batch {
                post.versions.retain(&keep);
                if !post.versions.is_empty() {
                    result.push(post);
                    if result.len() == limit {
                        break;
                    }
                }
            }
            if count < 128 {
                break;
            }
            offset += count as i64;
        }
        Ok(result)
    }

    pub fn post(&self, id: i64) -> Result<Option<Post>> {
        Ok(self.read_posts("WHERE id = ?1", id)?.pop())
    }

    /// The post that a version belongs to.
    pub fn post_of(&self, version: i64) -> Result<Option<Post>> {
        let which = "WHERE id = (SELECT post_id FROM post_versions WHERE id = ?1)";
        Ok(self.read_posts(which, version)?.pop())
    }

    fn read_posts(&self, which: &str, value: i64) -> Result<Vec<Post>> {
        let mut q = self.conn.prepare(&format!(
            "SELECT id, author, created_at, updated_at, revision, name FROM posts {which}"
        ))?;
        let mut posts = q
            .query_map([value], |r| {
                Ok(Post {
                    id: r.get(0)?,
                    author: r.get(1)?,
                    created_at: r.get(2)?,
                    updated_at: r.get(3)?,
                    revision: r.get(4)?,
                    name: r.get(5)?,
                    versions: Vec::new(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut q = self.conn.prepare(&format!(
            "SELECT {VERSION_COLS} FROM post_versions WHERE post_id = ?1 ORDER BY id"
        ))?;
        for p in &mut posts {
            p.versions = q
                .query_map([p.id], |r| Ok(version_from(r)?.1))?
                .collect::<Result<_, _>>()?;
        }
        Ok(posts)
    }

    pub fn new_post(&self, author: Option<&str>, now: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO posts (author, created_at, updated_at) VALUES (?1, ?2, ?2)",
            params![author, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn touch_post(&self, id: i64, now: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE posts SET updated_at = ?2, revision = revision + 1 WHERE id = ?1",
            params![id, now],
        )?;
        Ok(())
    }

    /// Only what was written changes. When and whether it goes out stays as it was.
    pub fn save_draft(&self, post_id: i64, d: &Draft) -> Result<()> {
        self.conn.execute(
            "INSERT INTO post_versions (post_id, platform, format, title, body, comments, repo, tag, media, account, topic, image_url, extra)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT (post_id, platform, format) DO UPDATE SET
               title = excluded.title, body = excluded.body, comments = excluded.comments,
               topic = excluded.topic, image_url = excluded.image_url, extra = excluded.extra,
               repo = excluded.repo, tag = excluded.tag, account = coalesce(nullif(excluded.account, ''), account),
               media = excluded.media",
            params![
                post_id,
                d.platform,
                d.format,
                d.title,
                d.text,
                serde_json::to_string(&d.comments)?,
                d.repo,
                d.tag,
                d.media,
                d.account,
                d.topic,
                d.image_url,
                serde_json::to_string(&d.extra)?
            ],
        )?;
        Ok(())
    }

    pub fn set_status(
        &self,
        version: i64,
        status: Status,
        due: Option<&str>,
        problem: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE post_versions SET told = CASE WHEN status = ?2 THEN told ELSE 0 END,
               status = ?2, due_at = ?3, problem = ?4 WHERE id = ?1",
            params![version, status.name(), due, problem],
        )?;
        Ok(())
    }

    pub fn set_approved(&self, version: i64, yes: Option<Yes>) -> Result<()> {
        self.conn.execute(
            "UPDATE post_versions SET approved = ?2, approved_in = ?3, approved_at = ?4,
               approved_words = ?5, approved_account = ?6 WHERE id = ?1",
            params![
                version,
                yes.is_some(),
                yes.map(|y| y.place),
                yes.map(|y| y.at),
                yes.and_then(|y| y.words),
                yes.map(|y| y.account)
            ],
        )?;
        Ok(())
    }

    pub fn record_action(&self, account: &str, at: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO posting_actions(account,at) VALUES (?1,?2)",
            params![account, at],
        )?;
        Ok(())
    }

    // One editable total per profile and local week, separate from Davandi's attempt log.
    pub fn outside_actions(&self, profile: &str, monday: chrono::NaiveDate) -> Result<u32> {
        Ok(self
            .meta(&format!("posting_outside:{profile}:{monday}"))?
            .as_deref()
            .unwrap_or("0")
            .parse()?)
    }

    pub fn set_outside_actions(
        &self,
        profile: &str,
        monday: chrono::NaiveDate,
        total: u32,
    ) -> Result<()> {
        self.set_meta(
            &format!("posting_outside:{profile}:{monday}"),
            Some(&total.to_string()),
        )
    }

    pub fn weekly_actions(
        &self,
        accounts: &[String],
        start: i64,
        end: i64,
        except: Option<i64>,
    ) -> Result<u32> {
        Ok(self.conn.query_row(
            "WITH keys AS (SELECT value FROM json_each(?1))
            SELECT (SELECT count(*) FROM posting_actions WHERE account IN keys AND at>=?2 AND at<?3)
             + (SELECT coalesce(sum(1 + (SELECT count(*) FROM json_each(comments) WHERE key < 3 AND trim(value) <> '')),0)
                 FROM post_versions WHERE account IN keys AND id IS NOT ?4 AND status='scheduled'
               AND unixepoch(due_at)>=?2 AND unixepoch(due_at)<?3)",
            params![serde_json::to_string(accounts)?,start,end,except],|r|r.get(0))?)
    }

    /// Local dashboard only. Fetch the saved readings together, without querying a provider.
    pub fn saved_insights(&self) -> Result<Vec<(i64, String)>> {
        let mut q = self.conn.prepare(
            "SELECT id, insights FROM post_versions
             WHERE insights IS NOT NULL AND status IN ('sent','partly') AND sent_at IS NOT NULL
             AND remote_id != '' AND account != '' AND account = approved_account",
        )?;
        Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn insights(&self, version: i64) -> Result<Option<String>> {
        Ok(self.conn.query_row(
            "SELECT insights FROM post_versions WHERE id=?1",
            [version],
            |r| r.get(0),
        )?)
    }

    pub fn save_insights(&self, version: i64, json: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE post_versions SET insights=?2 WHERE id=?1",
            params![version, json],
        )?;
        Ok(())
    }

    pub fn interactions(&self, version: i64) -> Result<HashMap<(String, String), String>> {
        let mut query = self
            .conn
            .prepare("SELECT target,action,state FROM interactions WHERE version=?1")?;
        Ok(query
            .query_map([version], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?
            .collect::<Result<_, _>>()?)
    }

    // Reserve once, before a network write. A timeout or crash leaves the action blocked.
    pub fn reserve_interaction(
        &self,
        version: i64,
        target: &str,
        action: &str,
        at: &str,
        agent: Option<&str>,
        approval: Option<&str>,
    ) -> Result<()> {
        let n = self.conn.execute(
            "INSERT INTO interactions (version,target,action,state,at,agent,approval)
             VALUES (?1,?2,?3,'uncertain',?4,?5,?6) ON CONFLICT DO NOTHING",
            params![version, target, action, at, agent, approval],
        )?;
        anyhow::ensure!(
            n == 1,
            "Already sent or awaiting verification. Check the platform before taking another action."
        );
        Ok(())
    }

    pub fn confirm_interaction(&self, version: i64, target: &str, action: &str) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE interactions SET state='sent' WHERE version=?1 AND target=?2 AND action=?3",
            params![version, target, action],
        )?;
        anyhow::ensure!(n == 1, "Check this action on the platform.");
        Ok(())
    }

    /// Local RPC for social tools. Only the running dashboard opens Keychain or makes requests.
    /// A claimed request is never dispatched again, even after a crash.
    pub fn ask_social(&self, id: &str, body: &str, now: i64) -> Result<()> {
        let n = self.conn.execute(
            "INSERT INTO social_requests(id,body,created)
            SELECT ?1,?2,?3 WHERE (SELECT count(*) FROM social_requests WHERE created>?3-45) < 12",
            params![id, body, now],
        )?;
        anyhow::ensure!(n == 1, "Davandi is still processing earlier requests.");
        Ok(())
    }

    pub fn take_social(&self, now: i64) -> Result<Option<(String, String)>> {
        self.all_or_nothing(|db|{
            db.conn.execute("DELETE FROM social_requests WHERE created < ?1-90",[now])?;
            let next:Option<(String,String)>=db.conn.query_row("SELECT id,body FROM social_requests WHERE body IS NOT NULL AND created BETWEEN ?1-20 AND ?1 ORDER BY created LIMIT 1",[now], |r| Ok((r.get(0)?,r.get(1)?))).optional()?;
            if let Some((key,_))=&next {
                db.conn.execute("UPDATE social_requests SET body=NULL WHERE id=?1",[key])?;
            }
            Ok(next)
        })
    }
    /// Cancelled and stale requests must never start a write, even after a slow read.
    pub fn social_active(&self, id: &str, now: i64) -> Result<bool> {
        Ok(self.conn.query_row("SELECT EXISTS(SELECT 1 FROM social_requests WHERE id=?1 AND body IS NULL AND answer IS NULL AND created BETWEEN ?2-30 AND ?2)",params![id,now],|r|r.get(0))?)
    }

    pub fn answer_social(&self, id: &str, reply: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE social_requests SET answer=?2 WHERE id=?1",
            params![id, reply],
        )?;
        Ok(())
    }
    pub fn social_answer(&self, id: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "DELETE FROM social_requests WHERE id=?1 AND answer IS NOT NULL RETURNING answer",
                [id],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn cancel_social(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM social_requests WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn set_sent(&self, version: i64, url: Option<&str>, at: &str) -> Result<()> {
        self.record_sent(version, url, at, None)
    }

    pub fn record_sent(
        &self,
        version: i64,
        url: Option<&str>,
        at: &str,
        remote: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE post_versions SET url = ?2, sent_at = ?3, remote_id = ?4 WHERE id = ?1",
            params![version, url, at, remote],
        )?;
        Ok(())
    }

    /// What was approved anywhere but in Davandi waits again.
    pub fn hold_approved_elsewhere(&self) -> Result<()> {
        self.conn.execute(
            "UPDATE post_versions SET status = 'waiting', told = 0, approved = 0, approved_in = NULL,
               approved_at = NULL, approved_words = NULL, approved_account = NULL
             WHERE status = 'scheduled' AND approved_in IS NOT 'Davandi'",
            [],
        )?;
        Ok(())
    }

    pub fn set_destination(&self, version: i64, account: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE post_versions SET account = ?2 WHERE id = ?1",
            params![version, account],
        )?;
        Ok(())
    }

    /// Keep approvals for other accounts on the same platform intact.
    pub fn hold_for_account_disconnect(&self, platform: &str, key: &str) -> Result<()> {
        self.all_or_nothing(|db| {
            db.conn.execute(
                "UPDATE posts SET revision = revision + 1 WHERE id IN
                 (SELECT post_id FROM post_versions WHERE platform = ?1 AND account IN (?2, '')
                  AND status IN ('draft', 'waiting', 'scheduled', 'missed', 'failed'))",
                params![platform, key],
            )?;
            db.conn.execute(
                "UPDATE post_versions SET status = 'waiting', told = 0, approved = 0,
                 approved_at = NULL, approved_in = NULL, approved_words = NULL, approved_account = NULL
                 WHERE platform = ?1 AND account = ?2 AND status = 'scheduled'",
                params![platform, key],
            )?;
            Ok(())
        })
    }

    /// A changed agent assignment can pause an approval, never move it to another account.
    pub fn hold_unassigned(&self, assigned: impl Fn(&str, &str, &str) -> bool) -> Result<()> {
        for v in self.versions_where("status='scheduled' AND approved_in IS NOT 'Davandi'", [])? {
            let profile = v
                .approved_in
                .as_deref()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if assigned(&profile, &v.draft.platform, &v.draft.account) {
                continue;
            }
            self.set_approved(v.id, None)?;
            self.set_status(
                v.id,
                Status::Waiting,
                v.due_at.as_deref(),
                Some("Agent assignment changed. Review this post."),
            )?;
            self.conn.execute("UPDATE posts SET revision = revision + 1 WHERE id = (SELECT post_id FROM post_versions WHERE id = ?1)", [v.id])?;
        }
        Ok(())
    }

    /// Never pick up an elapsed slot when resuming within the normal lateness window.
    pub fn miss_paused(&self, destination: Option<(&str, &str)>, now: &str) -> Result<()> {
        let (platform, key) = destination.unzip();
        self.conn.execute(
            "UPDATE post_versions SET status = 'missed', told = 0, approved = 0,
             approved_at = NULL, approved_in = NULL, approved_words = NULL, approved_account = NULL,
             problem = 'Publishing was paused. Choose a new time and approve again.'
             WHERE status IN ('scheduled', 'waiting') AND due_at <= ?1 AND sent_at IS NULL
               AND (?2 IS NULL OR (platform = ?2 AND account = ?3))",
            params![now, platform, key],
        )?;
        Ok(())
    }

    /// The account overview excludes post text and does not truncate at the dashboard list limit.
    pub fn account_queue(&self, platform: &str, key: &str) -> Result<(u32, u32, Option<String>)> {
        Ok(self.conn.query_row(
            "SELECT count(*) FILTER (WHERE status='waiting'),
                    count(*) FILTER (WHERE status='scheduled'),
                    min(due_at) FILTER (WHERE status='scheduled')
             FROM post_versions WHERE platform=?1 AND account=?2 AND account!=''
               AND status IN ('waiting','scheduled')",
            params![platform, key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?)
    }

    /// How many versions wait for the user's yes.
    pub fn waiting(&self) -> Result<u32> {
        let sql = "SELECT count(*) FROM post_versions WHERE status = 'waiting'";
        Ok(self.conn.query_row(sql, [], |r| r.get(0))?)
    }

    pub fn fail_unfinished(&self) -> Result<()> {
        self.conn.execute(
            "UPDATE post_versions SET told = 0,
             status = CASE WHEN sent_at IS NULL THEN 'failed' ELSE 'partly' END,
             problem = CASE WHEN sent_at IS NULL THEN
               'Davandi stopped while sending. Check the platform before trying again.'
               ELSE 'The post is out. Check which comments went through.' END
             WHERE status = 'sending'",
            [],
        )?;
        Ok(())
    }

    /// Whose time has come, whether they may go out or not.
    pub fn next_due(&self, now: &str) -> Result<Option<Version>> {
        Ok(self
            .versions_where(
                "status IN ('scheduled', 'waiting') AND due_at <= ?1 ORDER BY due_at, id LIMIT 1",
                [now],
            )?
            .pop())
    }

    fn versions_where(&self, which: &str, values: impl rusqlite::Params) -> Result<Vec<Version>> {
        let mut q = self.conn.prepare(&format!(
            "SELECT {VERSION_COLS} FROM post_versions WHERE {which}"
        ))?;
        let rows = q.query_map(values, |r| Ok(version_from(r)?.1))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn count_agent_posts(&self, from: &str, to: &str, except: i64) -> Result<u32> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM post_versions v JOIN posts p ON p.id = v.post_id
             WHERE p.author IS NOT NULL AND v.id <> ?3 AND v.due_at >= ?1 AND v.due_at < ?2
               AND v.status IN ('waiting', 'scheduled', 'sending', 'sent', 'partly')",
            params![from, to, except],
            |r| r.get(0),
        )?)
    }

    /// Planned by an agent to go out as soon as the user says yes.
    pub fn count_agent_posts_for_now(&self, except: i64) -> Result<u32> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM post_versions v JOIN posts p ON p.id = v.post_id
             WHERE p.author IS NOT NULL AND v.id <> ?1 AND v.status = 'waiting' AND v.due_at IS NULL",
            [except],
            |r| r.get(0),
        )?)
    }

    pub fn delete_version(&self, id: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO deleted_post_files
             SELECT file_id, file_seen FROM post_versions WHERE id = ?1 AND file_id IS NOT NULL",
            [id],
        )?;
        self.conn
            .execute("DELETE FROM post_versions WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn delete_post(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM posts WHERE id = ?1", [id])?;
        Ok(())
    }

    /// What needs the user and hasn't been told. Counts as told from here on.
    pub fn untold_versions(&self) -> Result<Vec<Version>> {
        self.all_or_nothing(|db| {
            let list = db.versions_where(
                "told = 0 AND status IN ('waiting', 'missed', 'failed', 'partly') ORDER BY due_at, id",
                [],
            )?;
            for v in &list {
                db.conn
                    .execute("UPDATE post_versions SET told = 1 WHERE id = ?1", [v.id])?;
            }
            Ok(list)
        })
    }

    // ---- the posts folder ----

    /// Every version that has a place in the folder, by its id.
    pub fn file_states(&self) -> Result<HashMap<i64, FileState>> {
        let mut q = self.conn.prepare(
            "SELECT id, file_id, file, file_seen, row_seen, media_from, media_seen
               FROM post_versions",
        )?;
        let rows = q.query_map([], |r| {
            Ok((
                r.get(0)?,
                FileState {
                    file_id: r.get(1)?,
                    file: r.get(2)?,
                    file_seen: r.get(3)?,
                    row_seen: r.get(4)?,
                    media_from: r.get(5)?,
                    media_seen: r.get(6)?,
                },
            ))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn set_file_state(&self, version: i64, s: &FileState) -> Result<()> {
        self.conn.execute(
            "UPDATE post_versions SET file_id = ?2, file = ?3, file_seen = ?4, row_seen = ?5,
               media_from = ?6, media_seen = ?7 WHERE id = ?1",
            params![
                version,
                s.file_id,
                s.file,
                s.file_seen,
                s.row_seen,
                s.media_from,
                s.media_seen
            ],
        )?;
        Ok(())
    }

    /// What the file of a deleted version last said.
    pub fn deleted_file(&self, file_id: &str) -> Result<Option<Option<String>>> {
        Ok(self
            .conn
            .query_row(
                "SELECT file_seen FROM deleted_post_files WHERE file_id = ?1",
                [file_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn set_post_name(&self, post: i64, name: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE posts SET name = ?2 WHERE id = ?1",
            params![post, name],
        )?;
        Ok(())
    }

    pub fn has_post_named(&self, name: &str) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM posts WHERE name = ?1)",
            [name],
            |r| r.get(0),
        )?)
    }

    /// The newest post of that name, as long as nothing of it has gone out.
    pub fn open_post_named(&self, name: &str) -> Result<Option<Post>> {
        let which = "WHERE id = (SELECT max(p.id) FROM posts p WHERE p.name = ?1
             AND NOT EXISTS (SELECT 1 FROM post_versions v WHERE v.post_id = p.id
                             AND v.status IN ('sending', 'sent', 'partly')))";
        let id: Option<i64> =
            self.conn
                .query_row(&format!("SELECT max(id) FROM posts {which}"), [name], |r| {
                    r.get(0)
                })?;
        id.map_or(Ok(None), |id| self.post(id))
    }

    /// Every file that a post still uses.
    pub fn media_in_use(&self) -> Result<Vec<String>> {
        let mut q = self.conn.prepare(
            "SELECT media FROM post_versions WHERE media IS NOT NULL
             UNION SELECT extra ->> '$.cover' FROM post_versions WHERE extra ->> '$.cover' IS NOT NULL
             UNION SELECT p.value ->> '$.media' FROM post_versions, json_each(extra, '$.more_pictures') p",
        )?;
        let rows = q.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

const NEWER: &str = "this database was made by a newer Davandi; please update the app";

fn version(conn: &Connection) -> Result<usize> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    Ok(usize::try_from(version)?)
}

/// Private repos' names and commit titles end up in here, so keep other accounts out.
pub fn create_private_dir(dir: &Path) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    if !dir.exists() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .with_context(|| format!("can't create {}", dir.display()))?;
    }
    Ok(())
}
