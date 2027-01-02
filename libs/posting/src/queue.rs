//! From a draft to a post that is out. Every rule on who may do what stands here, so that the
//! dashboard and the agents can't differ on it.

mod controls;
pub use controls::*;

use crate::Outlet;
use crate::formats::{self, Format};
use crate::platforms;
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, SecondsFormat, Utc};
use davandi_history::db::{Db, Draft, Post, Status, Version, Yes};
use davandi_history::lock;
use std::cell::RefCell;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Instant, SystemTime};

/// Later than this, a post counts as missed. The user decides then, instead of finding out that
/// something went out at a time they never chose.
pub const LATE_MIN: i64 = 10;
pub const DAILY_LIMIT: u32 = 5;
/// The only place where a yes is certain. One from an agent's chat is what the agent reports.
pub const HERE: &str = "Davandi";

#[derive(Clone, Copy)]
pub enum Who<'a> {
    User,
    Agent(&'a str),
    /// A file in the posts folder, under the name it gives. Anyone can write one, so it can plan
    /// a post and never approve it.
    File(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    At(DateTime<Utc>),
    /// As soon as the user has said yes
    Now,
}

/// Someone else saved the post since it was read.
#[derive(Debug)]
pub struct Changed;

impl std::fmt::Display for Changed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("This post was changed meanwhile. Read it again first.")
    }
}
impl std::error::Error for Changed {}

// ---- What agents may do ----

/// Optional limits shared by all accounts assigned to one profile. Applied to both
/// dashboard and MCP actions, including actions by another profile on the same account.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub weekly: Option<u32>,
    pub engagement: bool,
}
pub type Policies = std::collections::BTreeMap<String, Policy>;
pub fn policies(db: &Db) -> Result<Policies> {
    Ok(db
        .meta("agent_policies")?
        .map(|s| serde_json::from_str(&s))
        .transpose()?
        .unwrap_or_default())
}

fn parts(v: &Version) -> u32 {
    1 + v
        .draft
        .comments
        .iter()
        .take(3)
        .filter(|s| !s.trim().is_empty())
        .count() as u32
}

#[derive(serde::Serialize)]
pub struct WeeklyUsage {
    pub monday: NaiveDate,
    pub sunday: NaiveDate,
    pub limit: u32,
    pub davandi: u32,
    pub outside: u32,
}

impl WeeklyUsage {
    pub fn exceeds_limit(&self, additional: u32) -> bool {
        self.davandi
            .saturating_add(self.outside)
            .saturating_add(additional)
            > self.limit
    }
}

/// Both the settings page and the sending checks use local calendar dates.
/// Find each midnight separately because the UTC offset may change midweek.
pub fn weekly_usage(
    db: &Db,
    profile: &str,
    accounts: &[String],
    limit: u32,
    day: NaiveDate,
    except: Option<i64>,
) -> Result<WeeklyUsage> {
    let monday = day
        .checked_sub_signed(Duration::days(i64::from(
            day.weekday().num_days_from_monday(),
        )))
        .context("Invalid week.")?;
    let next = monday
        .checked_add_signed(Duration::days(7))
        .context("Invalid week.")?;
    let midnight = |d: NaiveDate| {
        d.and_time(chrono::NaiveTime::MIN)
            .and_local_timezone(Local)
            .earliest()
            .map(|t| t.timestamp())
            .context("Unable to determine the local week.")
    };
    Ok(WeeklyUsage {
        monday,
        sunday: next - Duration::days(1),
        limit,
        davandi: db.weekly_actions(accounts, midnight(monday)?, midnight(next)?, except)?,
        outside: db.outside_actions(profile, monday)?,
    })
}

pub fn check_week(
    db: &Db,
    account: &str,
    except: Option<i64>,
    at: DateTime<Utc>,
    actions: u32,
) -> Result<()> {
    let policies = policies(db)?;
    if policies.is_empty() {
        return Ok(());
    }
    let Some(groups) = assignments(db)? else {
        return Ok(());
    };
    for (name, policy) in policies {
        let Some(max) = policy.weekly else { continue };
        let Some(group) = groups.get(&name) else {
            continue;
        };
        if !group
            .values()
            .flat_map(Grant::keys)
            .any(|key| key == account)
        {
            continue;
        }
        let keys = account_keys(group);
        let week = weekly_usage(
            db,
            &name,
            &keys,
            max,
            at.with_timezone(&Local).date_naive(),
            except,
        )?;
        ensure!(
            !week.exceeds_limit(actions),
            "The weekly limit of {max} across these accounts would be exceeded. Check scheduled posts, attempts and activity outside Davandi in Settings → Posting."
        );
    }
    Ok(())
}

pub struct Limits {
    /// A yes in an agent's chat isn't enough, so each of its posts waits for one in Davandi.
    pub only_here: bool,
    /// How many an agent may plan for one day, or None for as many as it likes.
    pub daily: Option<u32>,
}

pub fn limits(db: &Db) -> Result<Limits> {
    Ok(Limits {
        only_here: db.meta("agent_approval")?.as_deref() == Some("1"),
        daily: match db.meta("agent_daily_limit")?.as_deref() {
            Some("none") => None,
            Some(n) => Some(n.parse()?),
            None => Some(DAILY_LIMIT),
        },
    })
}

pub fn set_limits(db: &Db, new: &Limits) -> Result<()> {
    db.all_or_nothing(|db| {
        db.set_meta(
            "agent_approval",
            Some(if new.only_here { "1" } else { "0" }),
        )?;
        let daily = new.daily.map_or("none".into(), |n| n.to_string());
        db.set_meta("agent_daily_limit", Some(&daily))?;
        if new.only_here {
            // What was approved in a chat before this waits from now on as well.
            db.hold_approved_elsewhere()?;
        }
        Ok(())
    })
}

/// How many posts by agents go out on that day, on the user's own clock. When they were written
/// doesn't matter, so a month of posts can be planned in one go.
pub fn planned_by_agents(
    db: &Db,
    day: NaiveDate,
    now: DateTime<Utc>,
    offset_min: i32,
    except: i64,
) -> Result<u32> {
    let offset = Duration::minutes(i64::from(offset_min));
    let from = day.and_time(chrono::NaiveTime::MIN).and_utc() - offset;
    let mut n = db.count_agent_posts(&stamp(from), &stamp(from + Duration::days(1)), except)?;
    if day == (now + offset).date_naive() {
        n += db.count_agent_posts_for_now(except)?;
    }
    Ok(n)
}

// ---- Writing ----

