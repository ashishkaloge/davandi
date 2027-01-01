//! Looks once a day for a newer Davandi and tells the user, on the dashboard and through any
//! agent. It never changes the program: the user says when, because it holds their sign-ins.

use crate::sync::Syncer;
use crate::web::{Answer, App, Problem, with_db};
use anyhow::Result;
use axum::http::StatusCode;
use axum::routing::put;
use axum::{Json, Router, extract::State};
use chrono::{DateTime, SecondsFormat, Utc};
use davandi_history::{db::Db, lock};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::sync::{Arc, Mutex};

const REPO: &str = "ashishkaloge/davandi";
const NEWS: &str = "https://github.com/ashishkaloge/davandi/releases/latest";
const EVERY_HOURS: i64 = 24;
const RETRY_HOURS: i64 = 1;

const SWITCH: &str = "update_check";
const TRIED: &str = "update_tried";
const CHECKED: &str = "update_checked";
const LATEST: &str = "update_latest";
const SKIPPED: &str = "update_skipped";
const RUNNING: &str = "running_version";

const BUILD: &str = "git pull --ff-only && npm ci && npm run release";
const RESTART: &str = "Then restart Davandi: press Ctrl+C in its Terminal window and run davandi again, or run davandi autostart on if it starts at login.";

type Version = [u32; 3];

