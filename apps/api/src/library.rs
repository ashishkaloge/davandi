//! Reuse content without carrying forward a schedule, approval or delivery state.
use crate::posts;
use crate::routing::Scope;
use crate::sync::Syncer;
use crate::web::{Answer, App, with_db};
use anyhow::{Context, Result, ensure};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use davandi_history::db::{Db, Draft, Post, Status, Version};
use davandi_posting::queue::{self, Changed, Who};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

pub fn routes() -> Router<Arc<Syncer>> {
    Router::new()
        .route("/library", get(search))
        .route("/library/{id}", get(open))
        .route("/reuse_post", post(copy))
        .route("/snippets", get(list).post(add).delete(remove))
}

#[derive(Deserialize)]
struct Search {
    query: String,
    #[serde(default)]
    account: String,
}

pub fn matches(d: &Draft, query: &str) -> bool {
    query.is_empty()
        || [
            &d.platform,
            &d.format,
            &d.text,
            &d.title,
            &d.repo,
            &d.tag,
            &d.topic,
        ]
        .into_iter()
        .chain(&d.comments)
        .any(|s| s.to_lowercase().contains(query))
}

async fn search(State(app): App, Query(q): Query<Search>) -> Answer<Vec<Post>> {
    Ok(Json(
        with_db(&app, move |db| {
            let query = q.query.trim().to_lowercase();
            db.read_snapshot(|db| {
                db.matching_posts(200, |v| {
                    (q.account.is_empty() || v.draft.account == q.account)
                        && matches(&v.draft, &query)
                })
            })
        })
        .await?,
    ))
}

async fn open(State(app): App, Path(id): Path<i64>) -> Answer<Option<Post>> {
    Ok(Json(with_db(&app, move |db| db.post(id)).await?))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Reuse {
    /// One source version from list_posts.
    version_id: i64,
    /// Current revision of the source post.
    revision: i64,
    /// Distinct destination keys on the same platform. Omit to keep the source destination.
    accounts: Option<Vec<String>>,
    /// Drafts per account. Maximum 12 drafts in total. Defaults to one.
    copies: Option<u32>,
}

fn source(db: &Db, scope: &Scope, id: i64) -> Result<(i64, Version)> {
    let post = db.post_of(id)?.context("Choose an available version.")?;
    let version = post
        .versions
        .into_iter()
        .find(|v| v.id == id && scope.permits(&v.draft))
        .context("Choose an available version.")?;
    Ok((post.revision, version))
}

pub fn media(db: &Db, scope: &Scope, id: i64) -> Result<String> {
    let (_, v) = source(db, scope, id)?;
    posts::known_files(std::slice::from_ref(&v.draft))?;
    v.draft
        .media
        .context("This version has no local attachment.")
}

pub fn reuse(db: &Db, scope: &Scope, who: Who, q: Reuse) -> Result<Vec<Post>> {
    db.all_or_nothing(|db| {
        let (revision, v) = source(db, scope, q.version_id)?;
        if revision != q.revision {
            return Err(Changed.into());
        }
        ensure!(
            !matches!(v.status, Status::Sending | Status::Failed | Status::Partly),
            "Check this delivery on the platform before preparing another post."
        );
        let mut draft = v.draft;
        posts::known_files(std::slice::from_ref(&draft))?;
        if let Some(keys) = &q.accounts {
            ensure!(
                keys.iter().all(|s| !s.trim().is_empty()),
                "Choose an account."
            );
        }
        let accounts = q.accounts.unwrap_or_else(|| vec![draft.account.clone()]);
        let copies = q.copies.unwrap_or(1) as usize;
        ensure!(
            !accounts.is_empty() && (1..=12).contains(&copies) && accounts.len() <= 12 / copies,
            "Make between 1 and 12 drafts at a time."
        );
        let mut result = Vec::new();
        let mut used = BTreeSet::new();
        let now = Utc::now();
        for account in accounts {
            draft.account = account;
            scope.bind(db, &mut draft)?;
            ensure!(
                used.insert(draft.account.clone()),
                "Choose each account once."
            );
            for _ in 0..copies {
                result.push(queue::save(
                    db,
                    who,
                    None,
                    None,
                    std::slice::from_ref(&draft),
                    now,
                )?);
            }
        }
        Ok(result)
    })
}

async fn copy(State(app): App, Json(q): Json<Reuse>) -> Answer<Vec<Post>> {
    Ok(Json(
        posts::change(&app, move |db| reuse(db, &Scope::dashboard(), Who::User, q)).await?,
    ))
}

#[derive(Clone, Deserialize, Serialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Snippet {
    platform: String,
    /// Destination key. Use an empty string for an unconnected draft.
    account: String,
    name: String,
    text: String,
}

const SNIPPETS: &str = "posting_snippets";
fn saved(db: &Db) -> Result<Vec<Snippet>> {
    Ok(serde_json::from_str(
        &db.meta(SNIPPETS)?.unwrap_or_else(|| "[]".into()),
    )?)
}
pub fn snippets(db: &Db, scope: &Scope) -> Result<Vec<Snippet>> {
    let mut list = saved(db)?;
    list.retain(|s| {
        scope.permits(&Draft {
            platform: s.platform.clone(),
            account: s.account.clone(),
            ..Draft::default()
        })
    });
    Ok(list)
}

pub fn save_snippet(db: &Db, scope: &Scope, mut s: Snippet) -> Result<Snippet> {
    db.all_or_nothing(|db| {
        let mut target = Draft {
            platform: s.platform.clone(),
            account: s.account.clone(),
            ..Draft::default()
        };
        ensure!(
            davandi_posting::formats::all().any(|f| f.platform == target.platform),
            "Choose an available platform."
        );
        scope.bind(db, &mut target)?;
        s.account = target.account;
        s.name = s.name.trim().to_owned();
        s.text = s.text.trim().to_owned();
        ensure!(
            (1..=60).contains(&s.name.chars().count())
                && (1..=4000).contains(&s.text.chars().count()),
            "Use a name up to 60 characters and text up to 4,000 characters."
        );
        let mut list = saved(db)?;
        ensure!(list.len() < 100, "Remove an unused snippet first.");
        ensure!(
            !list.iter().any(|old| old.platform == s.platform
                && old.account == s.account
                && old.name.to_lowercase() == s.name.to_lowercase()),
            "Choose a different snippet name for this account."
        );
        list.push(s.clone());
        db.set_meta(SNIPPETS, Some(&serde_json::to_string(&list)?))?;
        Ok(s)
    })
}

async fn list(State(app): App) -> Answer<Vec<Snippet>> {
    Ok(Json(with_db(&app, saved).await?))
}

async fn add(State(app): App, Json(s): Json<Snippet>) -> Answer<Snippet> {
    Ok(Json(
        posts::change(&app, move |db| save_snippet(db, &Scope::dashboard(), s)).await?,
    ))
}

async fn remove(State(app): App, Json(s): Json<Snippet>) -> Answer<()> {
    posts::change(&app, move |db| {
        db.all_or_nothing(|db| {
            let mut list = saved(db)?;
            let index = list
                .iter()
                .position(|entry| entry == &s)
                .context("That snippet changed. Reopen the list.")?;
            list.remove(index);
            db.set_meta(SNIPPETS, Some(&serde_json::to_string(&list)?))
        })
    })
    .await?;
    Ok(Json(()))
}