/// Adds the given versions to a post, or replaces them, and leaves its other versions alone.
/// Without an id it starts a new post.
pub fn save(
    db: &Db,
    who: Who,
    id: Option<i64>,
    revision: Option<i64>,
    drafts: &[Draft],
    now: DateTime<Utc>,
) -> Result<Post> {
    ensure!(!drafts.is_empty(), "There's nothing to save.");
    db.all_or_nothing(|db| {
        let before = id.map(|id| known(db, id)).transpose()?;
        let id = match &before {
            Some(post) => {
                let id = post.id;
                if let Who::Agent(_) = who {
                    ensure!(
                        post.author.is_some(),
                        "The user wrote this post themselves, so only they can change it."
                    );
                }
                if revision != Some(post.revision) {
                    return Err(Changed.into());
                }
                for d in drafts {
                    if let Some(v) = post.version(&d.platform, &d.format) {
                        not_out(v)?;
                        ensure!(
                            v.status != Status::Failed || matches!(who, Who::User),
                            "Check the failed post in Davandi before changing it."
                        );
                    }
                }
                db.touch_post(id, &stamp(now))?;
                id
            }
            None => {
                let author = match who {
                    Who::User => None,
                    Who::Agent(name) | Who::File(name) => Some(name),
                };
                db.new_post(author, &stamp(now))?
            }
        };
        for d in drafts {
            let format = formats::find(&d.platform, &d.format);
            // Old drafts in a hidden format stay the user's to finish or delete.
            ensure!(
                format.is_some_and(|f| f.shown || matches!(who, Who::User)),
                "Davandi doesn't know the format {} on {}.",
                d.format,
                d.platform
            );
            // Reject links with credentials or signed query strings before writing the
            // draft to SQLite, to local post files or to other clients.
            if !d.image_url.is_empty() {
                let name = format.map_or("", |f| f.platform_name);
                ensure!(
                    format.is_some_and(|f| f.fetches != formats::Fetches::Nothing),
                    "{name} doesn't take a public image address."
                );
                formats::check_address(&d.image_url)?;
            }
            db.save_draft(id, d)?;
        }
        // The yes was for what stood there before.
        for v in &known(db, id)?.versions {
            let was = before
                .as_ref()
                .and_then(|p| p.versions.iter().find(|b| b.id == v.id));
            if !v.approved || was.is_none_or(|b| b.draft == v.draft) {
                continue;
            }
            // Saving a work in progress is not approval, even for the author.
            if v.status == Status::Scheduled {
                db.set_status(v.id, Status::Waiting, v.due_at.as_deref(), None)?;
            }
            db.set_approved(v.id, None)?;
        }
        known(db, id)
    })
}

/// Use the same posting connection for the dashboard, agents and post files.
fn account_key(db: &Db, draft: &Draft, when: When) -> Result<String> {
    let platform = &draft.platform;
    let p = platforms::find(platform).context("Unknown platform.")?;
    ensure!(p.publisher.is_some(), "{} is for drafts only.", p.name);
    let accounts = platforms::accounts(db, platform)?;
    ensure!(
        !accounts.is_empty(),
        "Connect {} before scheduling.",
        p.name
    );
    let shown = match accounts.as_slice() {
        [only] if draft.account.is_empty() => only,
        _ => accounts
            .iter()
            .find(|a| a.account.key == draft.account && !draft.account.is_empty())
            .with_context(|| format!("Choose a connected {} account.", p.name))?,
    };
    ensure_active(db, platform, &shown.account.key)?;
    ensure!(shown.is_ready(), "Reconnect {} before scheduling.", p.name);
    if let When::At(at) = when {
        ensure!(
            shown.account.renew_idle || shown.account.ends_at.is_none_or(|end| at < end),
            "Reconnect {} before scheduling beyond the current login.",
            p.name
        );
    }
    Ok(shown.account.key.clone())
}

/// Called inside the write transaction, after any changes from the posts folder.
pub fn review(db: &Db, version: i64, revision: i64, account: &str) -> Result<i64> {
    let (post, v) = known_version(db, version)?;
    if revision != post.revision || account_key(db, &v.draft, When::Now)? != account {
        return Err(Changed.into());
    }
    Ok(post.id)
}

/// Plans one version. The user's own word is a yes. An agent passes on what the user said to it,
/// and without that, or where only a yes in Davandi counts, the post waits.
pub fn schedule(
    db: &Db,
    who: Who,
    version: i64,
    when: When,
    said: Option<&str>,
    now: DateTime<Utc>,
    offset_min: i32,
) -> Result<Post> {
    db.all_or_nothing(|db| {
        let (post, v) = known_version(db, version)?;
        not_out(&v)?;
        ensure!(v.status != Status::Failed || matches!(who, Who::User), "Check the platform and retry in Davandi.");
        if let When::At(at) = when {
            ensure!(at > now, "That time has passed. Pick a later one.");
        }
        let problems = format_of(&v)?.problems(&v.draft);
        ensure!(problems.is_empty(), "{}", problems.join(" "));
        let account = account_key(db, &v.draft, when)?;
        let limits = limits(db)?;
        let said = said.map(str::trim).filter(|s| !s.is_empty());
        let place = match who {
            Who::User => Some(HERE),
            Who::Agent(name) => said.filter(|_| !limits.only_here).map(|_| name),
            Who::File(_) => None,
        };
        let same = match when {
            When::At(at) => v.due_at.as_deref() == Some(stamp(at).as_str()),
            When::Now => v.due_at.is_none(),
        };
        if place.is_none() && same && matches!(v.status, Status::Scheduled | Status::Waiting) {
            return Ok(post);
        }
        if let Who::Agent(_) = who {
            ensure!(
                place.is_some() || post.author.is_some(),
                "The user wrote this post themselves. Schedule it only once they say yes to it."
            );
        }
        if let (Who::Agent(_) | Who::File(_), Some(max)) = (who, limits.daily) {
            let at = if let When::At(at) = when { at } else { now };
            let day = (at + Duration::minutes(i64::from(offset_min))).date_naive();
            let planned = planned_by_agents(db, day, now, offset_min, version)?;
            ensure!(
                planned < max,
                "The user's limit for agents is {max} a day, and {planned} are already planned for {day}. Pick another day, or ask the user."
            );
        }
        let due = match (when, place) {
            (When::At(at), _) => Some(stamp(at)),
            (When::Now, Some(_)) => Some(stamp(now)),
            (When::Now, None) => None,
        };
        if place.is_some() {
            check_week(db, &account, Some(version), if let When::At(at) = when { at } else { now }, parts(&v))?;
        }
        let status = if place.is_some() { Status::Scheduled } else { Status::Waiting };
        db.set_destination(version, &account)?;
        db.set_status(version, status, due.as_deref(), None)?;
        let at = stamp(now);
        let yes = place.map(|place| Yes {
            place,
            at: &at,
            words: said.filter(|_| place != HERE),
            account: &account,
        });
        db.set_approved(version, yes)?;
        db.touch_post(post.id, &stamp(now))?;
        known(db, post.id)
    })
}

/// One yes for a list of posts, given in Davandi. All of them or none, and each only as the user
/// saw it.
pub fn approve_all(db: &Db, seen: &[(i64, i64)], now: DateTime<Utc>) -> Result<()> {
    db.all_or_nothing(|db| {
        for (version, revision) in seen {
            if known_version(db, *version)?.0.revision != *revision {
                return Err(Changed.into());
            }
        }
        for (version, _) in seen {
            let revision = known_version(db, *version)?.0.revision;
            approve(db, *version, revision, now)?;
        }
        Ok(())
    })
}

/// The user's yes in Davandi to one post by an agent. It counts only for the text the user saw, so
/// it fails if the agent changed it meanwhile.
pub fn approve(db: &Db, version: i64, seen: i64, now: DateTime<Utc>) -> Result<Post> {
    db.all_or_nothing(|db| {
        let (post, v) = known_version(db, version)?;
        if post.revision != seen {
            return Err(Changed.into());
        }
        ensure!(
            v.status == Status::Waiting,
            "This post isn't waiting for a yes any more."
        );
        let problems = format_of(&v)?.problems(&v.draft);
        ensure!(problems.is_empty(), "{}", problems.join(" "));
        let when = match &v.due_at {
            Some(at) => When::At(at.parse()?),
            None => When::Now,
        };
        let account = account_key(db, &v.draft, when)?;
        check_week(
            db,
            &account,
            Some(version),
            if let When::At(at) = when { at } else { now },
            parts(&v),
        )?;
        let at = stamp(now);
        ensure!(
            v.due_at.as_ref().is_none_or(|due| *due > at),
            "Its time has passed. Pick a later one."
        );
        db.set_status(
            version,
            Status::Scheduled,
            v.due_at.as_deref().or(Some(&at)),
            None,
        )?;
        let yes = Yes {
            place: HERE,
            at: &at,
            words: None,
            account: &account,
        };
        db.set_destination(version, &account)?;
        db.set_approved(version, Some(yes))?;
        db.touch_post(post.id, &stamp(now))?;
        known(db, post.id)
    })
}

