//! The dashboard and the small API behind it. Listens on this computer only.

use crate::accounts;
use crate::autostart;
use crate::key;
use crate::notify;
use crate::posts;
use crate::sync::{self, SigningIn, Syncer};
use anyhow::Result;
use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use base64::prelude::*;
use chrono::Utc;
use davandi_history::db::{ActivityFilter, Db};
use davandi_history::{lock, report, youtube};
use davandi_sources::github::GitHub;
use davandi_sources::youtube as google;
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// The built dashboard. It's part of the program file, so there's nothing else to install.
#[derive(RustEmbed)]
#[folder = "../ui/build"]
struct Pages;

pub fn app(syncer: Arc<Syncer>, port: u16) -> Router {
    let api = Router::new();
    #[cfg(target_os = "macos")]
    let api = api.route("/keychain/review", post(key::access::review));
    let api = api
        .route("/status", get(status))
        .merge(crate::planning::routes())
        .merge(crate::library::routes())
        .merge(crate::update::routes())
        .route("/overview", get(overview))
        .route("/repos", get(repos))
        .route("/repos/{owner}/{name}", get(repo))
        .route("/repos/{owner}/{name}/pin", put(pin))
        .route("/performance", get(crate::performance::dashboard))
        .route("/activity", get(activity))
        .route("/refresh", post(refresh))
        .route(
            "/autostart",
            put(async move |body| set_autostart(body, port).await),
        )
        .route("/notifications", put(set_notification))
        .route("/notifications/test", post(test_notification))
        .route("/youtube", get(youtube_report).delete(leave_youtube))
        .route(
            "/youtube/sign-in",
            post(async move |app, headers, body| sign_in(app, headers, body, port).await),
        )
        .route("/key", put(save_key).delete(remove_key))
        .merge(posts::routes())
        .merge(crate::social::routes())
        .merge(crate::source_inbox::routes())
        .merge(accounts::routes(port))
        .fallback(async || Problem(StatusCode::NOT_FOUND, "Nothing here.".into()))
        .with_state(Arc::clone(&syncer));
    Router::new()
        .nest("/api", api)
        // Google sends the user back to the bare address, which is the form it documents.
        .route("/", get(home).with_state(Arc::clone(&syncer)))
        .route(
            "/callback/{platform}",
            get(accounts::back).with_state(syncer),
        )
        .fallback(page)
        .layer(middleware::from_fn(move |req, next| guard(port, req, next)))
}

