//! Account-scoped previews. Scheduling rechecks the reviewed batch and applies
//! the caller’s usual queue rules in a single transaction.
mod calendar;
mod duplicates;

use crate::routing::Scope;
use crate::sync::Syncer;
use crate::web::{Answer, App, Problem, with_db};
use crate::{accounts, notify, posting_times, posts};
use anyhow::{Context, Result, ensure};
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{post, put};
use axum::{Json, Router};
use calendar::Calendar;
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use davandi_history::db::{Db, Draft, Status};
use davandi_posting::platforms::Shown;
use davandi_posting::queue::{self, Changed, When, Who};
use duplicates::{Candidates, Match};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet, btree_map::Entry};
use std::sync::Arc;

pub fn routes() -> Router<Arc<Syncer>> {
    Router::new()
        .route("/check_duplicates", post(check_duplicates))
        .route("/suggest_schedule", post(suggest_schedule))
        .route("/schedule_plan", put(schedule_plan))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Check {
    /// Platform returned by get_posting_rules.
    platform: String,
    /// Exact account key from get_posting_rules.
    account: String,
    /// Text to check. Empty captions do not match.
    text: String,
    /// Exclude this existing version when editing it.
    version_id: Option<i64>,
}

#[derive(Serialize)]
pub struct Duplicates {
    matches: Vec<Match>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    /// Distinct draft version IDs from list_posts, in the desired order.
    version_ids: Vec<i64>,
}

#[derive(PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    post_id: i64,
    version_id: i64,
    revision: i64,
    platform: String,
    account: String,
    account_name: String,
    draft: Draft,
    at: String,
    matches: Vec<Match>,
}

#[derive(PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    timezone: String,
    plans: Vec<Plan>,
}

type Accounts = BTreeMap<String, Vec<Shown>>;

fn destinations(db: &Db, scope: Option<&Scope>) -> Result<Accounts> {
    match scope {
        Some(scope) => scope.accounts(db),
        None => accounts::destinations(db),
    }
}

fn destination<'a>(all: &'a Accounts, platform: &str, account: &str) -> Result<&'a Shown> {
    all.get(platform)
        .and_then(|list| {
            list.iter()
                .find(|a| !account.is_empty() && a.account.key == account)
        })
        .context("Choose a connected account available to you.")
}

impl Check {
    pub fn check(self, db: &Db, scope: Option<&Scope>, now: DateTime<Utc>) -> Result<Duplicates> {
        destination(&destinations(db, scope)?, &self.platform, &self.account)?;
        let rows = db.planning_items(
            &self.platform,
            &self.account,
            (now - Duration::days(30)).timestamp(),
            &[],
        )?;
        Ok(Duplicates {
            matches: Candidates::new(rows).matches(&self.text, self.version_id),
        })
    }
}