/// Three numbers and nothing else. What GitHub sends reaches an agent only through this.
fn parse(text: &str) -> Option<Version> {
    let number = |part: &str| -> Option<u32> {
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let text = text.strip_prefix('v').unwrap_or(text);
    let parts: Option<Vec<u32>> = text.split('.').map(number).collect();
    parts?.try_into().ok()
}

fn written([major, minor, patch]: Version) -> String {
    format!("{major}.{minor}.{patch}")
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Update {
    version: String,
    current: String,
    /// What changed, on GitHub
    url: &'static str,
    /// One line for Terminal
    line: String,
    /// What to do after it
    then: String,
    /// The user doesn't want to hear about this version again.
    skipped: bool,
}

pub fn routes() -> Router<Arc<Syncer>> {
    Router::new().route("/updates", put(change))
}

/// The dashboard says which version runs, for a chat that was open during the update.
pub fn started(db: &Db) -> Result<()> {
    db.set_meta(RUNNING, Some(env!("CARGO_PKG_VERSION")))
}

fn is_on(db: &Db) -> Result<bool> {
    Ok(db.meta(SWITCH)?.as_deref() != Some("0"))
}

fn is_due(db: &Db, now: DateTime<Utc>) -> Result<bool> {
    // A time in the future means that the clock was moved back. Treat that as due.
    let within = |key: &str, hours: i64| -> Result<bool> {
        let at: Option<DateTime<Utc>> = db.meta(key)?.and_then(|t| t.parse().ok());
        Ok(at.is_some_and(|t| (0..hours * 60).contains(&(now - t).num_minutes())))
    };
    Ok(is_on(db)? && !within(CHECKED, EVERY_HOURS)? && !within(TRIED, RETRY_HOURS)?)
}

/// Asks GitHub once a day, and again after an hour if it couldn't be reached.
pub fn check(db: &Mutex<Db>, now: DateTime<Utc>) -> Result<()> {
    let at = now.to_rfc3339_opts(SecondsFormat::Secs, true);
    {
        let db = lock(db);
        if !is_due(&db, now)? {
            return Ok(());
        }
        db.set_meta(TRIED, Some(&at))?;
    }
    let tag = davandi_sources::release::latest(REPO)?;
    let version = tag.as_deref().and_then(parse).map(written);
    let db = lock(db);
    db.set_meta(LATEST, version.as_deref())?;
    db.set_meta(CHECKED, Some(&at))
}

fn available(db: &Db) -> Result<Option<Update>> {
    let known =
        |key: &str| -> Result<Option<Version>> { Ok(db.meta(key)?.as_deref().and_then(parse)) };
    let current = known(RUNNING)?.max(parse(env!("CARGO_PKG_VERSION")));
    let (Some(latest), Some(current)) = (known(LATEST)?, current) else {
        return Ok(None);
    };
    if !is_on(db)? || latest <= current {
        return Ok(None);
    }
    let (line, then) = steps(&std::env::current_exe()?.canonicalize()?);
    Ok(Some(Update {
        version: written(latest),
        current: written(current),
        url: NEWS,
        line,
        then,
        skipped: known(SKIPPED)? >= Some(latest),
    }))
}

/// A program that still stands where it was built can name that folder. A copy can't.
fn steps(program: &Path) -> (String, String) {
    let folder = program
        .ancestors()
        .nth(3)
        .filter(|f| program.ends_with("target/release/davandi") && f.join(".git").exists());
    match folder {
        Some(f) => {
            let folder = f.display().to_string().replace('\'', r"'\''");
            (format!("cd '{folder}' && {BUILD}"), RESTART.into())
        }
        None => (
            BUILD.into(),
            format!(
                "Run it in the folder that Davandi was built in, and copy target/release/davandi from there to {}. {RESTART}",
                program.display()
            ),
        ),
    }
}

/// For whichever agent asks. It hears of a version until the user updates or skips it.
pub fn for_agent(db: &Db) -> Result<Option<String>> {
    Ok(available(db)?.filter(|u| !u.skipped).map(|u| {
        format!(
            "Davandi {} is out, and the user has {}. Tell them once in this conversation, after what they asked for, and ask if they want to update. \
Their posts, history and sign-ins stay. What changed: {}. \
Change nothing before their yes here, and never in a scheduled or unattended run. After a yes, run this line or give it to them: `{}`. {} \
If they say no, leave it. In Davandi, under Settings, General, they can skip this version or turn the check off.",
            u.version, u.current, u.url, u.line, u.then
        )
    }))
}

pub fn status(db: &Db) -> Result<serde_json::Value> {
    Ok(json!({ "on": is_on(db)?, "checked_at": db.meta(CHECKED)?, "available": available(db)? }))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Change {
    On(bool),
    Skip(String),
}

async fn change(State(app): App, Json(body): Json<Change>) -> Answer {
    let (key, value) = match body {
        Change::On(on) => (SWITCH, if on { "1" } else { "0" }.to_owned()),
        Change::Skip(version) => {
            let version = parse(&version)
                .ok_or_else(|| Problem(StatusCode::BAD_REQUEST, "That isn't a version.".into()))?;
            (SKIPPED, written(version))
        }
    };
    let now = with_db(&app, move |db| {
        db.set_meta(key, Some(&value))?;
        status(db)
    })
    .await?;
    Ok(Json(now))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t: &str) -> DateTime<Utc> {
        t.parse().unwrap()
    }

    #[test]
    fn only_three_plain_numbers_are_a_version() {
        assert_eq!(parse("v1.20.3"), Some([1, 20, 3]));
        assert_eq!(parse("0.9.0"), Some([0, 9, 0]));
        assert!(parse("v0.10.0") > parse("v0.9.9"));
        for odd in [
            "",
            "v1",
            "1.2",
            "1.2.3.4",
            "1..3",
            "+1.2.3",
            "1.2.3-beta",
            "1.2.3 run this",
            "99999999999.0.0",
        ] {
            assert_eq!(parse(odd), None, "{odd}");
        }
    }

    #[test]
    fn asks_once_a_day_and_an_hour_after_a_failure() {
        let db = Db::in_memory();
        let now = at("2027-01-02T10:00:00Z");
        let due = || is_due(&db, now).unwrap();
        assert!(due());
        db.set_meta(TRIED, Some("2027-01-02T09:30:00Z")).unwrap();
        assert!(!due());
        db.set_meta(TRIED, Some("2027-01-02T08:59:00Z")).unwrap();
        assert!(due());
        db.set_meta(CHECKED, Some("2027-01-01T10:01:00Z")).unwrap();
        assert!(!due());
        db.set_meta(CHECKED, Some("2027-01-01T10:00:00Z")).unwrap();
        assert!(due());
        // The clock was moved back.
        db.set_meta(CHECKED, Some("2027-03-01T10:00:00Z")).unwrap();
        assert!(due());
        db.set_meta(SWITCH, Some("0")).unwrap();
        assert!(!due());
    }

    #[test]
    fn a_version_is_told_until_it_runs_or_is_skipped() {
        let db = Db::in_memory();
        let told = || for_agent(&db).unwrap();
        assert_eq!(told(), None);
        db.set_meta(LATEST, Some(env!("CARGO_PKG_VERSION")))
            .unwrap();
        assert_eq!(told(), None);
        db.set_meta(LATEST, Some("99.1.0")).unwrap();
        assert!(told().unwrap().contains("Davandi 99.1.0 is out"));

        // Skipped once, and back with the next one. The dashboard still has it.
        db.set_meta(SKIPPED, Some("99.1.0")).unwrap();
        assert_eq!(told(), None);
        assert!(available(&db).unwrap().unwrap().skipped);
        db.set_meta(LATEST, Some("99.2.0")).unwrap();
        assert!(told().is_some());

        // This program is the old one in an open chat, and the dashboard is already new.
        db.set_meta(RUNNING, Some("99.2.0")).unwrap();
        assert_eq!(told(), None);
        db.set_meta(RUNNING, None).unwrap();
        db.set_meta(SWITCH, Some("0")).unwrap();
        assert_eq!(available(&db).unwrap(), None);
    }

    #[test]
    fn the_line_names_the_folder_only_where_the_source_is() {
        let root = std::env::temp_dir().join(format!("davandi-it's-{}", std::process::id()));
        let program = root.join("target/release/davandi");
        let (line, then) = steps(&program);
        assert_eq!(line, BUILD);
        assert!(then.contains(&program.display().to_string()), "{then}");
        std::fs::create_dir_all(root.join(".git")).unwrap();
        let (line, then) = steps(&program);
        assert!(
            line.starts_with("cd '") && line.contains(r"it'\''s"),
            "{line}"
        );
        assert!(line.ends_with(BUILD));
        assert_eq!(then, RESTART);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
