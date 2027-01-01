//! Notifications on this Mac. Each kind has its own switch, and nothing is sent anywhere else.
//!
//! Deciding what to say is kept apart from showing it, so that the deciding can be tested.

use crate::accounts;
use crate::sync::EVERY_MIN;
use anyhow::{Result, bail};
use chrono::{DateTime, Datelike, Duration, NaiveDate, SecondsFormat, Timelike, Utc};
use davandi_history::db::{Db, FreshEvent, Status, Version};
use davandi_history::report;
use davandi_posting::{formats, platforms};
use davandi_sources::github::KEY_REFUSED;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Stars,
    Issues,
    Weekly,
    Problems,
    KeyExpiry,
    Posts,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Stars,
        Kind::Issues,
        Kind::Weekly,
        Kind::Problems,
        Kind::KeyExpiry,
        Kind::Posts,
    ];

    fn meta(self) -> &'static str {
        match self {
            Kind::Stars => "notify_stars",
            Kind::Issues => "notify_issues",
            Kind::Weekly => "notify_weekly",
            Kind::Problems => "notify_problems",
            Kind::KeyExpiry => "notify_key_expiry",
            Kind::Posts => "notify_posts",
        }
    }

    /// Until the user decides, only what keeps them from losing days or missing a post is on.
    fn on_by_default(self) -> bool {
        matches!(self, Kind::Problems | Kind::KeyExpiry | Kind::Posts)
    }
}

pub fn is_on(db: &Db, kind: Kind) -> Result<bool> {
    Ok(db
        .meta(kind.meta())?
        .map_or(kind.on_by_default(), |v| v == "1"))
}

pub fn set(db: &Db, kind: Kind, on: bool, now: DateTime<Utc>, offset_min: i32) -> Result<()> {
    if kind == Kind::Weekly && on {
        // Starts with the coming Monday, not with a summary the moment it's switched on.
        db.set_meta("weekly_sent", Some(&monday(now, offset_min).to_string()))?;
    }
    db.set_meta(kind.meta(), Some(if on { "1" } else { "0" }))
}

#[derive(Debug, PartialEq)]
pub struct Note {
    pub title: String,
    pub body: String,
}

fn note(title: impl Into<String>, body: impl Into<String>) -> Note {
    Note {
        title: title.into(),
        body: body.into(),
    }
}

/// Only recent events are news. This also bounds what has to be compared.
const NEWS_DAYS: i64 = 7;

/// What was already known before a sync, to tell afterwards what it brought.
pub struct Before {
    repos: HashSet<i64>,
    events: HashSet<(&'static str, i64, String)>,
}

impl Before {
    pub fn take(db: &Db, now: DateTime<Utc>) -> Result<Self> {
        let mut events = HashSet::new();
        for kind in ["star", "issue"] {
            for e in db.events_since(kind, &stamp(now - Duration::days(NEWS_DAYS + 1)))? {
                events.insert((kind, e.repo_id, e.key));
            }
        }
        Ok(Self {
            repos: db.repos()?.into_iter().map(|r| r.id).collect(),
            events,
        })
    }

    /// A repo seen for the first time brings its whole past with it, and that isn't news. What
    /// the user did themselves isn't either.
    fn fresh(&self, db: &Db, kind: &'static str, now: DateTime<Utc>) -> Result<Vec<FreshEvent>> {
        let me = db.meta("github_login")?;
        Ok(db
            .events_since(kind, &stamp(now - Duration::days(NEWS_DAYS)))?
            .into_iter()
            .filter(|e| {
                self.repos.contains(&e.repo_id)
                    && !self.events.contains(&(kind, e.repo_id, e.key.clone()))
                    && (me.is_none() || e.actor != me)
            })
            .collect())
    }