impl Selection {
    pub fn suggest(&self, db: &Db, scope: Option<&Scope>, now: DateTime<Utc>) -> Result<Proposal> {
        let mut ids = HashSet::new();
        ensure!(
            (1..=200).contains(&self.version_ids.len())
                && self.version_ids.iter().all(|id| ids.insert(id)),
            "Choose between 1 and 200 distinct draft versions."
        );
        let all = destinations(db, scope)?;
        let times = posting_times::for_accounts(db, &all)?;
        let mut calendars = BTreeMap::new();
        let mut plans = Vec::new();
        for &id in &self.version_ids {
            let unavailable = "Choose an available draft without a time.";
            let post = db.post_of(id)?.context(unavailable)?;
            if let Some(scope) = scope {
                ensure!(scope.check(&post).is_ok(), "{unavailable}");
            }
            let version = post
                .versions
                .into_iter()
                .find(|v| v.id == id)
                .context(unavailable)?;
            ensure!(
                version.status == Status::Draft
                    && !version.approved
                    && version.due_at.is_none()
                    && version.sent_at.is_none(),
                "{unavailable}"
            );
            let draft = version.draft;
            let platform = &draft.platform;
            let account = &draft.account;
            let shown = destination(&all, platform, account)?;
            ensure!(shown.is_ready(), "Reconnect this account before planning.");
            queue::ensure_active(db, platform, account)?;
            let key = (platform.clone(), account.clone());
            let calendar = match calendars.entry(key) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let slots = times
                        .get(account)
                        .context("Save posting times for this account first.")?;
                    let items = db.planning_items(
                        platform,
                        account,
                        (now - Duration::days(30)).timestamp(),
                        &self.version_ids,
                    )?;
                    entry.insert(Calendar::new(slots, items)?)
                }
            };
            let at = calendar.next(now)?;
            ensure!(
                shown.account.renew_idle || shown.account.ends_at.is_none_or(|end| at < end),
                "Reconnect this account before planning beyond the current login."
            );
            plans.push(Plan {
                post_id: post.id,
                version_id: id,
                revision: post.revision,
                platform: platform.clone(),
                account: account.clone(),
                account_name: shown.account.name.clone(),
                at: at.to_rfc3339_opts(SecondsFormat::Secs, false),
                matches: calendar.candidates.matches(&draft.text, Some(id)),
                draft,
            });
        }
        Ok(Proposal {
            timezone: "Computer local time with UTC offsets".into(),
            plans,
        })
    }
}

impl Proposal {
    fn approve(self, db: &Db, clock: impl FnMut() -> DateTime<Utc>) -> Result<()> {
        self.schedule(db, None, Who::User, None, clock)
    }

    pub fn post_ids(&self) -> impl Iterator<Item = i64> + '_ {
        self.plans.iter().map(|p| p.post_id)
    }

    pub fn schedule(
        self,
        db: &Db,
        scope: Option<&Scope>,
        who: Who,
        approval: Option<&str>,
        mut clock: impl FnMut() -> DateTime<Utc>,
    ) -> Result<()> {
        db.all_or_nothing(|db| {
            let selection = Selection {
                version_ids: self.plans.iter().map(|p| p.version_id).collect(),
            };
            // Never slide a reviewed post to the next slot, including after sleep.
            if self != selection.suggest(db, scope, clock())? {
                return Err(Changed.into());
            }
            // A post may have multiple selected versions. Check every revision
            // before the first schedule call advances it.
            for plan in &self.plans {
                ensure!(
                    queue::review(db, plan.version_id, plan.revision, &plan.account)?
                        == plan.post_id,
                    Changed
                );
            }
            let offset = notify::local_offset_min();
            let mut first = DateTime::<Utc>::MAX_UTC;
            for plan in self.plans {
                let at = plan.at.parse()?;
                first = first.min(at);
                queue::schedule(
                    db,
                    who,
                    plan.version_id,
                    When::At(at),
                    approval,
                    clock(),
                    offset,
                )?;
            }
            // Validation and queue updates can span a minute boundary. Roll
            // everything back if even the earliest slot elapsed before commit.
            ensure!(first > clock(), Changed);
            Ok(())
        })
    }
}

async fn preview<T: Send + 'static>(
    app: &Arc<Syncer>,
    f: impl FnOnce(&Db) -> Result<T> + Send + 'static,
) -> Answer<T> {
    with_db(app, move |db| Ok(db.read_snapshot(f)))
        .await?
        .map(Json)
        .map_err(|e| Problem(StatusCode::BAD_REQUEST, e.to_string()))
}

async fn check_duplicates(State(app): App, Json(q): Json<Check>) -> Answer<Duplicates> {
    preview(&app, move |db| q.check(db, None, Utc::now())).await
}

async fn suggest_schedule(State(app): App, Json(q): Json<Selection>) -> Answer<Proposal> {
    preview(&app, move |db| q.suggest(db, None, Utc::now())).await
}

async fn schedule_plan(State(app): App, Json(q): Json<Proposal>) -> Answer<()> {
    posts::change(&app, move |db| q.approve(db, Utc::now)).await?;
    Ok(Json(()))
}

#[cfg(test)]
mod tests;