/// Back to a draft, with everything in it kept. Anyone may do this, because it only keeps a post
/// from going out. `why` is shown with it.
pub fn unschedule(db: &Db, version: i64, why: Option<&str>, now: DateTime<Utc>) -> Result<Post> {
    db.all_or_nothing(|db| {
        let (post, v) = known_version(db, version)?;
        not_out(&v)?;
        ensure!(
            v.status != Status::Failed,
            "Check the failed post in Davandi before retrying."
        );
        db.set_status(version, Status::Draft, None, why)?;
        db.set_approved(version, None)?;
        db.touch_post(post.id, &stamp(now))?;
        known(db, post.id)
    })
}

/// Deletes it from Davandi. What is already out stays out. Answers with what is left of the post.
pub fn delete(db: &Db, who: Who, version: i64, now: DateTime<Utc>) -> Result<Option<Post>> {
    db.all_or_nothing(|db| {
        let (post, v) = known_version(db, version)?;
        ensure!(v.status != Status::Sending, "This is going out right now.");
        if let Who::Agent(_) = who {
            ensure!(
                post.author.is_some(),
                "The user wrote this post themselves, so only they can delete it."
            );
            not_out(&v)?;
            ensure!(
                !v.approved,
                "The user approved this one. Take it off the schedule first, if they asked for that."
            );
        }
        db.delete_version(version)?;
        if post.versions.len() == 1 {
            db.delete_post(post.id)?;
            return Ok(None);
        }
        db.touch_post(post.id, &stamp(now))?;
        known(db, post.id).map(Some)
    })
}

pub fn known(db: &Db, id: i64) -> Result<Post> {
    db.post(id)?.context("Davandi has no such post.")
}

fn known_version(db: &Db, id: i64) -> Result<(Post, Version)> {
    let post = db.post_of(id)?.context("Davandi has no such post.")?;
    let v = post.versions.iter().find(|v| v.id == id).cloned();
    Ok((post, v.context("Davandi has no such post.")?))
}

fn format_of(v: &Version) -> Result<&'static Format> {
    formats::find(&v.draft.platform, &v.draft.format).context("Davandi doesn't know this format.")
}

fn not_out(v: &Version) -> Result<()> {
    ensure!(v.sent_at.is_none(), "This post is already out.");
    match v.status {
        Status::Sending => bail!("This is going out right now."),
        Status::Sent | Status::Partly => bail!("This is already out, so it can't be changed here."),
        _ => Ok(()),
    }
}

// ---- Going out ----

/// Sends what is due. Everything else that has reached its time is marked, with the reason, and
/// nothing is ever sent late or twice.
///
/// A picture or a video can take longer than a post may be late, so a post with one is sent on a
/// thread of its own. Answers with those. Only a test waits for them.
pub fn send_due(
    db: &Arc<Mutex<Db>>,
    outlets: &[Arc<dyn Outlet>],
    clock: impl Fn() -> DateTime<Utc>,
) -> Result<Vec<JoinHandle<()>>> {
    let mut going = Vec::new();
    // Claim only the next item, because sending the one before it takes time too.
    loop {
        let next = lock(db).all_or_nothing(|db| {
            let now = clock();
            let Some(v) = db.next_due(&stamp(now))? else {
                return Ok(None);
            };
            let format = format_of(&v)?;
            let outlet = outlets.iter().find(|p| {
                p.platform() == v.draft.platform
                    && !p.account_key().is_empty()
                    && v.approved_account.as_deref() == Some(p.account_key())
                    && v.draft.account == p.account_key()
            });
            let due = v.due_at.as_deref();
            let late = due
                .and_then(|s| s.parse::<DateTime<Utc>>().ok())
                .is_none_or(|t| now - t > Duration::minutes(LATE_MIN));
            let problems = format.problems(&v.draft);
            if v.sent_at.is_some() {
                db.set_status(
                    v.id,
                    Status::Partly,
                    due,
                    Some("The post is out. Check its comments."),
                )?;
            } else if let Err(e) = ensure_active(db, &v.draft.platform, &v.draft.account) {
                db.set_status(v.id, Status::Missed, due, Some(&e.to_string()))?;
                db.set_approved(v.id, None)?;
            } else if v.status == Status::Waiting || !v.approved {
                db.set_status(
                    v.id,
                    Status::Missed,
                    due,
                    Some("It was still waiting for your yes at that time."),
                )?;
            } else if late {
                db.set_status(
                    v.id,
                    Status::Missed,
                    due,
                    Some(&format!(
                        "Davandi couldn't send this within {LATE_MIN} minutes of its time."
                    )),
                )?;
            } else if !problems.is_empty() {
                db.set_status(v.id, Status::Missed, due, Some(&problems.join(" ")))?;
            } else if let Some(p) = outlet {
                if let Err(e) = check_week(db, &v.draft.account, Some(v.id), now, parts(&v)) {
                    db.set_status(v.id, Status::Missed, due, Some(&e.to_string()))?;
                    db.set_approved(v.id, None)?;
                    return Ok(Some((v, None)));
                }
                for _ in 0..parts(&v) {
                    db.record_action(&v.draft.account, now.timestamp())?;
                }
                db.set_status(v.id, Status::Sending, due, None)?;
                return Ok(Some((v, Some((format, p)))));
            } else if outlets.iter().any(|p| p.platform() == v.draft.platform)
                && !still_its(db, &v)?
            {
                db.set_approved(v.id, None)?;
                db.set_status(
                    v.id,
                    Status::Waiting,
                    None,
                    Some("The account changed. Review before sending."),
                )?;
            } else {
                let why = format!(
                    "{} isn't connected, so it didn't go out.",
                    format.platform_name
                );
                db.set_status(v.id, Status::Missed, due, Some(&why))?;
            }
            Ok(Some((v, None)))
        })?;
        match next {
            None => return Ok(going),
            Some((v, Some((format, outlet))))
                if v.draft.media.is_some() || !v.draft.image_url.is_empty() =>
            {
                let (db, outlet) = (Arc::clone(db), Arc::clone(outlet));
                going.push(std::thread::spawn(move || {
                    if let Err(e) = send(&db, &v, format, outlet.as_ref(), Began::now()) {
                        eprintln!("What became of a post wasn't written down: {e:#}");
                    }
                }));
            }
            Some((v, Some((format, outlet)))) => {
                send(db, &v, format, outlet.as_ref(), Began::now())?
            }
            Some((_, None)) => {}
        }
    }
}

/// Whether the account that got the yes is still there, even if its login has ended.
fn still_its(db: &Db, v: &Version) -> Result<bool> {
    let yes = v.approved_account.as_deref() == Some(&v.draft.account);
    Ok(yes && connected(db, &v.draft)?)
}

fn connected(db: &Db, d: &Draft) -> Result<bool> {
    let accounts = platforms::accounts(db, &d.platform)?;
    Ok(accounts.iter().any(|a| a.account.key == d.account))
}

/// When a send began, on two clocks. The second one stands still while the computer sleeps.
struct Began(SystemTime, Instant);

impl Began {
    fn now() -> Self {
        Self(SystemTime::now(), Instant::now())
    }
    fn slept(&self) -> std::time::Duration {
        let passed = self.0.elapsed().unwrap_or_default();
        passed.saturating_sub(self.1.elapsed())
    }
}