/// Keeps other websites out. Without the Host check, a page on the internet could point its own
/// name at 127.0.0.1 and read the API. The extra header on writes can't be sent by another site
/// without a permission that this server never gives.
async fn guard(port: u16, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    let ours = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    if !ours.iter().any(|o| o == host) {
        return Problem(
            StatusCode::FORBIDDEN,
            "Open Davandi at its own address.".into(),
        )
        .into_response();
    }
    let reads = matches!(*req.method(), Method::GET | Method::HEAD);
    if !reads && !req.headers().contains_key("x-davandi") {
        return Problem(
            StatusCode::FORBIDDEN,
            "This request didn't come from Davandi.".into(),
        )
        .into_response();
    }
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("referrer-policy", "no-referrer"),
        ("cross-origin-resource-policy", "same-origin"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    res
}

async fn page(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    // Addresses like /repo/me/one are drawn by the dashboard itself.
    let (name, file) = match Pages::get(path) {
        Some(f) => (path, f),
        None if path.starts_with("_app/")
            || path.starts_with("fonts/")
            || path.starts_with("icon") =>
        {
            return StatusCode::NOT_FOUND.into_response();
        }
        None => match Pages::get("index.html") {
            Some(f) => ("index.html", f),
            None => {
                return Problem(
                    StatusCode::NOT_FOUND,
                    "This build has no dashboard. Build apps/ui first.".into(),
                )
                .into_response();
            }
        },
    };
    let mime = mime_guess::from_path(name).first_or_octet_stream();
    let mut res = Response::new(Body::from(file.data));
    if let Ok(v) = HeaderValue::from_str(mime.as_ref()) {
        res.headers_mut().insert(header::CONTENT_TYPE, v);
    }
    // These file names change whenever their content does.
    if name.starts_with("_app/immutable/") {
        res.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    }
    res
}

pub struct Problem(pub StatusCode, pub String);

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for Problem {
    fn from(e: anyhow::Error) -> Self {
        eprintln!("Request failed: {e:#}");
        Self(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}

pub type Answer<T = serde_json::Value> = std::result::Result<Json<T>, Problem>;
pub type App = State<Arc<Syncer>>;

/// Runs database work off the async threads.
pub async fn with_db<T: Send + 'static>(
    app: &Arc<Syncer>,
    f: impl FnOnce(&Db) -> Result<T> + Send + 'static,
) -> Result<T, Problem> {
    let db = Arc::clone(&app.db);
    blocking(move || f(&lock(&db))).await
}

pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T, Problem> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(anyhow::Error::from)?
        .map_err(Problem::from)
}

#[derive(Deserialize)]
struct Range {
    weeks: Option<u32>,
    /// Minutes east of UTC.
    tz: Option<i32>,
}

impl Range {
    fn weeks(&self) -> u32 {
        self.weeks
            .unwrap_or(report::DEFAULT_WEEKS)
            .clamp(1, report::MAX_WEEKS)
    }

    fn tz(&self) -> i32 {
        offset(self.tz)
    }
}

fn offset(tz: Option<i32>) -> i32 {
    tz.unwrap_or(0).clamp(-14 * 60, 14 * 60)
}

async fn status(State(app): App) -> Answer {
    let syncing = app.is_running();
    let status = with_db(&app, move |db| {
        #[cfg(target_os = "macos")]
        let keychain_blocked = key::access::pending(db)?;
        #[cfg(target_os = "macos")]
        let keychain_checking = key::access::health(db)?.is_none();
        #[cfg(not(target_os = "macos"))]
        let (keychain_blocked, keychain_checking) = (json!([]), false);
        Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "updates": crate::update::status(db)?,
            "login": db.meta("github_login")?,
            "has_key": db.meta("has_key")?.is_some(),
            "can_save_key": key::can_save(),
            "keychain_blocked": keychain_blocked,
            "keychain_checking": keychain_checking,
            "key_expires": db.meta("github_key_expires")?,
            "last_sync": db.meta("last_sync")?,
            "last_error": db.meta("last_error")?,
            "traffic_since": db.first_traffic_day()?,
            "next_sync": sync::next_sync(db),
            "syncing": syncing,
            "waiting": db.waiting()?,
            "youtube": {
                "connected": db.meta("youtube_connected")?.is_some(),
                "channel": youtube::channel(db)?,
                "last_sync": db.meta("youtube_last_sync")?,
                "last_error": db.meta("youtube_last_error")?,
                "sign_in_problem": db.meta("youtube_sign_in_problem")?,
                "signed_out": db.meta("youtube_signed_out_at")?.is_some() || db.meta("youtube_expired")?.is_some(),
                "deleted_after": sync::youtube_deleted_after(db)?,
            },
            "post_sign_in_problem": accounts::sign_in_problem(db)?,
            "starts_at_login": autostart::is_on(),
            "can_notify": notify::CAN_SEND,
            "notifications": notify::Kind::ALL
                .into_iter()
                .filter_map(|k| Some((k, notify::is_on(db, k).ok()?)))
                .collect::<std::collections::HashMap<_, _>>(),
            "program": std::env::current_exe()?.display().to_string(),
            "problems": db.problems()?,
            "data_file": davandi_history::db::default_path()?.display().to_string(),
            "data_dir": std::env::var("DAVANDI_DATA_DIR").ok(),
            "isolated_home": std::env::var_os("DAVANDI_DATA_DIR").is_some_and(|dir| Some(dir) == std::env::var_os("HOME")),
        }))
    })
    .await?;
    Ok(Json(status))
}

async fn overview(State(app): App, Query(q): Query<Range>) -> Answer<report::Overview> {
    Ok(Json(
        with_db(&app, move |db| {
            report::overview(db, Utc::now(), q.weeks(), q.tz())
        })
        .await?,
    ))
}

async fn repos(State(app): App) -> Answer<Vec<report::RepoRow>> {
    Ok(Json(
        with_db(&app, |db| report::repo_rows(db, Utc::now())).await?,
    ))
}

async fn repo(
    State(app): App,
    Path((owner, name)): Path<(String, String)>,
    Query(q): Query<Range>,
) -> Answer<report::RepoReport> {
    let found = with_db(&app, move |db| {
        let Some(repo) = db.repo(&format!("{owner}/{name}"))? else {
            return Ok(None);
        };
        report::repo(db, repo, Utc::now(), q.weeks(), q.tz()).map(Some)
    })
    .await?;
    found.map(Json).ok_or_else(|| {
        Problem(
            StatusCode::NOT_FOUND,
            "Davandi doesn't know this repo.".into(),
        )
    })
}

#[derive(Deserialize)]
struct Pin {
    pinned: bool,
}

