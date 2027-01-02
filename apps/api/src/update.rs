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

const RESTART: &str = "Keep the same program path, data folder and port. In Terminal, press Ctrl+C and repeat the original launch command. \
For a background start, quit just that dashboard and repeat the same start command or use your on-demand agent in a new chat. \
If Davandi already starts at login, it will use the new version at your next login.";
const MANUAL: &str = "For a source build, locate the original Davandi source and check that it is a clean copy of main from the official repository. \
If you installed a copy, put the rebuilt program back in the same location.";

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
    line: Option<String>,
    /// What to do after it
    then: String,
    /// The user doesn't want to hear about this version again.
    skipped: bool,
}

pub fn routes() -> Router<Arc<Syncer>> {
    Router::new().route("/updates", put(change))
}

/// The dashboard says which version runs, for a chat that was open during the update.
/// A background start leaves any upgrade review for the next manual launch.
pub fn started(db: &Db, manual: bool) -> Result<bool> {
    #[cfg(target_os = "macos")]
    let build = manual.then(crate::startup::build_id).and_then(Result::ok);
    #[cfg(not(target_os = "macos"))]
    let build: Option<String> = None;
    record_start(db, manual, build.as_deref())
}

fn record_start(db: &Db, manual: bool, build: Option<&str>) -> Result<bool> {
    const PENDING: &str = "keychain_review_version";
    const BUILD: &str = "manual_build";
    let version = env!("CARGO_PKG_VERSION");
    db.all_or_nothing(|db| {
        let previous = db.meta(RUNNING)?.as_deref().and_then(parse);
        // An existing installation from before build tracking needs one check too.
        let rebuilt = if let Some(id) = build.filter(|_| manual) {
            let changed = db.meta(BUILD)?.as_deref() != Some(id);
            if changed {
                db.set_meta(BUILD, Some(id))?;
            }
            previous == parse(version) && changed
        } else {
            false
        };
        let updated = (previous.is_some() && previous < parse(version))
            || db.meta(PENDING)?.as_deref() == Some(version);
        db.set_meta(RUNNING, Some(version))?;
        db.set_meta(PENDING, (updated && !manual).then_some(version))?;
        Ok(manual && (updated || rebuilt))
    })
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
    // Replacing a running executable can leave an old process without a resolvable path.
    let line = std::env::current_exe().ok().as_deref().and_then(build_line);
    let then = if line.is_some() {
        RESTART.to_owned()
    } else {
        let brew = if cfg!(target_os = "macos") {
            "If you installed with Homebrew, run `brew upgrade ashishkaloge/tap/davandi`. "
        } else {
            ""
        };
        format!("{brew}{MANUAL} {RESTART}")
    };
    Ok(Some(Update {
        version: written(latest),
        current: written(current),
        url: NEWS,
        line,
        then,
        skipped: known(SKIPPED)? >= Some(latest),
    }))
}

/// Never guess a checkout from a copied binary or the agent's current directory.
fn build_line(program: &Path) -> Option<String> {
    let program = program.canonicalize().ok()?;
    let root = program.ancestors().nth(3)?;
    if !program.ends_with("target/release/davandi")
        || !root.join("apps/api/Cargo.toml").is_file()
        || std::fs::read_to_string(root.join(".git/HEAD")).ok()?.trim() != "ref: refs/heads/main"
    {
        return None;
    }
    let manifest = std::fs::read(root.join("package.json")).ok()?;
    let package: serde_json::Value = serde_json::from_slice(&manifest).ok()?;
    let folder = root.to_str()?;
    if package["name"] != "davandi-workspace"
        || folder.contains('`')
        || folder.contains(char::is_control)
    {
        return None;
    }
    let folder = folder.replace('\'', r"'\''");
    // Check again at execution, including the real origin, without starting Git during a poll.
    Some(format!(
        concat!(
            r#"(cd '{}' && test "$(git rev-parse --show-toplevel)" = "$PWD" && test "$(git branch --show-current)" = main && "#,
            r#"git remote get-url origin | grep -Exq '(https://github\.com/|git@github\.com:|ssh://git@github\.com/){}(\.git)?' && "#,
            r#"changes=$(git status --porcelain --untracked-files=normal) && test -z "$changes" && "#,
            "git pull --ff-only origin main && git diff --quiet FETCH_HEAD && npm ci && npm run release)"
        ),
        folder, REPO
    ))
}

