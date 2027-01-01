//! Source comments are read on request for a synced target and never saved.

use crate::key;
use crate::sync::Syncer;
use crate::web::{Answer, App, Problem};
use anyhow::{Context, Result, ensure};
use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use davandi_history::{db::Db, lock};
use davandi_sources::{Comment, github::GitHub, youtube::YouTube};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

pub fn routes() -> Router<Arc<Syncer>> {
    Router::new()
        .route("/github/comments", post(github))
        .route("/youtube/comments", post(youtube))
}

#[derive(Deserialize)]
struct Selection {
    target: String,
}

async fn read(fetch: impl FnOnce() -> Result<Vec<Comment>> + Send + 'static) -> Answer {
    tokio::task::spawn_blocking(fetch)
        .await
        .map_err(anyhow::Error::from)?
        .map(|comments| Json(json!({ "comments": comments })))
        .map_err(|e| Problem(StatusCode::BAD_REQUEST, e.to_string()))
}

async fn github(State(app): App, Json(Selection { target }): Json<Selection>) -> Answer {
    read(move || {
        let (owner, repo) = {
            let db = lock(&app.db);
            let owner = db.meta("github_login")?.context("Connect GitHub first.")?;
            let repo = db
                .repo(&target)?
                .filter(|r| r.name == target && r.visible)
                .context("Choose a visible repository from the latest sync.")?;
            (owner, repo)
        };
        let token = key::load()?.context("Connect GitHub first.")?;
        let comments = GitHub::new(token.clone()).comments(&repo, &owner)?;
        ensure!(
            key::load()?.as_ref() == Some(&token),
            "GitHub connection changed."
        );
        let db = lock(&app.db);
        ensure!(
            db.meta("github_login")?.as_ref() == Some(&owner)
                && db
                    .repo(&target)?
                    .is_some_and(|r| r.id == repo.id && r.visible),
            "GitHub repository changed. Refresh first."
        );
        Ok(comments)
    })
    .await
}

fn video_channel(db: &Db, target: &str) -> Result<String> {
    ensure!(
        db.meta("youtube_connected")?.is_some()
            && db.meta("youtube_signed_out_at")?.is_none()
            && db.meta("youtube_expired")?.is_none(),
        "Connect YouTube first."
    );
    ensure!(
        db.videos(50)?.iter().any(|v| v.id == target),
        "Choose a video from the latest sync."
    );
    db.meta("youtube_channel_id")?
        .context("Refresh your YouTube channel first.")
}

async fn youtube(State(app): App, Json(Selection { target }): Json<Selection>) -> Answer {
    read(move || {
        let (channel, session) = {
            let db = lock(&app.db);
            (video_channel(&db, &target)?, db.youtube_session())
        };
        let login = key::load_youtube()?.context("Connect YouTube first.")?;
        let comments = YouTube::new(login, session).comments(&channel, &target)?;
        let db = session.writer(&app.db)?;
        ensure!(
            video_channel(&db, &target)? == channel,
            "YouTube channel changed."
        );
        Ok(comments)
    })
    .await
}