async fn pin(
    State(app): App,
    Path((owner, name)): Path<(String, String)>,
    Json(body): Json<Pin>,
) -> Answer {
    if with_db(&app, move |db| {
        db.set_pinned(&format!("{owner}/{name}"), body.pinned)
    })
    .await?
    {
        Ok(Json(json!({ "pinned": body.pinned })))
    } else {
        Err(Problem(
            StatusCode::NOT_FOUND,
            "Davandi doesn't know this repo.".into(),
        ))
    }
}

#[derive(Deserialize)]
struct ActivityQuery {
    kind: Option<String>,
    before: Option<String>,
    cursor: Option<String>,
    tz: Option<i32>,
}

async fn activity(
    State(app): App,
    Query(q): Query<ActivityQuery>,
) -> Answer<Vec<davandi_history::db::Activity>> {
    let cursor = q
        .cursor
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| Problem(StatusCode::BAD_REQUEST, "Invalid activity cursor.".into()))?;
    let list = with_db(&app, move |db| {
        db.activity_page(
            &ActivityFilter {
                kind: q.kind.as_deref(),
                before: q.before.as_deref(),
                utc_offset_min: offset(q.tz),
                limit: 50,
                ..Default::default()
            },
            cursor.as_ref(),
        )
    })
    .await?;
    Ok(Json(list))
}

async fn refresh(State(app): App) -> StatusCode {
    app.ask();
    StatusCode::ACCEPTED
}

#[derive(Deserialize)]
struct Autostart {
    on: bool,
}

async fn set_autostart(Json(body): Json<Autostart>, port: u16) -> Answer {
    blocking(move || autostart::set_for_next_login(body.on, port)).await?;
    Ok(Json(json!({})))
}

async fn youtube_report(State(app): App, Query(q): Query<Range>) -> Answer<youtube::YouTube> {
    Ok(Json(
        with_db(&app, move |db| youtube::report(db, q.weeks())).await?,
    ))
}

#[derive(Deserialize)]
struct SignIn {
    /// Left out to sign in again with the client that is already saved.
    client: Option<google::Client>,
}

/// Makes the one-time secrets and answers with the address of Google's own sign-in page.
async fn sign_in(
    State(app): App,
    headers: HeaderMap,
    Json(body): Json<SignIn>,
    port: u16,
) -> Answer {
    let bad = |m: &str| Problem(StatusCode::BAD_REQUEST, m.into());
    if !key::can_save() {
        return Err(bad("Signing in to Google works only on a Mac for now."));
    }
    let session = with_db(&app, |db| Ok(db.youtube_session())).await?;
    let client = match body.client {
        Some(c) => c,
        None => {
            blocking(key::load_youtube)
                .await?
                .ok_or_else(|| bad("Choose the file from Google first."))?
                .client
        }
    };
    if !client.client_id.ends_with(".apps.googleusercontent.com") || client.client_secret.is_empty()
    {
        return Err(bad(
            "That isn't the file for a Google desktop app. Its name starts with client_secret.",
        ));
    }
    let (state, verifier) = (random()?, random()?);
    let challenge = challenge(&verifier);
    let redirect = format!("http://127.0.0.1:{port}");
    let url = google::sign_in_url(&client, &redirect, &state, &challenge);
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    *lock(&app.signing_in) = Some(SigningIn {
        session,
        state,
        verifier,
        client,
        redirect,
        back_to: format!("http://{host}/youtube"),
        since: Utc::now(),
    });
    Ok(Json(json!({ "url": url })))
}

pub fn random() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no random numbers: {e}"))?;
    Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes))
}

/// What the sign-in page gets to see of the verifier (PKCE).
pub fn challenge(verifier: &str) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// The front page. When Google has just sent the user back, it finishes the sign-in first.
async fn home(State(app): App, uri: Uri, Query(q): Query<accounts::FromPlatform>) -> Response {
    let Some(state) = q.state.clone() else {
        return page(uri).await;
    };
    if let Some(platform) = accounts::comes_from(&app, &state) {
        return accounts::back(State(app), Path(platform), Query(q)).await;
    }
    // Works once, only for the sign-in that was started here, and only for a while.
    let started = lock(&app.signing_in)
        .take_if(|s| s.state == state)
        .filter(|s| (Utc::now() - s.since).num_minutes().abs() < 30);
    let Some(started) = started else {
        return Redirect::to("/youtube?problem=expired").into_response();
    };
    let back = started.back_to.clone();
    let Some(code) = q.code else {
        return Redirect::to(&format!("{back}?problem=declined")).into_response();
    };
    let syncer = Arc::clone(&app);
    let session = started.session;
    let done = blocking(move || {
        let login =
            google::finish_sign_in(started.client, &code, &started.verifier, &started.redirect)?;
        let _change = lock(&syncer.youtube_change);
        let mut db = session.writer(&syncer.db)?;
        key::save_youtube(&login)?;
        sync::youtube_connected(&mut db)
    })
    .await;
    match done {
        Ok(()) => {
            app.ask();
            Redirect::to(&back).into_response()
        }
        Err(Problem(_, message)) => {
            let db = Arc::clone(&app.db);
            let _ = blocking(move || {
                session
                    .writer(&db)?
                    .set_meta("youtube_sign_in_problem", Some(&message))
            })
            .await;
            Redirect::to(&format!("{back}?problem=refused")).into_response()
        }
    }
}