    pub fn news(&self, db: &Db, now: DateTime<Utc>) -> Result<Vec<Note>> {
        let mut notes = Vec::new();
        if is_on(db, Kind::Stars)? {
            let list = self.fresh(db, "star", now)?;
            if !list.is_empty() {
                let who: Vec<_> = list.iter().filter_map(|e| e.actor.as_deref()).collect();
                notes.push(note(
                    format!("{} on {}", many(list.len(), "new star"), places(&list)),
                    names(&who),
                ));
            }
        }
        if is_on(db, Kind::Issues)? {
            let list = self.fresh(db, "issue", now)?;
            if !list.is_empty() {
                let titles: Vec<_> = list.iter().filter_map(|e| e.title.as_deref()).collect();
                notes.push(note(
                    format!("{} on {}", many(list.len(), "new issue"), places(&list)),
                    if titles.len() == 1 {
                        titles[0].to_owned()
                    } else {
                        names(&titles)
                    },
                ));
            }
        }
        Ok(notes)
    }
}

/// Everything that depends on the clock or on how syncing goes. Each is said once, and what was
/// said is saved, so a restart doesn't repeat it.
pub fn due(db: &Db, now: DateTime<Utc>, offset_min: i32) -> Result<Vec<Note>> {
    let mut notes = Vec::new();
    if is_on(db, Kind::Problems)?
        && db.meta("youtube_signed_out_at")?.is_some()
        && db.meta("youtube_said")?.is_none()
    {
        notes.push(note(
            "Davandi can't read YouTube",
            "Sign in again within 30 days, or its numbers have to go.",
        ));
        db.set_meta("youtube_said", Some("1"))?;
    }
    // Asked for even while the switch is off, so that turning it on doesn't bring up old ones.
    let posts = db.untold_versions()?;
    if is_on(db, Kind::Posts)? {
        notes.extend(about_posts(&posts));
    }
    notes.extend(about_accounts(db, now)?);
    if db.meta("has_key")?.is_none() {
        return Ok(notes);
    }

    if is_on(db, Kind::Weekly)? {
        let local = now + Duration::minutes(i64::from(offset_min));
        let monday = monday(now, offset_min);
        let started = local.date_naive() > monday || local.hour() >= 9;
        let sent = db.meta("weekly_sent")?;
        let updated = age_min(db, "last_sync", now).is_some_and(|m| m <= 2 * EVERY_MIN);
        if started && updated && sent.as_deref() != Some(&monday.to_string()) {
            let summary = report::overview(db, now, 2, offset_min)?.summary;
            let text = summary.strip_prefix("This week: ").unwrap_or(&summary);
            let mut chars = text.chars();
            let body = chars
                .next()
                .map(|c| c.to_uppercase().to_string() + chars.as_str())
                .unwrap_or_default();
            notes.push(note("Your week on GitHub", body));
            db.set_meta("weekly_sent", Some(&monday.to_string()))?;
        }
    }

    match db.meta("last_error")? {
        None => db.set_meta("problem_said", None)?,
        Some(error) if is_on(db, Kind::Problems)? && db.meta("problem_said")?.is_none() => {
            // A laptop that was offline for an hour isn't worth a word. A day without numbers is.
            let since = age_min(db, "last_sync", now);
            if error == KEY_REFUSED {
                notes.push(note("Davandi can't read GitHub", error));
                db.set_meta("problem_said", Some("1"))?;
            } else if since.is_some_and(|m| m >= 24 * 60) {
                notes.push(note("No update for a day", error));
                db.set_meta("problem_said", Some("1"))?;
            }
        }
        Some(_) => {}
    }

    if is_on(db, Kind::KeyExpiry)?
        && let Some(raw) = db.meta("github_key_expires")?
        && let Some(end) = expiry(&raw)
        && let Some((stage, when)) = ending(end, now)
    {
        let said = format!("{raw} {stage}");
        if db.meta("key_expiry_said")?.as_deref() != Some(&said) {
            notes.push(note(
                format!("Your GitHub key stops working {when}"),
                "Add a new one in Settings, so no days are lost.",
            ));
            db.set_meta("key_expiry_said", Some(&said))?;
        }
    }
    Ok(notes)
}

/// Said once two weeks before the end and once more in the last days.
fn ending(end: DateTime<Utc>, now: DateTime<Utc>) -> Option<(&'static str, String)> {
    let days = (end - now).num_days();
    let stage = match days {
        _ if end <= now => return None,
        ..=3 => "3",
        4..=14 => "14",
        _ => return None,
    };
    let when = match days {
        0 => "within a day".into(),
        d => format!("in {}", many(d as usize, "day")),
    };
    Some((stage, when))
}

/// The accounts that posts go to: one that stopped working, and one that is about to.
fn about_accounts(db: &Db, now: DateTime<Utc>) -> Result<Vec<Note>> {
    let mut notes = Vec::new();
    for (id, accounts) in accounts::destinations(db)? {
        let Some(name) = platforms::find(&id).map(|p| p.name) else {
            continue;
        };
        for a in accounts {
            let (kind, said, news) = if let Some(problem) = &a.problem {
                let title = format!("Davandi can't post to {name}");
                (Kind::Problems, "problem".into(), note(title, problem))
            } else if let Some(end) = a.account.ends_at
                && let Some((stage, when)) = ending(end, now)
            {
                let title = format!("Your {name} token stops working {when}");
                let body = format!("Make a new one on Davandi's {name} page.");
                (Kind::KeyExpiry, format!("{end} {stage}"), note(title, body))
            } else {
                continue;
            };
            let slot = accounts::slot(db, &id, &a.account.key)?;
            let key = format!("post_{slot}_said");
            if is_on(db, kind)? && db.meta(&key)?.as_deref() != Some(&said) {
                db.set_meta(&key, Some(&said))?;
                notes.push(news);
            }
        }
    }
    Ok(notes)
}

fn about_posts(list: &[Version]) -> Vec<Note> {
    let named = |v: &Version| {
        formats::find(&v.draft.platform, &v.draft.format).map_or("A post".into(), |f| {
            format!("{} {}", f.platform_name, f.name.to_lowercase())
        })
    };
    let (waiting, stuck): (Vec<_>, Vec<_>) = list.iter().partition(|v| v.status == Status::Waiting);
    let mut notes = Vec::new();
    match waiting.as_slice() {
        [] => {}
        [v] => notes.push(note(
            format!("{} is waiting for your yes", named(v)),
            "Open Davandi to read it.",
        )),
        many => notes.push(note(
            format!("{} posts are waiting for your yes", many.len()),
            "Open Davandi to read them.",
        )),
    }
    for v in stuck {
        let what = match v.status {
            Status::Partly => "was published, and needs a look",
            // Not every failure means that nothing went out. The text says which it was.
            Status::Failed => "needs a look",
            _ => "didn't go out",
        };
        notes.push(note(
            format!("{} {what}", named(v)),
            v.problem.clone().unwrap_or_default(),
        ));
    }
    notes
}

fn stamp(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn age_min(db: &Db, key: &str, now: DateTime<Utc>) -> Option<i64> {
    let t: DateTime<Utc> = db.meta(key).ok()??.parse().ok()?;
    Some((now - t).num_minutes())
}

/// GitHub writes `2027-03-26 09:00:00 UTC`.
fn expiry(raw: &str) -> Option<DateTime<Utc>> {
    raw.replace(" UTC", "Z").replacen(' ', "T", 1).parse().ok()
}

/// The Monday of the reader's own week.
fn monday(now: DateTime<Utc>, offset_min: i32) -> NaiveDate {
    let day = (now + Duration::minutes(i64::from(offset_min))).date_naive();
    day - Duration::days(i64::from(day.weekday().num_days_from_monday()))
}

fn many(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn places(list: &[FreshEvent]) -> String {
    let repos: HashSet<_> = list.iter().map(|e| e.repo.as_str()).collect();
    match repos.len() {
        1 => list[0]
            .repo
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned(),
        n => many(n, "repo"),
    }
}

fn names(all: &[&str]) -> String {
    match all {
        [] => String::new(),
        [a] => (*a).into(),
        [a, b] => format!("{a} and {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

/// Minutes east of UTC on this computer. The system's own `date` knows, summer time included.
pub fn local_offset_min() -> i32 {
    let out = std::process::Command::new("/bin/date").arg("+%z").output();
    out.ok()
        .and_then(|o| parse_offset(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or(0)
}

fn parse_offset(z: &str) -> Option<i32> {
    let z = z.trim();
    let sign = if z.starts_with('-') { -1 } else { 1 };
    let n: i32 = z.get(1..5)?.parse().ok()?;
    Some(sign * (n / 100 * 60 + n % 100))
}

pub const CAN_SEND: bool = cfg!(target_os = "macos");

/// Shown through the Mac's own scripting tool, because macOS lets only signed apps with a bundle
/// send in their own name. The words travel as arguments and are never part of the script. The
/// title comes first and is always ours, so text from GitHub can't be read as an option.
pub fn send(n: &Note) -> Result<()> {
    if cfg!(debug_assertions)
        && let Some(file) = std::env::var_os("DAVANDI_NOTES_FILE")
    {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)?;
        writeln!(f, "{} | {}", n.title, n.body)?;
        return Ok(());
    }
    if !CAN_SEND {
        bail!("Notifications work only on a Mac so far.");
    }
    let out = std::process::Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display notification (item 2 of argv) with title (item 1 of argv)",
            "-e",
            "end run",
        ])
        .arg(&n.title)
        .arg(&n.body)
        .output()?;
    if !out.status.success() {
        bail!(
            "macOS didn't show it: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

pub fn test_note() -> Note {
    note(
        "Davandi can reach you",
        "This is how its notifications look.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use davandi_history::db::{Event, RepoUpdate};

    const INDIA: i32 = 330;

    fn at(t: &str) -> DateTime<Utc> {
        t.parse().unwrap()
    }

    fn repo(id: i64, name: &str) -> RepoUpdate {
        RepoUpdate {
            id,
            full_name: format!("me/{name}"),
            description: None,
            private: false,
            fork: false,
            archived: false,
            created_at: "2026-01-01T00:00:00Z".into(),
            pushed_at: None,
            stars: 0,
            forks: 0,
        }
    }

    fn event(kind: &'static str, key: &str, who: &str, at: &str) -> Event {
        Event {
            kind,
            key: key.into(),
            at: at.into(),
            actor: Some(who.into()),
            title: Some(format!("Title {key}")),
            state: None,
        }
    }

    fn connected() -> Db {
        let db = Db::in_memory();
        db.set_meta("has_key", Some("1")).unwrap();
        db.set_meta("github_login", Some("me")).unwrap();
        db
    }

    #[test]
    fn tells_only_what_a_sync_brought() {
        let now = at("2026-12-26T10:00:00Z");
        let mut db = connected();
        for k in [Kind::Stars, Kind::Issues] {
            set(&db, k, true, now, INDIA).unwrap();
        }
        // The first sync brings the past, which isn't news.
        let first = Before::take(&db, now).unwrap();
        db.save_repos(&[repo(1, "one"), repo(2, "two")], "2026-12-26")
            .unwrap();
        db.save_events(1, &[event("star", "ann", "ann", "2026-12-26T09:00:00Z")])
            .unwrap();
        assert_eq!(first.news(&db, now).unwrap(), []);

        let second = Before::take(&db, now).unwrap();
        db.save_repos(
            &[repo(1, "one"), repo(2, "two"), repo(3, "new")],
            "2026-12-26",
        )
        .unwrap();
        let star = |who: &str| event("star", who, who, "2026-12-26T09:30:00Z");
        // Mine, an old one, and one on a repo that wasn't known before are all left out.
        db.save_events(1, &[star("me"), star("bo"), star("cy"), star("di")])
            .unwrap();
        db.save_events(1, &[event("star", "old", "old", "2026-10-01T00:00:00Z")])
            .unwrap();
        db.save_events(3, &[star("eve")]).unwrap();
        db.save_events(2, &[event("issue", "7", "bo", "2026-12-26T09:40:00Z")])
            .unwrap();
        assert_eq!(
            second.news(&db, now).unwrap(),
            [
                note("3 new stars on one", "bo, cy and 1 more"),
                note("1 new issue on two", "Title 7")
            ]
        );
        assert_eq!(
            Before::take(&db, now).unwrap().news(&db, now).unwrap(),
            [],
            "the same star is never told twice"
        );
        set(&db, Kind::Stars, false, now, INDIA).unwrap();
        set(&db, Kind::Issues, false, now, INDIA).unwrap();
        assert_eq!(second.news(&db, now).unwrap(), []);
    }

    #[test]
    fn the_weekly_summary_comes_once_on_monday_morning() {
        let db = connected();
        // Switched on during a Saturday.
        set(&db, Kind::Weekly, true, at("2026-12-26T10:00:00Z"), INDIA).unwrap();
        let count = |t: &str| {
            db.set_meta("last_sync", Some(t)).unwrap();
            due(&db, at(t), INDIA).unwrap().len()
        };
        assert_eq!(count("2026-12-26T10:01:00Z"), 0);
        assert_eq!(count("2026-12-28T03:29:00Z"), 0, "8:59 in India");
        assert_eq!(count("2026-12-28T03:30:00Z"), 1, "9:00 in India");
        assert_eq!(count("2026-12-28T05:00:00Z"), 0);
        // The Mac was off on the next Monday.
        assert_eq!(count("2027-01-05T06:00:00Z"), 1);
    }

    #[test]
    fn a_short_outage_is_silent_and_a_refused_key_is_not() {
        let db = connected();
        db.set_meta("last_sync", Some("2026-12-26T10:00:00Z"))
            .unwrap();
        db.set_meta("last_error", Some("couldn't reach GitHub"))
            .unwrap();
        let titles = |t: &str| -> Vec<String> {
            due(&db, at(t), 0)
                .unwrap()
                .into_iter()
                .map(|n| n.title)
                .collect()
        };
        assert!(titles("2026-12-26T14:00:00Z").is_empty());
        assert_eq!(titles("2026-12-27T10:00:00Z"), ["No update for a day"]);
        assert!(titles("2026-12-27T11:00:00Z").is_empty(), "said once");
        db.set_meta("last_error", None).unwrap();
        assert!(titles("2026-12-27T12:00:00Z").is_empty());
        db.set_meta("last_sync", Some("2026-12-27T12:00:00Z"))
            .unwrap();
        db.set_meta("last_error", Some(KEY_REFUSED)).unwrap();
        assert_eq!(
            titles("2026-12-27T13:00:00Z"),
            ["Davandi can't read GitHub"]
        );
    }

    #[test]
    fn an_ending_key_is_told_twice() {
        let db = connected();
        db.set_meta("github_key_expires", Some("2027-03-26 09:00:00 UTC"))
            .unwrap();
        let titles = |t: &str| -> Vec<String> {
            due(&db, at(t), 0)
                .unwrap()
                .into_iter()
                .map(|n| n.title)
                .collect()
        };
        assert!(titles("2027-03-01T09:00:00Z").is_empty());
        assert_eq!(
            titles("2027-03-12T09:00:00Z"),
            ["Your GitHub key stops working in 14 days"]
        );
        assert!(titles("2027-03-13T09:00:00Z").is_empty());
        assert_eq!(
            titles("2027-03-25T08:00:00Z"),
            ["Your GitHub key stops working in 1 day"]
        );
        assert!(titles("2027-03-26T08:00:00Z").is_empty());
    }

    #[test]
    fn reads_the_systems_own_offset() {
        assert_eq!(parse_offset("+0530\n"), Some(330));
        assert_eq!(parse_offset("-0330"), Some(-210));
        assert_eq!(parse_offset(""), None);
    }

    #[test]
    fn one_account_warning_does_not_hide_another_on_the_same_platform() {
        let db = Db::in_memory();
        let now = at("2026-12-27T10:00:00Z");
        db.set_meta(
            "post_x_account",
            Some(r#"{"name":"Test","key":"a","problem":"Expired"}"#),
        )
        .unwrap();
        assert_eq!(about_accounts(&db, now).unwrap().len(), 1);
        db.set_meta(
            "post_x_others",
            Some(r#"[{"name":"Test","key":"b","problem":"Expired"}]"#),
        )
        .unwrap();
        assert_eq!(about_accounts(&db, now).unwrap().len(), 1);
        assert!(about_accounts(&db, now).unwrap().is_empty());
    }

    #[test]
    fn says_when_an_account_needs_a_new_token() {
        let db = Db::in_memory();
        let day = |n: i64| at("2026-12-27T10:00:00Z") + Duration::days(n);
        let save = |problem: Option<&str>| {
            let a = serde_json::json!({ "name": "Asha", "key": "example", "ends_at": day(60), "problem": problem });
            db.set_meta("post_linkedin_account", Some(&a.to_string()))
                .unwrap();
        };
        let said = |n| -> Vec<String> {
            let notes = due(&db, day(n), 0).unwrap();
            notes.into_iter().map(|n| n.title).collect()
        };
        save(None);
        assert!(said(0).is_empty());
        assert_eq!(said(48), ["Your LinkedIn token stops working in 12 days"]);
        assert!(said(49).is_empty(), "once");
        assert_eq!(said(58), ["Your LinkedIn token stops working in 2 days"]);
        save(Some("It has ended."));
        assert_eq!(said(60), ["Davandi can't post to LinkedIn"]);
        assert!(said(61).is_empty());
    }
}