/// An upload can take hours. So this is looked at once more before the post becomes public.
fn may_go_out(db: &Db, d: &Draft, began: &Began) -> Result<()> {
    ensure_active(db, &d.platform, &d.account)?;
    ensure!(
        connected(db, d)?,
        "This account was disconnected before the post was out."
    );
    ensure!(
        began.slept().as_secs() / 60 < LATE_MIN as u64,
        "This computer went to sleep before the post was out, and Davandi sends nothing late."
    );
    Ok(())
}

fn send(
    db: &Mutex<Db>,
    v: &Version,
    format: &Format,
    outlet: &dyn Outlet,
    began: Began,
) -> Result<()> {
    let due = v.due_at.as_deref();
    let active = || ensure_active(&lock(db), &v.draft.platform, &v.draft.account);
    let missed = |why: &str| {
        note_down(db, |db| {
            db.set_approved(v.id, None)?;
            db.set_status(v.id, Status::Missed, due, Some(why))
        })
    };
    if let Err(e) = active() {
        return missed(&e.to_string());
    }
    let last = RefCell::new(None);
    let may = || {
        let answer = may_go_out(&lock(db), &v.draft, &began);
        last.replace(Some(answer.as_ref().map_err(ToString::to_string).copied()));
        answer
    };
    let sent = match outlet.post(&v.draft, &may) {
        Ok(sent) => sent,
        Err(e) => {
            let why = format!("{e:#}");
            return match last.take() {
                // Only the step that makes it public leaves open whether it's out.
                Some(Ok(())) => note_down(db, |db| {
                    db.set_status(v.id, Status::Failed, due, Some(&why))
                }),
                Some(Err(held)) => missed(&held),
                None => missed(&why),
            };
        }
    };
    let out = stamp(Utc::now());
    note_down(db, |db| {
        db.record_sent(v.id, sent.url.as_deref(), &out, Some(&sent.id))
    })?;
    let mut after = sent.id;
    let mut missing: Vec<String> = sent.note.into_iter().collect();
    let mut comments = format
        .comments_of(&v.draft)
        .zip(["first", "second", "third"]);
    while let Some((text, nth)) = comments.next() {
        match active().and_then(|()| outlet.comment(&after, text)) {
            Ok(id) => after = id,
            Err(e) => {
                missing.push(format!(
                    "The post is out, but the {nth} comment isn't. {e:#}"
                ));
                if comments.next().is_some() {
                    missing.push("What follows it wasn't sent either.".into());
                }
                break;
            }
        }
    }
    let (status, why) = match missing.is_empty() {
        true => (Status::Sent, None),
        false => (Status::Partly, Some(missing.join(" "))),
    };
    note_down(db, |db| db.set_status(v.id, status, due, why.as_deref()))
}

/// What became of a post has to be written down, even while an agent's program keeps the database
/// busy. Between two tries nothing here waits for it.
fn note_down(db: &Mutex<Db>, write: impl Fn(&Db) -> Result<()>) -> Result<()> {
    let pause = std::time::Duration::from_millis(if cfg!(test) { 1 } else { 1000 });
    for _ in 0..60 {
        if lock(db).all_or_nothing(&write).is_ok() {
            return Ok(());
        }
        std::thread::sleep(pause);
    }
    lock(db).all_or_nothing(write)
}

/// After a crash nobody knows whether these went out, so Davandi doesn't guess.
pub fn recover(db: &Db) -> Result<()> {
    db.fail_unfinished()
}