/// Gives the access back to Google, and deletes what came from YouTube, as its rules ask.
async fn leave_youtube(State(app): App) -> Answer {
    blocking(move || {
        let _change = lock(&app.youtube_change);
        if let Some(login) = key::load_youtube()? {
            google::revoke(&login)?;
            key::remove_youtube()?;
        }
        *lock(&app.signing_in) = None;
        sync::disconnect_youtube(&mut lock(&app.db))
    })
    .await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct Notification {
    kind: notify::Kind,
    on: bool,
}

async fn set_notification(State(app): App, Json(body): Json<Notification>) -> Answer {
    with_db(&app, move |db| {
        let offset = notify::local_offset_min();
        notify::set(db, body.kind, body.on, Utc::now(), offset)
    })
    .await?;
    Ok(Json(json!({})))
}

async fn test_notification() -> Answer {
    blocking(|| notify::send(&notify::test_note())).await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct NewKey {
    key: String,
}

/// Tries the key on GitHub first, and saves it only if GitHub accepts it.
async fn save_key(State(app): App, Json(body): Json<NewKey>) -> Answer {
    let bad = |e: anyhow::Error| Problem(StatusCode::BAD_REQUEST, e.to_string());
    let new = body.key.trim().to_owned();
    key::check_format(&new).map_err(bad)?;
    let db = Arc::clone(&app.db);
    let login = tokio::task::spawn_blocking(move || -> Result<String> {
        let account = GitHub::new(new.clone()).account()?;
        key::save(&new)?;
        let db = lock(&db);
        db.set_meta("has_key", Some("1"))?;
        db.set_meta("github_login", Some(&account.login))?;
        db.set_meta("last_error", None)?;
        Ok(account.login)
    })
    .await
    .map_err(anyhow::Error::from)?
    .map_err(bad)?;
    app.ask();
    Ok(Json(json!({ "login": login })))
}

async fn remove_key(State(app): App) -> Answer {
    let db = Arc::clone(&app.db);
    blocking(move || {
        key::remove()?;
        let db = lock(&db);
        for k in [
            "has_key",
            "github_login",
            "github_key_expires",
            "last_error",
        ] {
            db.set_meta(k, None)?;
        }
        Ok(())
    })
    .await?;
    Ok(Json(json!({})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[tokio::test]
    async fn packaged_dashboard() {
        let build = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/build");
        let home = page("/".parse().unwrap()).await;
        assert_eq!(home.status(), StatusCode::OK);
        assert_eq!(home.headers()[header::CONTENT_TYPE], "text/html");
        let html = to_bytes(home.into_body(), usize::MAX).await.unwrap();
        assert_eq!(
            html.as_ref(),
            std::fs::read(build.join("index.html")).unwrap()
        );
        let html = std::str::from_utf8(&html).unwrap();
        assert!(html.contains("<title>Davandi</title>"));
        assert!(html.contains("/_app/immutable/entry/start."));
        for path in html.split('"').filter(|p| p.starts_with("/_app/")) {
            assert!(Pages::get(&path[1..]).is_some(), "missing {path}");
        }
        for file in Pages::iter() {
            let mime = if file.ends_with(".js") {
                "javascript"
            } else if file.ends_with(".css") {
                "text/css"
            } else {
                continue;
            };
            let asset = page(format!("/{file}").parse().unwrap()).await;
            assert_eq!(asset.status(), StatusCode::OK, "{file}");
            assert!(
                asset.headers()[header::CONTENT_TYPE]
                    .to_str()
                    .unwrap()
                    .contains(mime),
                "{file}"
            );
            let bytes = to_bytes(asset.into_body(), usize::MAX).await.unwrap();
            assert!(!bytes.is_empty());
            assert_eq!(
                bytes.as_ref(),
                std::fs::read(build.join(file.as_ref())).unwrap(),
                "{file}"
            );
        }
        let missing = page("/_app/immutable/missing.js".parse().unwrap()).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let route = page("/repo/demo/one.js".parse().unwrap()).await;
        assert_eq!(route.headers()[header::CONTENT_TYPE], "text/html");
    }
}