/// For whichever agent asks. It hears of a version until the user updates or skips it.
pub fn for_agent(db: &Db) -> Result<Option<String>> {
    Ok(available(db)?.filter(|u| !u.skipped).map(|u| {
        let keychain = if cfg!(target_os = "macos") {
            "When they update, explain that macOS may ask for each saved sign-in. \
After an official update they requested, it is safe to choose Always Allow if the dialog names Davandi and a sign-in they recognise. \
This lets Davandi keep using that sign-in. Deny unexpected requests. \
Enter the Mac password only in the macOS Keychain dialog, never in chat. Never approve it for them. \
Check affected accounts before relying on scheduled posts. "
        } else {
            ""
        };
        let instruction = match u.line {
            Some(line) => format!("After a yes, run this line or give it to them: `{line}`."),
            None => "There is no verified build command for this installation.".to_owned(),
        };
        format!(
            "Davandi {} is out, and the user has {}. Tell them once in this conversation, after what they asked for, and ask if they want to update. \
Their posts, history and saved sign-ins stay on this computer. {keychain}What changed: {}. Explain that building the latest main can include changes since that release. \
Change nothing before their yes here, and never in a scheduled or unattended run. {instruction} {} \
If they say no, leave it. In Davandi, under Settings, General, they can skip this version or turn the check off.",
            u.version, u.current, u.url, u.then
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
    fn version_upgrade_waits_for_the_first_manual_start() {
        let db = Db::in_memory();
        assert!(!started(&db, true).unwrap());
        assert!(!started(&db, true).unwrap());
        db.set_meta(RUNNING, Some("0.9.0")).unwrap();
        assert!(started(&db, true).unwrap());
        assert!(!started(&db, true).unwrap());
        db.set_meta(RUNNING, Some("0.9.0")).unwrap();
        assert!(!started(&db, false).unwrap());
        assert!(!started(&db, false).unwrap());
        assert!(started(&db, true).unwrap());
        assert!(!started(&db, true).unwrap());
        db.set_meta(RUNNING, Some("99.0.0")).unwrap();
        assert!(!started(&db, true).unwrap());
    }

    #[test]
    fn rebuilt_binary_is_reviewed_once_even_with_the_same_version() -> Result<()> {
        let db = Db::in_memory();
        assert!(!record_start(&db, true, Some("first"))?);
        assert!(!record_start(&db, true, Some("first"))?);
        assert!(!record_start(&db, false, None)?);
        assert!(record_start(&db, true, Some("second"))?);
        assert!(!record_start(&db, true, Some("second"))?);
        // 0.10.0 tracked just the version. An agent launch must not consume its review.
        db.set_meta("manual_build", None)?;
        assert!(!record_start(&db, false, None)?);
        assert!(record_start(&db, true, Some("third"))?);
        assert!(!record_start(&db, true, Some("third"))?);
        Ok(())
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
    fn the_line_requires_a_davandi_source_checkout_on_main() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("davandi it's-{}", getrandom::u64().unwrap()));
        fs::create_dir(&root).unwrap();
        let program = root.join("target/release/davandi");
        assert_eq!(build_line(&program), None);
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, "").unwrap();
        fs::create_dir(root.join(".git")).unwrap();
        fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(build_line(&program), None);
        fs::create_dir_all(root.join("apps/api")).unwrap();
        fs::write(root.join("apps/api/Cargo.toml"), "").unwrap();
        let manifest = root.join("package.json");
        fs::write(&manifest, r#"{"name":"unrelated"}"#).unwrap();
        assert_eq!(build_line(&program), None);
        fs::write(&manifest, r#"{"name":"davandi-workspace"}"#).unwrap();
        let line = build_line(&program).unwrap();
        assert!(line.contains(r"it'\''s"));
        check_guards(&line);
        fs::write(root.join(".git/HEAD"), "ref: refs/heads/feature\n").unwrap();
        assert_eq!(build_line(&program), None);
        fs::remove_dir_all(&root).unwrap();
    }

    // Run only against shell stand-ins. The checkout may have changed since the notice appeared.
    fn check_guards(line: &str) {
        let script = format!(
            r#"
            git() {{
                case "$1" in
                    rev-parse) echo "$PWD" ;;
                    branch) echo "$branch" ;;
                    remote) echo "$remote" ;;
                    status) echo "$dirty" ;;
                    pull) echo pull ;;
                    diff) return 0 ;;
                    *) return 1 ;;
                esac
            }}
            npm() {{ echo "npm $*"; }}
            {line}"#
        );
        let official = "https://github.com/ashishkaloge/davandi.git";
        for (branch, remote, dirty, allowed) in [
            ("main", official, "", true),
            ("main", "git@github.com:ashishkaloge/davandi.git", "", true),
            ("feature", official, "", false),
            (
                "main",
                "https://github.com/elsewhere/davandi.git",
                "",
                false,
            ),
            ("main", official, " M README.md", false),
        ] {
            let output = std::process::Command::new("/bin/sh")
                .arg("-c")
                .arg(&script)
                .env("branch", branch)
                .env("remote", remote)
                .env("dirty", dirty)
                .output()
                .unwrap();
            assert_eq!(output.status.success(), allowed);
            let expected = if allowed {
                "pull\nnpm ci\nnpm run release\n"
            } else {
                ""
            };
            assert_eq!(output.stdout, expected.as_bytes());
        }
    }
}