pub(crate) fn stamp(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sent;

    const INDIA: i32 = 330;
    const CLAUDE: Who = Who::Agent("Claude");

    fn connected_db() -> Db {
        let db = Db::in_memory();
        for platform in ["linkedin", "threads", "x", "bluesky", "youtube"] {
            db.set_meta(
                &platforms::place(platform),
                Some(r#"{"name":"Test","key":"example"}"#),
            )
            .unwrap();
        }
        db
    }

    fn at(t: &str) -> DateTime<Utc> {
        t.parse().unwrap()
    }
    fn now() -> DateTime<Utc> {
        at("2026-12-27T10:00:00Z")
    }
    fn draft(platform: &str, text: &str) -> Draft {
        Draft {
            platform: platform.into(),
            format: "post".into(),
            text: text.into(),
            comments: vec!["one".into(), " ".into(), "three".into()],
            ..Default::default()
        }
    }
    fn plan(db: &Db, who: Who, time: &str) -> Result<Post> {
        let p = save(db, who, None, None, &[draft("linkedin", "Hello")], now())?;
        let when = When::At(at(time));
        schedule(db, who, p.versions[0].id, when, None, now(), INDIA)
    }
    fn status(db: &Db, post: i64) -> Status {
        known(db, post).unwrap().versions[0].status
    }

    #[derive(Default)]
    struct Fake {
        said: Arc<Mutex<Vec<String>>>,
        key: Option<&'static str>,
        refuse: &'static str,
    }
    impl Outlet for Fake {
        fn platform(&self) -> &'static str {
            "linkedin"
        }
        fn account_key(&self) -> &str {
            self.key.unwrap_or("example")
        }
        fn post(&self, d: &Draft, may: &dyn Fn() -> Result<()>) -> Result<Sent> {
            ensure!(self.refuse != "upload", "The picture didn't arrive.");
            may()?;
            ensure!(self.refuse != "post", "No.");
            lock(&self.said).push(d.text.clone());
            Ok(Sent {
                id: "7".into(),
                url: Some("https://example.com/7".into()),
                note: (self.refuse == "cover").then(|| "The cover isn't on it.".into()),
            })
        }
        fn comment(&self, after: &str, text: &str) -> Result<String> {
            ensure!(self.refuse != text, "No.");
            lock(&self.said).push(format!("{after} {text}"));
            Ok(format!("{after}+"))
        }
    }

    #[test]
    fn a_yes_counts_for_what_was_seen_and_says_where_it_was_given() {
        let db = connected_db();
        let mine = plan(&db, Who::User, "2026-12-28T04:00:00Z").unwrap();
        assert_eq!(mine.versions[0].status, Status::Scheduled);
        assert_eq!(mine.versions[0].approved_in.as_deref(), Some("Davandi"));
        let theirs = plan(&db, CLAUDE, "2026-12-28T04:00:00Z").unwrap();
        assert_eq!(theirs.versions[0].status, Status::Waiting);
        assert_eq!(theirs.author.as_deref(), Some("Claude"));

        // The user said yes in the chat, and the agent passed that on.
        let v = theirs.versions[0].id;
        let when = When::At(at("2026-12-28T04:00:00Z"));
        let ok = schedule(
            &db,
            CLAUDE,
            v,
            when,
            Some(" yes, all of them "),
            now(),
            INDIA,
        )
        .unwrap();
        let yes = &ok.versions[0];
        assert_eq!(yes.status, Status::Scheduled);
        assert_eq!(yes.approved_in.as_deref(), Some("Claude"));
        assert_eq!(yes.approved_words.as_deref(), Some("yes, all of them"));
        assert_eq!(yes.approved_at.as_deref(), Some("2026-12-27T10:00:00Z"));
        let still = schedule(&db, CLAUDE, v, when, None, now(), INDIA).unwrap();
        assert!(still.versions[0].approved, "asking again changes nothing");

        // Another text or another time needs another yes.
        let new = [draft("linkedin", "Better")];
        let edit = |p: &Post, who| save(&db, who, Some(p.id), Some(p.revision), &new, now());
        let edited = edit(&ok, CLAUDE).unwrap();
        assert_eq!(edited.versions[0].status, Status::Waiting);
        assert!(!edited.versions[0].approved && edited.versions[0].approved_words.is_none());
        assert!(
            approve(&db, v, ok.revision, now())
                .unwrap_err()
                .is::<Changed>(),
            "a yes is only for what was seen"
        );
        let ok = approve(&db, v, edited.revision, now()).unwrap();
        assert_eq!(ok.versions[0].approved_in.as_deref(), Some("Davandi"));
        let later = When::At(at("2026-12-29T04:00:00Z"));
        let moved = schedule(&db, CLAUDE, v, later, None, now(), INDIA).unwrap();
        assert_eq!(moved.versions[0].status, Status::Waiting);
        assert!(!moved.versions[0].approved);

        // What the user wrote stays theirs. An agent can only pass on their yes to it.
        let m = mine.versions[0].id;
        for r in [
            edit(&mine, CLAUDE).map(|_| ()),
            delete(&db, CLAUDE, m, now()).map(|_| ()),
            schedule(&db, CLAUDE, m, later, None, now(), INDIA).map(|_| ()),
        ] {
            assert!(r.unwrap_err().to_string().contains("user"));
        }
        let p = schedule(
            &db,
            CLAUDE,
            m,
            later,
            Some("move it to Tuesday"),
            now(),
            INDIA,
        )
        .unwrap();
        assert_eq!(p.versions[0].approved_in.as_deref(), Some("Claude"));
    }

    #[test]
    fn only_a_yes_in_davandi_counts_if_the_user_wants_that() {
        let db = connected_db();
        let say = |only_here| {
            let daily = None;
            set_limits(&db, &Limits { only_here, daily }).unwrap();
        };
        let p = save(
            &db,
            CLAUDE,
            None,
            None,
            &[draft("linkedin", "Hello")],
            now(),
        )
        .unwrap();
        let v = p.versions[0].id;
        let when = When::At(at("2026-12-28T04:00:00Z"));
        let go = || schedule(&db, CLAUDE, v, when, Some("yes"), now(), INDIA).unwrap();
        assert_eq!(go().versions[0].status, Status::Scheduled);
        let mine = plan(&db, Who::User, "2026-12-28T04:00:00Z").unwrap();
        say(true);
        assert_eq!(status(&db, p.id), Status::Waiting, "held back from now on");
        assert_eq!(status(&db, mine.id), Status::Scheduled);
        assert_eq!(go().versions[0].status, Status::Waiting);
        say(false);
        assert_eq!(go().versions[0].status, Status::Scheduled);
    }

    #[test]
    fn at_once_means_as_soon_as_there_is_a_yes() {
        let db = Arc::new(Mutex::new(connected_db()));
        let p = save(
            &lock(&db),
            CLAUDE,
            None,
            None,
            &[draft("linkedin", "Hello")],
            now(),
        )
        .unwrap();
        let v = p.versions[0].id;
        let p = schedule(&lock(&db), CLAUDE, v, When::Now, None, now(), INDIA).unwrap();
        assert_eq!(
            (p.versions[0].status, &p.versions[0].due_at),
            (Status::Waiting, &None)
        );
        let fake = Fake::default();
        let said = Arc::clone(&fake.said);
        let all: [Arc<dyn Outlet>; 1] = [Arc::new(fake)];
        let hours_later = at("2026-12-27T15:00:00Z");
        send_due(&db, &all, || hours_later).unwrap();
        assert_eq!(
            status(&lock(&db), p.id),
            Status::Waiting,
            "it has no time to miss"
        );
        approve(&lock(&db), v, p.revision, hours_later).unwrap();
        send_due(&db, &all, || hours_later).unwrap();
        assert_eq!(status(&lock(&db), p.id), Status::Sent);
        assert_eq!(lock(&said).len(), 3);
    }

    #[test]
    fn a_month_of_posts_goes_into_the_schedule_in_one_go() {
        let db = connected_db();
        let first = at("2026-12-28T04:00:00Z");
        let mut seen = Vec::new();
        for day in 0..30 {
            let p = plan(&db, CLAUDE, &stamp(first + Duration::days(day))).unwrap();
            assert_eq!(p.versions[0].status, Status::Waiting);
            seen.push((p.versions[0].id, p.revision));
        }
        let mut stale = seen.clone();
        stale[29].1 += 1;
        assert!(approve_all(&db, &stale, now()).unwrap_err().is::<Changed>());
        assert_eq!(status(&db, 1), Status::Waiting, "all of them or none");
        approve_all(&db, &seen, now()).unwrap();
        assert!((1..=30).all(|id| status(&db, id) == Status::Scheduled));
        // And years ahead works as well.
        plan(&db, CLAUDE, "2029-01-01T04:00:00Z").unwrap();
    }

    #[test]
    fn the_daily_limit_counts_the_day_it_goes_out_and_only_agents() {
        let db = connected_db();
        let daily = |daily| {
            let only_here = false;
            set_limits(&db, &Limits { only_here, daily }).unwrap();
        };
        daily(Some(2));
        plan(&db, Who::User, "2026-12-28T05:00:00Z").unwrap();
        // 18:29 UTC is still the 28th in India, and 18:31 is the 29th.
        let first = plan(&db, CLAUDE, "2026-12-28T18:29:00Z").unwrap();
        plan(&db, CLAUDE, "2026-12-28T05:00:00Z").unwrap();
        let no = plan(&db, Who::Agent("Codex"), "2026-12-28T06:00:00Z").unwrap_err();
        assert!(
            no.to_string().contains("limit for agents is 2 a day"),
            "{no}"
        );
        plan(&db, CLAUDE, "2026-12-28T18:31:00Z").unwrap();
        // Moving one within its own day isn't one more.
        let when = When::At(at("2026-12-28T07:00:00Z"));
        schedule(&db, CLAUDE, first.versions[0].id, when, None, now(), INDIA).unwrap();
        // One that waits to go out at once counts for today.
        for n in 0..3 {
            let p = save(&db, CLAUDE, None, None, &[draft("linkedin", "x")], now()).unwrap();
            let r = schedule(&db, CLAUDE, p.versions[0].id, When::Now, None, now(), INDIA);
            assert_eq!(r.is_ok(), n < 2);
        }
        daily(None);
        for _ in 0..20 {
            plan(&db, CLAUDE, "2026-12-28T06:00:00Z").unwrap();
        }
    }

    #[test]
    fn paused_account_blocks_every_approval_and_misses_elapsed_slots_on_resume() -> Result<()> {
        let db = connected_db();
        let account = Some(("linkedin", "example"));
        let waiting = plan(&db, CLAUDE, "2026-12-27T14:00:00Z")?;
        let due = plan(&db, Who::User, "2026-12-27T11:00:00Z")?;
        let later = plan(&db, Who::User, "2026-12-27T12:00:00Z")?;
        set_paused(&db, account, true, now())?;
        assert!(set_paused(&db, Some(("linkedin", "unknown")), true, now()).is_err());
        assert!(plan(&db, Who::User, "2026-12-27T12:00:00Z").is_err());
        assert!(plan(&db, Who::File("Agent"), "2026-12-27T12:00:00Z").is_err());
        let id = waiting.versions[0].id;
        assert!(schedule(&db, CLAUDE, id, When::Now, Some("yes"), now(), INDIA).is_err());
        assert!(approve_all(&db, &[(id, waiting.revision)], now()).is_err());
        ensure_active(&db, "threads", "example")?;
        set_paused(&db, None, true, now())?;
        assert!(ensure_active(&db, "threads", "example").is_err());
        set_paused(&db, None, false, now())?;
        assert!(ensure_active(&db, "linkedin", "example").is_err());
        let resume = at("2026-12-27T11:00:01Z");
        set_paused(&db, account, false, resume)?;
        assert_eq!(status(&db, due.id), Status::Missed);
        assert!(!known(&db, due.id)?.versions[0].approved);
        assert_eq!(status(&db, later.id), Status::Scheduled);
        approve(&db, id, waiting.revision, resume)?;
        let db = Arc::new(Mutex::new(db));
        let outlet = Fake::default();
        let said = Arc::clone(&outlet.said);
        let outlets: [Arc<dyn Outlet>; 1] = [Arc::new(outlet)];
        send_due(&db, &outlets, || resume)?;
        assert!(lock(&said).is_empty());
        send_due(&db, &outlets, || at("2026-12-27T12:00:00Z"))?;
        assert_eq!(lock(&said).len(), 3);
        Ok(())
    }

    #[test]
    fn dispatch_checks_pauses_after_approval_and_fails_closed_on_unreadable_metadata() -> Result<()>
    {
        for damaged in [false, true] {
            let db = connected_db();
            let post = plan(&db, Who::User, "2026-12-27T11:00:00Z")?;
            if damaged {
                db.set_meta("posting_pauses", Some("{}"))?;
            } else {
                set_paused(&db, Some(("linkedin", "example")), true, now())?;
            }
            let db = Arc::new(Mutex::new(db));
            let outlet = Fake::default();
            let said = Arc::clone(&outlet.said);
            send_due(&db, &[Arc::new(outlet)], || at("2026-12-27T11:00:00Z"))?;
            assert!(lock(&said).is_empty());
            assert_eq!(status(&lock(&db), post.id), Status::Missed);
            assert!(!known(&lock(&db), post.id)?.versions[0].approved);
        }
        Ok(())
    }

    #[test]
    fn sends_once_with_its_comments_in_order() {
        let db = Arc::new(Mutex::new(connected_db()));
        let p = plan(&lock(&db), Who::User, "2026-12-27T11:00:00Z").unwrap();
        let fake = Fake::default();
        let said = Arc::clone(&fake.said);
        let all: [Arc<dyn Outlet>; 1] = [Arc::new(fake)];
        send_due(&db, &all, || at("2026-12-27T10:59:59Z")).unwrap();
        assert!(lock(&said).is_empty(), "never early");
        for _ in 0..3 {
            send_due(&db, &all, || at("2026-12-27T11:00:05Z")).unwrap();
        }
        assert_eq!(*lock(&said), ["Hello", "7 one", "7+ three"]);
        let done = known(&lock(&db), p.id).unwrap();
        assert_eq!(done.versions[0].status, Status::Sent);
        assert_eq!(
            done.versions[0].url.as_deref(),
            Some("https://example.com/7")
        );
        assert!(
            schedule(
                &lock(&db),
                Who::User,
                p.versions[0].id,
                When::At(at("2026-12-28T11:00:00Z")),
                None,
                now(),
                0
            )
            .is_err()
        );
    }

    #[test]
    fn what_did_not_go_out_never_reads_as_sent() {
        let run = |who, refuse: &'static str, connected: bool, when: &str| {
            let db = Arc::new(Mutex::new(connected_db()));
            let p = plan(&lock(&db), who, "2026-12-27T11:00:00Z").unwrap();
            let fake = Fake {
                refuse,
                ..Default::default()
            };
            let all: Vec<Arc<dyn Outlet>> = if connected {
                vec![Arc::new(fake)]
            } else {
                vec![]
            };
            send_due(&db, &all, || at(when)).unwrap();
            let v = known(&lock(&db), p.id).unwrap().versions[0].clone();
            (v.status, v.problem.unwrap_or_default())
        };
        let soon = "2026-12-27T11:00:05Z";
        let (s, why) = run(Who::User, "", false, soon);
        assert!(s == Status::Missed && why.contains("LinkedIn isn't connected"));
        let (s, why) = run(Who::User, "", true, "2026-12-27T11:11:00Z");
        assert!(s == Status::Missed && why.contains("within 10 minutes"));
        let (s, why) = run(CLAUDE, "", true, soon);
        assert!(s == Status::Missed && why.contains("waiting for your yes"));
        let (s, why) = run(Who::User, "upload", true, soon);
        assert_eq!((s, &*why), (Status::Missed, "The picture didn't arrive."));
        assert_eq!(run(Who::User, "post", true, soon).0, Status::Failed);
        let (s, why) = run(Who::User, "three", true, soon);
        assert!(s == Status::Partly && why.ends_with("the second comment isn't. No."));
        let (s, why) = run(Who::User, "one", true, soon);
        assert!(s == Status::Partly && why.contains("first comment"));
        assert!(why.ends_with("What follows it wasn't sent either."));
        let (s, why) = run(Who::User, "cover", true, soon);
        assert_eq!((s, &*why), (Status::Partly, "The cover isn't on it."));
        assert_eq!(run(Who::User, "", true, soon).0, Status::Sent);
    }

    /// An upload during which something happens.
    struct Meanwhile<'a>(&'a Mutex<Db>, fn(&Db) -> Result<()>);
    impl Outlet for Meanwhile<'_> {
        fn platform(&self) -> &'static str {
            "linkedin"
        }
        fn account_key(&self) -> &str {
            "example"
        }
        fn post(&self, _: &Draft, may: &dyn Fn() -> Result<()>) -> Result<Sent> {
            (self.1)(&lock(self.0))?;
            // A platform's module can put its own words on whatever went wrong.
            may().map_err(|_| anyhow::anyhow!("Look there."))?;
            bail!("No answer came. Look there.")
        }
        fn comment(&self, _: &str, _: &str) -> Result<String> {
            bail!("No.")
        }
    }

    #[test]
    fn looks_once_more_before_it_becomes_public() {
        let run = |meanwhile: fn(&Db) -> Result<()>, asleep_min: u64| {
            let db = Mutex::new(connected_db());
            let p = plan(&lock(&db), Who::User, "2026-12-27T11:00:00Z").unwrap();
            let v = &p.versions[0];
            let asleep = std::time::Duration::from_secs(asleep_min * 60);
            let began = Began(SystemTime::now() - asleep, Instant::now());
            let outlet = Meanwhile(&db, meanwhile);
            send(&db, v, format_of(v).unwrap(), &outlet, began).unwrap();
            let v = known(&lock(&db), p.id).unwrap().versions[0].clone();
            (v.status, v.approved, v.problem.unwrap())
        };
        let (s, _, why) = run(|_| Ok(()), 9);
        assert!(s == Status::Failed && why.starts_with("No answer came"));
        type Case = (fn(&Db) -> Result<()>, u64, &'static str);
        let cases: [Case; 3] = [
            (|_| Ok(()), 11, "to sleep"),
            (|db| set_paused(db, None, true, now()), 0, "paused"),
            (
                |db| db.set_meta(&platforms::place("linkedin"), None),
                0,
                "disconnected",
            ),
        ];
        for (meanwhile, asleep, said) in cases {
            let (s, approved, why) = run(meanwhile, asleep);
            assert!(s == Status::Missed && !approved, "{said}");
            assert!(why.contains(said), "{why}");
        }
    }

    #[test]
    fn a_busy_database_never_loses_what_became_of_a_post() {
        let db = Mutex::new(connected_db());
        let tries = std::cell::Cell::new(0);
        note_down(&db, |db| {
            db.set_meta("sent", Some("yes"))?;
            tries.set(tries.get() + 1);
            ensure!(tries.get() > 3, "The database is locked.");
            db.set_meta("tries", Some(&tries.get().to_string()))
        })
        .unwrap();
        assert_eq!(lock(&db).meta("tries").unwrap().as_deref(), Some("4"));
        let full = note_down(&db, |db| {
            db.set_meta("sent", None)?;
            bail!("The disk is full.")
        });
        assert_eq!(full.unwrap_err().to_string(), "The disk is full.");
        assert_eq!(lock(&db).meta("sent").unwrap().as_deref(), Some("yes"));
    }

    #[test]
    fn a_crash_while_sending_is_not_tried_again() {
        let db = Arc::new(Mutex::new(connected_db()));
        let p = plan(&lock(&db), Who::User, "2026-12-27T11:00:00Z").unwrap();
        lock(&db)
            .set_status(
                p.versions[0].id,
                Status::Sending,
                Some("2026-12-27T11:00:00Z"),
                None,
            )
            .unwrap();
        recover(&lock(&db)).unwrap();
        let fake = Fake::default();
        let said = Arc::clone(&fake.said);
        send_due(&db, &[Arc::new(fake) as Arc<dyn Outlet>], || {
            at("2026-12-27T11:01:00Z")
        })
        .unwrap();
        assert!(lock(&said).is_empty());
        let db = lock(&db);
        assert_eq!(status(&db, p.id), Status::Failed);
        let id = p.versions[0].id;
        assert!(schedule(&db, CLAUDE, id, When::Now, Some("yes"), now(), INDIA).is_err());
        assert!(unschedule(&db, id, None, now()).is_err());
        let edited = save(
            &db,
            Who::User,
            Some(p.id),
            Some(p.revision),
            &[draft("linkedin", "Changed")],
            now(),
        )
        .unwrap();
        assert_eq!(edited.versions[0].status, Status::Failed);
    }

    #[test]
    fn an_approval_uses_the_selected_login_even_if_another_one_comes_first() {
        let db = connected_db();
        db.set_meta(
            &platforms::others("linkedin"),
            Some(r#"[{"key":"second","name":"Studio"}]"#),
        )
        .unwrap();
        let mut d = draft("linkedin", "Studio text");
        let post = save(&db, Who::User, None, None, &[d.clone()], now()).unwrap();
        assert!(
            schedule(
                &db,
                Who::User,
                post.versions[0].id,
                When::Now,
                None,
                now(),
                0
            )
            .is_err()
        );
        d.account = "second".into();
        let p = save(
            &db,
            Who::User,
            Some(post.id),
            Some(post.revision),
            &[d],
            now(),
        )
        .unwrap();
        schedule(&db, Who::User, p.versions[0].id, When::Now, None, now(), 0).unwrap();
        db.hold_for_account_disconnect("linkedin", "example")
            .unwrap();
        let db = Arc::new(Mutex::new(db));
        let first = Fake::default();
        let second = Fake {
            key: Some("second"),
            ..Default::default()
        };
        let wrong = Arc::clone(&first.said);
        let right = Arc::clone(&second.said);
        send_due(&db, &[Arc::new(first), Arc::new(second)], now).unwrap();
        assert!(lock(&wrong).is_empty());
        assert_eq!(lock(&right)[0], "Studio text");
    }

    /// The other account still works, and that one didn't get the yes.
    #[test]
    fn an_ended_login_keeps_the_time_of_its_post() {
        let db = connected_db();
        let others = |problem: &str| {
            let list = format!(r#"[{{"key":"second","name":"Studio"{problem}}}]"#);
            db.set_meta(&platforms::others("linkedin"), Some(&list))
                .unwrap();
        };
        others("");
        let mut d = draft("linkedin", "Studio text");
        d.account = "second".into();
        let p = save(&db, Who::User, None, None, &[d], now()).unwrap();
        let id = p.versions[0].id;
        schedule(&db, Who::User, id, When::Now, None, now(), 0).unwrap();
        others(r#","problem":"It has ended.""#);
        let db = Arc::new(Mutex::new(db));
        send_due(&db, &[Arc::new(Fake::default()) as Arc<dyn Outlet>], now).unwrap();
        let v = known(&lock(&db), p.id).unwrap().versions[0].clone();
        assert_eq!(v.status, Status::Missed);
        assert!(v.due_at.is_some() && v.problem.unwrap().contains("isn't connected"));
    }

    #[test]
    fn a_review_belongs_to_the_account_and_text_that_were_shown() {
        let db = connected_db();
        let p = plan(&db, Who::User, "2026-12-27T11:00:00Z").unwrap();
        let id = p.versions[0].id;
        assert_eq!(review(&db, id, p.revision, "example").unwrap(), p.id);
        assert!(review(&db, id, p.revision, "other").is_err());
        let edited = save(
            &db,
            Who::User,
            Some(p.id),
            Some(p.revision),
            &[draft("linkedin", "Edited")],
            now(),
        )
        .unwrap();
        assert_eq!(edited.versions[0].status, Status::Waiting);
        assert!(edited.versions[0].approved_account.is_none());
        assert!(review(&db, id, p.revision, "example").is_err());
        let approved = approve(&db, id, edited.revision, now()).unwrap();
        db.hold_for_account_disconnect("linkedin", "example")
            .unwrap();
        assert!(review(&db, id, approved.revision, "example").is_err());
        assert_eq!(status(&db, p.id), Status::Waiting);
    }

    #[test]
    fn changed_destinations_and_late_posts_are_not_sent() {
        let db = Arc::new(Mutex::new(connected_db()));
        let plan_one = || plan(&lock(&db), Who::User, "2026-12-27T11:00:00Z").unwrap();
        let changed = plan_one();
        lock(&db)
            .set_approved(
                changed.versions[0].id,
                Some(Yes {
                    account: "other",
                    place: HERE,
                    at: &stamp(now()),
                    words: None,
                }),
            )
            .unwrap();
        let first = plan_one();
        let last = plan_one();
        let fake = Fake::default();
        let said = Arc::clone(&fake.said);
        send_due(&db, &[Arc::new(fake)], || {
            if lock(&said).is_empty() {
                at("2026-12-27T11:00:00Z")
            } else {
                at("2026-12-27T11:10:01Z")
            }
        })
        .unwrap();
        let db = lock(&db);
        assert_eq!(status(&db, changed.id), Status::Waiting);
        assert_eq!(status(&db, first.id), Status::Sent);
        assert_eq!(status(&db, last.id), Status::Missed);
    }

    /// An upload that ends when the test says so.
    struct Slow(Mutex<std::sync::mpsc::Receiver<()>>);
    impl Outlet for Slow {
        fn platform(&self) -> &'static str {
            "youtube"
        }
        fn account_key(&self) -> &str {
            "example"
        }
        fn post(&self, _: &Draft, may: &dyn Fn() -> Result<()>) -> Result<Sent> {
            lock(&self.0).recv()?;
            may()?;
            Ok(Sent {
                id: "v".into(),
                url: None,
                note: None,
            })
        }
        fn comment(&self, _: &str, _: &str) -> Result<String> {
            bail!("No.")
        }
    }

    #[test]
    fn a_long_video_holds_up_no_other_post() {
        let db = Arc::new(Mutex::new(connected_db()));
        let mut film = draft("youtube", "How it works");
        film.format = "video".into();
        film.title = "A tour".into();
        film.comments.clear();
        film.media = Some("tour.mp4".into());
        film.extra.visibility = "unlisted".into();
        film.extra.made_for_kids = Some(false);
        let (film, post) = {
            let db = lock(&db);
            let time = "2026-12-27T11:00:00Z";
            let film = save(&db, Who::User, None, None, &[film], now()).unwrap();
            let id = film.versions[0].id;
            schedule(&db, Who::User, id, When::At(at(time)), None, now(), INDIA).unwrap();
            (film.id, plan(&db, Who::User, time).unwrap().id)
        };
        let (finish, wait) = std::sync::mpsc::channel();
        let all: [Arc<dyn Outlet>; 2] =
            [Arc::new(Slow(Mutex::new(wait))), Arc::new(Fake::default())];
        let going = send_due(&db, &all, || at("2026-12-27T11:00:05Z")).unwrap();
        assert_eq!(going.len(), 1);
        assert_eq!(status(&lock(&db), film), Status::Sending);
        assert_eq!(status(&lock(&db), post), Status::Sent);
        let later = send_due(&db, &all, || at("2026-12-27T11:30:00Z")).unwrap();
        assert!(later.is_empty(), "it went up twice");
        finish.send(()).unwrap();
        going.into_iter().for_each(|t| t.join().unwrap());
        assert_eq!(status(&lock(&db), film), Status::Sent);
    }

    #[test]
    fn a_crash_after_publication_keeps_the_link_and_blocks_resending() {
        let db = connected_db();
        let p = plan(&db, Who::User, "2026-12-27T11:00:00Z").unwrap();
        let id = p.versions[0].id;
        db.set_status(id, Status::Sending, None, None).unwrap();
        db.set_sent(id, Some("https://example.com/7"), &stamp(now()))
            .unwrap();
        recover(&db).unwrap();
        let (_, v) = known_version(&db, id).unwrap();
        assert_eq!(v.status, Status::Partly);
        assert_eq!(v.url.as_deref(), Some("https://example.com/7"));
        assert!(schedule(&db, Who::User, id, When::Now, None, now(), INDIA).is_err());
    }

    #[test]
    fn nobody_overwrites_a_change_they_have_not_seen() {
        let db = connected_db();
        let p = save(
            &db,
            CLAUDE,
            None,
            None,
            &[draft("linkedin", "a"), draft("threads", "b")],
            now(),
        )
        .unwrap();
        save(
            &db,
            Who::User,
            Some(p.id),
            Some(p.revision),
            &[draft("linkedin", "mine")],
            now(),
        )
        .unwrap();
        let late = save(
            &db,
            CLAUDE,
            Some(p.id),
            Some(p.revision),
            &[draft("linkedin", "theirs")],
            now(),
        );
        assert!(late.unwrap_err().is::<Changed>());
        let p = known(&db, p.id).unwrap();
        assert_eq!(
            (
                p.versions[0].draft.text.as_str(),
                p.versions[1].draft.text.as_str()
            ),
            ("mine", "b")
        );
        assert!(
            delete(&db, Who::User, p.versions[0].id, now())
                .unwrap()
                .is_some()
        );
        assert!(
            delete(&db, Who::User, p.versions[1].id, now())
                .unwrap()
                .is_none()
        );
        assert!(db.posts(10).unwrap().is_empty());
    }

    #[test]
    fn says_what_is_missing_before_it_can_be_scheduled() {
        let db = connected_db();
        let mut long = draft("threads", &"x".repeat(501));
        long.comments[1] = "y".repeat(502);
        let p = save(
            &db,
            Who::User,
            None,
            None,
            &[long, draft("instagram", "No picture")],
            now(),
        )
        .unwrap();
        let try_it = |i: usize, t: &str| {
            schedule(
                &db,
                Who::User,
                p.versions[i].id,
                When::At(at(t)),
                None,
                now(),
                0,
            )
            .unwrap_err()
            .to_string()
        };
        assert_eq!(
            try_it(0, "2026-12-28T00:00:00Z"),
            "The text is 1 character too long. The second comment is 2 characters too long."
        );
        assert_eq!(try_it(1, "2026-12-28T00:00:00Z"), "Add a picture.");
        assert!(try_it(1, "2026-12-27T09:00:00Z").contains("passed"));
        let odd = Draft {
            platform: "linkedin".into(),
            format: "story".into(),
            ..Default::default()
        };
        assert!(save(&db, Who::User, None, None, &[odd], now()).is_err());
        assert_eq!(
            db.posts(10).unwrap().len(),
            1,
            "a refused save leaves nothing behind"
        );
    }
    #[test]
    fn outside_usage_blocks_dashboard_agent_approval_and_late_dispatch() -> Result<()> {
        let db = connected_db();
        db.set_meta("agent_accounts", Some(r#"{"one":{"linkedin":"example"}}"#))?;
        db.set_meta("agent_policies", Some(r#"{"one":{"weekly":4}}"#))?;
        let time = "2026-12-29T12:00:00Z";
        let monday = "2026-12-28".parse()?;
        db.set_outside_actions("one", monday, 2)?;
        // The draft and its two follow-ups need three actions.
        assert!(plan(&db, Who::User, time).is_err());
        let waiting = plan(&db, CLAUDE, time)?;
        let id = waiting.versions[0].id;
        assert!(approve(&db, id, waiting.revision, now()).is_err());
        assert!(
            schedule(
                &db,
                CLAUDE,
                id,
                When::At(at(time)),
                Some("yes"),
                now(),
                INDIA
            )
            .is_err()
        );
        db.set_outside_actions("one", monday, 1)?;
        approve(&db, id, waiting.revision, now())?;
        db.set_outside_actions("one", monday, 2)?;
        let db = Arc::new(Mutex::new(db));
        let outlet = Fake::default();
        let sent = Arc::clone(&outlet.said);
        send_due(&db, &[Arc::new(outlet)], || at(time))?;
        assert!(lock(&sent).is_empty());
        assert_eq!(status(&lock(&db), waiting.id), Status::Missed);
        Ok(())
    }

    #[test]
    fn weekly_allowance_groups_accounts_and_counts_followups() -> Result<()> {
        let db = connected_db();
        db.set_meta(
            "agent_accounts",
            Some(r#"{"one":{"linkedin":"example","threads":"other"}}"#),
        )?;
        db.set_meta("agent_policies", Some(r#"{"one":{"weekly":3}}"#))?;
        let planned = plan(&db, Who::User, "2026-12-29T12:00:00Z")?;
        let time = at("2026-12-29T12:00:00Z");
        assert!(check_week(&db, "other", None, time, 1).is_err());
        check_week(&db, "unrelated", None, time, 1)?;
        check_week(&db, "other", None, time + Duration::days(7), 1)?;
        let db = Arc::new(Mutex::new(db));
        send_due(&db, &[Arc::new(Fake::default())], || time)?;
        assert_eq!(status(&lock(&db), planned.id), Status::Sent);
        delete(&lock(&db), Who::User, planned.versions[0].id, time)?;
        assert!(check_week(&lock(&db), "other", None, time, 1).is_err());
        Ok(())
    }

    #[test]
    fn threads_options_persist_and_revoke_approval_on_edit() -> Result<()> {
        let db = connected_db();
        let mut d = draft("threads", "Demo");
        d.topic = "Nature".into();
        d.image_url = "https://example.org/demo.jpg".into();
        let post = save(&db, Who::User, None, None, &[d.clone()], now())?;
        let p = schedule(
            &db,
            Who::User,
            post.versions[0].id,
            When::Now,
            None,
            now(),
            0,
        )?;
        d.account = "example".into();
        assert_eq!(p.versions[0].draft, d);
        d.image_url = "https://example.org/demo.jpg?private=test".into();
        assert!(
            save(
                &db,
                Who::User,
                Some(p.id),
                Some(p.revision),
                &[d.clone()],
                now()
            )
            .is_err()
        );
        assert!(known(&db, p.id)?.versions[0].approved);
        d.image_url = "https://example.org/changed.jpg".into();
        let p = save(&db, Who::User, Some(p.id), Some(p.revision), &[d], now())?;
        assert!(!p.versions[0].approved);
        assert_eq!(p.versions[0].status, Status::Waiting);
        Ok(())
    }
}
