//! Writing, planning and sending posts: the dashboard's side of it, and the clock behind it.

use crate::notify;
use crate::sync::Syncer;
use crate::web::{Answer, App, Problem, blocking, random, with_db};
use crate::{account_health, accounts, routing};
use anyhow::{Context, Result};
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Offset, SecondsFormat, TimeZone, Utc};
use davandi_history::db::{Db, Draft, Post, default_path};
use davandi_history::lock;
use davandi_posting::folder::{Folder, Problem as FileProblem};
use davandi_posting::queue::{self, Changed, Limits, When, Who};
use davandi_posting::{formats, platforms};
use http_body_util::BodyExt;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path as FilePath, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

/// How far a post can be behind its time while everything works.
const TICK: Duration = Duration::from_secs(5);

/// Called once, before the dashboard opens.
pub fn start(db: &Arc<Mutex<Db>>) -> Result<()> {
    queue::recover(&lock(db))?;
    // A tool may ask for the queue as soon as the dashboard starts accepting requests.
    heartbeat(&lock(db), Utc::now())?;
    if let Err(e) = clean_media(&lock(db)) {
        eprintln!("Old pictures weren't cleaned up: {e:#}");
    }
    let db = Arc::clone(db);
    tokio::spawn(async move {
        loop {
            let db = Arc::clone(&db);
            let done = tokio::task::spawn_blocking(move || {
                accounts::keep(&db, Utc::now());
                let outlets = accounts::outlets(&db)?;
                {
                    let db = lock(&db);
                    heartbeat(&db, Utc::now())?;
                    sync_files(&db);
                }
                queue::send_due(&db, &outlets, Utc::now)?;
                crate::social::dispatch(&db)?;
                sync_files(&lock(&db));
                Ok(())
            })
            .await;
            let done: Result<Result<()>, _> = done;
            if let Ok(Err(e)) = done {
                eprintln!("Posting didn't finish: {e:#}");
            }
            tokio::time::sleep(TICK).await;
        }
    });
    Ok(())
}

// ---- The posts folder ----

/// Where the user finds their posts as files. In a data folder of one's own it's in there.
fn posts_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("DAVANDI_DATA_DIR") {
        return Ok(PathBuf::from(dir).join("posts"));
    }
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home).join("Davandi/posts"))
}

fn folder() -> Result<&'static Folder> {
    static FOLDER: OnceLock<Folder> = OnceLock::new();
    let dir = posts_dir()?;
    Ok(FOLDER.get_or_init(|| Folder::new(dir, import, offset_at)))
}

fn offset_at(t: DateTime<Utc>) -> i32 {
    let offset = chrono::Local.offset_from_utc_datetime(&t.naive_utc());
    offset.fix().local_minus_utc() / 60
}

/// Brings the files and the database together. A folder that can't be used never stops a post:
/// the reason shows on the Posting page instead.
pub fn sync_files(db: &Db) {
    let problems = folder()
        .and_then(|f| f.sync(db, Utc::now()))
        .unwrap_or_else(|e| {
            vec![FileProblem {
                file: String::new(),
                problem: format!("{e:#}"),
            }]
        });
    let text = serde_json::to_string(&problems).ok();
    let text = text.filter(|_| !problems.is_empty());
    if db.meta("post_file_problems").ok().flatten() != text {
        for p in &problems {
            eprintln!("A post's file: {} {}", p.file, p.problem);
        }
        let _ = db.set_meta("post_file_problems", text.as_deref());
    }
}

/// For the dashboard and the agents: where the files are, and which ones need a look.
pub fn files(db: &Db) -> Result<serde_json::Value> {
    let problems = db.meta("post_file_problems")?;
    Ok(json!({
        "folder": folder()?.root(),
        "problems": problems.and_then(|p| serde_json::from_str::<serde_json::Value>(&p).ok()).unwrap_or(json!([])),
    }))
}

// Leave room for slow ticks. The dashboard, MCP posting and social tools
// all use this one liveness window, even between writes.
const HEARTBEAT_SECS: i64 = 3 * TICK.as_secs() as i64;
const RUNNING_SECS: i64 = 3 * HEARTBEAT_SECS;

fn heartbeat(db: &Db, now: DateTime<Utc>) -> Result<()> {
    if !recent(db, now, HEARTBEAT_SECS)? {
        db.set_meta(
            "running_at",
            Some(&now.to_rfc3339_opts(SecondsFormat::Secs, true)),
        )?;
    }
    Ok(())
}

fn recent(db: &Db, now: DateTime<Utc>, seconds: i64) -> Result<bool> {
    let at = db
        .meta("running_at")?
        .and_then(|t| t.parse::<DateTime<Utc>>().ok());
    Ok(at.is_some_and(|t| t <= now && (now - t).num_seconds() < seconds))
}

pub fn is_running(db: &Db) -> Result<bool> {
    recent(db, Utc::now(), RUNNING_SECS)
}

pub fn import_media(name: &str) -> Result<String> {
    folder()?.import_media(name)
}

/// Takes a picture or video from the posts folder into the store. Named after its content, so the
/// same file is there once, and what was approved can't change afterwards.
fn import(path: &FilePath) -> Result<String> {
    /// A post that isn't right yet asks for its file at every look, and a video takes a moment.
    static TAKEN: Mutex<BTreeMap<PathBuf, (SystemTime, u64, String)>> = Mutex::new(BTreeMap::new());
    let mut from = std::fs::File::open(path)?;
    let mut start = [0; 16];
    let n = from.read(&mut start)?;
    let kind = kind_of(&start[..n]).context(BAD_KIND)?;
    let meta = from.metadata()?;
    let (changed, size) = (meta.modified()?, meta.len());
    if let Some(why) = too_big(kind, size) {
        anyhow::bail!(why);
    }
    let dir = media_dir()?;
    if let Some((at, len, file)) = lock(&TAKEN).get(path)
        && (*at, *len) == (changed, size)
        && dir.join(file).is_file()
    {
        return Ok(file.clone());
    }
    std::fs::create_dir_all(&dir)?;
    let part = Part(dir.join(format!("{}.part", random()?)));
    let mut to = std::fs::File::create(&part.0)?;
    from.seek(SeekFrom::Start(0))?;
    let mut hash = Sha256::new();
    let mut piece = vec![0; 1 << 20];
    loop {
        let n = from.read(&mut piece)?;
        if n == 0 {
            break;
        }
        hash.update(&piece[..n]);
        to.write_all(&piece[..n])?;
    }
    let file = format!("{}.{kind}", URL_SAFE_NO_PAD.encode(hash.finalize()));
    std::fs::rename(&part.0, dir.join(&file))?;
    lock(&TAKEN).insert(path.into(), (changed, size, file.clone()));
    Ok(file)
}

pub fn routes() -> Router<Arc<Syncer>> {
    Router::new()
        .route("/posting", get(rules).put(set_rules))
        .route("/posting/pause", put(set_pause))
        .route("/posting/agents", put(set_agents))
        .route("/posting/times", put(set_times))
        .route("/posting/brand", put(set_brand))
        .route("/posting/week/{profile}", get(week).put(set_outside))
        .route("/posts", get(list).post(create))
        .route("/posts/{id}", put(save))
        .route("/posts/{id}/schedule", put(schedule_selected))
        .route("/versions/{id}", axum::routing::delete(delete))
        .route("/versions/{id}/schedule", put(schedule).delete(unschedule))
        .route("/versions/{id}/approve", post(approve))
        .route("/approve", post(approve_all))
        .route("/media", post(add_media))
        .route("/media/{file}", get(media))
}

async fn rules(State(app): App) -> Answer {
    let (limits, accounts, destinations, agent_accounts, policies, files, times, brands, health) =
        with_db(&app, |db| {
            let destinations = accounts::destinations(db)?;
            let times = crate::posting_times::for_accounts(db, &destinations)?;
            let brands = crate::brands::for_accounts(db, &destinations)?;
            Ok((
                queue::limits(db)?,
                accounts::all(db)?,
                destinations,
                routing::assignments(db)?,
                queue::policies(db)?,
                files(db)?,
                times,
                brands,
                account_health::report(db, account_health::Viewer::Dashboard)?,
            ))
        })
        .await?;
    Ok(Json(json!({
        "formats": formats::all().collect::<Vec<_>>(),
        "publishers": platforms::ALL.iter().filter(|p| p.publisher.is_some()).map(|p| p.id).collect::<Vec<_>>(),
        "connected": accounts::working(&accounts),
        "accounts": accounts,
        "destinations": destinations,
        "health": health,
        "agent_accounts": agent_accounts,
        "posting_times": times,
        "brands": brands,
        "agent_policies":policies,
        "only_here": limits.only_here,
        "daily_limit": limits.daily,
        "files": files,
    })))
}

async fn set_pause(State(app): App, Json(change): Json<account_health::Change>) -> Answer {
    // Do not delay an emergency pause to import post files.
    with_db(&app, move |db| change.save(db)).await?;
    rules(State(app)).await
}

async fn set_times(State(app): App, Json(times): Json<crate::posting_times::Change>) -> Answer {
    change(&app, move |db| times.save(db)).await?;
    rules(State(app)).await
}

async fn set_brand(State(app): App, Json(brand): Json<crate::brands::Change>) -> Answer {
    with_db(&app, move |db| brand.save(db)).await?;
    rules(State(app)).await
}

#[derive(Deserialize)]
pub(crate) struct AgentSettings {
    pub(crate) restricted: bool,
    pub(crate) assignments: routing::Assignments,
    #[serde(default)]
    pub(crate) policies: Option<queue::Policies>,
}

impl AgentSettings {
    pub(crate) fn save(self, db: &Db) -> Result<()> {
        db.all_or_nothing(|db| {
            let mut policies = match self.policies {
                Some(p) => p,
                None => {
                    // Adding a destination must not silently extend permission to reply or like.
                    let mut current = queue::policies(db)?;
                    let old = routing::assignments(db)?.unwrap_or_default();
                    for (name, group) in &self.assignments {
                        if let Some(policy) = current.get_mut(name)
                            && group.iter().any(|(platform, grant)| {
                                grant.keys().iter().any(|key| {
                                    !old.get(name)
                                        .is_some_and(|g| queue::assigned(g, platform, key))
                                })
                            })
                        {
                            policy.engagement = false;
                        }
                    }
                    current
                }
            };
            policies.retain(|name, _| {
                self.restricted
                    && self
                        .assignments
                        .get(name)
                        .is_some_and(|group| !group.is_empty())
            });
            anyhow::ensure!(
                policies
                    .values()
                    .all(|p| p.weekly.is_none_or(|m| (1..=100).contains(&m))),
                "Choose a weekly limit from 1 to 100."
            );
            routing::set(db, self.restricted.then_some(self.assignments))?;
            db.set_meta("agent_policies", Some(&serde_json::to_string(&policies)?))
        })
    }
}

async fn set_agents(State(app): App, Json(settings): Json<AgentSettings>) -> Answer {
    change(&app, move |db| settings.save(db)).await?;
    rules(State(app)).await
}

#[derive(Deserialize)]
struct Week {
    day: Option<chrono::NaiveDate>,
}

async fn week(
    State(app): App,
    Path(profile): Path<String>,
    Query(q): Query<Week>,
) -> Answer<queue::WeeklyUsage> {
    let day = q.day.unwrap_or_else(|| chrono::Local::now().date_naive());
    Ok(Json(
        with_db(&app, move |db| routing::week(db, &profile, day)).await?,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Outside {
    monday: chrono::NaiveDate,
    previous: u32,
    total: u32,
}

async fn set_outside(
    State(app): App,
    Path(profile): Path<String>,
    Json(body): Json<Outside>,
) -> Answer<queue::WeeklyUsage> {
    Ok(Json(
        change(&app, move |db| {
            routing::set_outside(db, &profile, body.monday, body.previous, body.total)
        })
        .await?,
    ))
}

#[derive(Deserialize)]
struct Rules {
    only_here: bool,
    daily_limit: Option<u32>,
}

async fn set_rules(State(app): App, Json(new): Json<Rules>) -> Answer {
    let limits = Limits {
        only_here: new.only_here,
        daily: new.daily_limit,
    };
    change(&app, move |db| queue::set_limits(db, &limits)).await?;
    rules(State(app)).await
}

async fn list(State(app): App) -> Answer<Vec<Post>> {
    Ok(Json(with_db(&app, |db| db.posts(1000)).await?))
}

/// What the files say comes first, so that nobody approves a text that just changed. What the
/// rules refuse is the reader's to fix, not a fault in Davandi.
pub(crate) async fn change<T: Send + 'static>(
    app: &Arc<Syncer>,
    f: impl FnOnce(&Db) -> Result<T> + Send + 'static,
) -> Result<T, Problem> {
    let db = Arc::clone(&app.db);
    let run = move || {
        let db = lock(&db);
        sync_files(&db);
        let done = f(&db);
        sync_files(&db);
        done
    };
    tokio::task::spawn_blocking(run)
        .await
        .map_err(anyhow::Error::from)?
        .map_err(|e| {
            let code = if e.is::<Changed>() {
                StatusCode::CONFLICT
            } else {
                StatusCode::BAD_REQUEST
            };
            Problem(code, e.to_string())
        })
}

#[derive(Deserialize)]
struct NewPost {
    versions: Vec<Draft>,
}

/// Every file is there, and no larger than its platform takes.
pub(crate) fn known_files(drafts: &[Draft]) -> Result<()> {
    for d in drafts {
        let format = formats::find(&d.platform, &d.format);
        for file in d.files() {
            let size = media_path(file)
                .and_then(|p| p.metadata().ok())
                .context("That picture or video isn't there any more. Add it again.")?
                .len();
            if let Some(f) = format {
                f.fits(d, file, size)?;
            }
        }
    }
    Ok(())
}

async fn create(State(app): App, Json(new): Json<NewPost>) -> Answer<Post> {
    let post = change(&app, move |db| {
        known_files(&new.versions)?;
        queue::save(db, Who::User, None, None, &new.versions, Utc::now())
    });
    Ok(Json(post.await?))
}

#[derive(Deserialize)]
struct Edit {
    revision: i64,
    versions: Vec<Draft>,
}

async fn save(State(app): App, Path(id): Path<i64>, Json(e): Json<Edit>) -> Answer<Post> {
    let post = change(&app, move |db| {
        known_files(&e.versions)?;
        queue::save(
            db,
            Who::User,
            Some(id),
            Some(e.revision),
            &e.versions,
            Utc::now(),
        )
    });
    Ok(Json(post.await?))
}

/// None once nothing of the post is left.
async fn delete(State(app): App, Path(id): Path<i64>) -> Answer<Option<Post>> {
    Ok(Json(
        change(&app, move |db| queue::delete(db, Who::User, id, Utc::now())).await?,
    ))
}

#[derive(Deserialize)]
struct Plan {
    revision: i64,
    account: String,
    /// None for at once
    at: Option<DateTime<Utc>>,
}

async fn schedule(State(app): App, Path(id): Path<i64>, Json(plan): Json<Plan>) -> Answer<Post> {
    let post = change(&app, move |db| {
        let offset = notify::local_offset_min();
        let when = plan.at.map_or(When::Now, When::At);
        db.all_or_nothing(|db| {
            queue::review(db, id, plan.revision, &plan.account)?;
            queue::schedule(db, Who::User, id, when, None, Utc::now(), offset)
        })
    });
    Ok(Json(post.await?))
}

#[derive(Deserialize)]
struct Selected {
    version: i64,
    at: DateTime<Utc>,
    account: String,
}

#[derive(Deserialize)]
struct Selection {
    revision: i64,
    plans: Vec<Selected>,
}

impl Selection {
    fn schedule(self, db: &Db, post: i64, now: DateTime<Utc>, offset: i32) -> Result<Post> {
        db.all_or_nothing(|db| {
            anyhow::ensure!(!self.plans.is_empty(), "Choose at least one destination.");
            let mut ids = std::collections::HashSet::new();
            // Check every row against the one snapshot before advancing the revision.
            for item in &self.plans {
                let owner = queue::review(db, item.version, self.revision, &item.account)?;
                anyhow::ensure!(
                    owner == post && ids.insert(item.version),
                    "Review the selected destinations."
                );
            }
            let current = queue::known(db, post)?;
            for item in self.plans {
                let v = current
                    .versions
                    .iter()
                    .find(|v| v.id == item.version)
                    .context("Unknown destination.")?;
                let platform = &v.draft.platform;
                let name = platforms::find(platform).map_or(platform.as_str(), |p| p.name);
                queue::schedule(
                    db,
                    Who::User,
                    item.version,
                    When::At(item.at),
                    None,
                    now,
                    offset,
                )
                .map_err(|e| anyhow::anyhow!("{name} — {e}"))?;
            }
            queue::known(db, post)
        })
    }
}

async fn schedule_selected(
    State(app): App,
    Path(post): Path<i64>,
    Json(selection): Json<Selection>,
) -> Answer<Post> {
    let offset = notify::local_offset_min();
    Ok(Json(
        change(&app, move |db| {
            selection.schedule(db, post, Utc::now(), offset)
        })
        .await?,
    ))
}

async fn unschedule(State(app): App, Path(id): Path<i64>) -> Answer<Post> {
    Ok(Json(
        change(&app, move |db| queue::unschedule(db, id, None, Utc::now())).await?,
    ))
}

#[derive(Deserialize)]
struct Seen {
    revision: i64,
    account: String,
}

async fn approve(State(app): App, Path(id): Path<i64>, Json(seen): Json<Seen>) -> Answer<Post> {
    Ok(Json(
        change(&app, move |db| {
            db.all_or_nothing(|db| {
                queue::review(db, id, seen.revision, &seen.account)?;
                queue::approve(db, id, seen.revision, Utc::now())
            })
        })
        .await?,
    ))
}

#[derive(Deserialize)]
struct SeenVersion {
    version: i64,
    revision: i64,
    account: String,
}

#[derive(Deserialize)]
struct ReviewScope {
    account: Option<String>,
}

impl ReviewScope {
    fn check(&self, seen: &[SeenVersion]) -> Result<()> {
        if let Some(account) = &self.account {
            anyhow::ensure!(
                !account.is_empty() && seen.iter().all(|item| item.account == *account),
                "Review only posts for the selected account."
            );
        }
        Ok(())
    }
}

async fn approve_all(
    State(app): App,
    Query(scope): Query<ReviewScope>,
    Json(seen): Json<Vec<SeenVersion>>,
) -> Answer<Vec<Post>> {
    change(&app, move |db| {
        db.all_or_nothing(|db| {
            scope.check(&seen)?;
            for item in &seen {
                queue::review(db, item.version, item.revision, &item.account)?;
            }
            let seen: Vec<_> = seen.iter().map(|s| (s.version, s.revision)).collect();
            queue::approve_all(db, &seen, Utc::now())
        })
    })
    .await?;
    list(State(app)).await
}

// ---- Pictures and videos ----

const MAX_PICTURE: u64 = 8 << 20;
const MAX_VIDEO: u64 = 1 << 30;
/// The most of a video to hand over at once. The player asks for the rest.
const PIECE: u64 = 4 << 20;

fn media_dir() -> Result<PathBuf> {
    let db = default_path()?;
    Ok(db.with_file_name("media"))
}

/// Only names that Davandi gave out itself, so a name can never lead to another folder.
pub fn media_path(file: &str) -> Option<PathBuf> {
    let (name, kind) = file.split_once('.')?;
    let ours = name.len() == 43
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && ["jpg", "png", "mp4", "mov"].contains(&kind);
    ours.then(|| Some(media_dir().ok()?.join(file)))?
}

/// Told by what is inside, not by the file's name.
fn kind_of(start: &[u8]) -> Option<&'static str> {
    if start.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if start.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if start.get(4..8) == Some(b"ftyp") {
        match start.get(8..12)? {
            b"qt  " => Some("mov"),
            // The same container, with a photo from a phone or only sound in it
            b"heic" | b"heix" | b"hevc" | b"mif1" | b"msf1" | b"avif" | b"avis" | b"M4A "
            | b"M4B " => None,
            _ => Some("mp4"),
        }
    } else {
        None
    }
}

const BAD_KIND: &str = "Use a JPEG or PNG picture, or an MP4 or MOV video.";

fn too_big(kind: &str, size: u64) -> Option<&'static str> {
    let video = matches!(kind, "mp4" | "mov");
    (size > if video { MAX_VIDEO } else { MAX_PICTURE }).then_some(if video {
        "That video is over 1 GB."
    } else {
        "That picture is over 8 MB."
    })
}

async fn add_media(mut body: Body) -> Answer {
    let kept = keep(&mut body).await;
    // Whoever is still sending can't see an answer, so a refused file may come in to its end.
    while let Some(Ok(_)) = body.frame().await {}
    Ok(Json(json!({ "file": kept? })))
}

/// Written straight to disk, piece by piece, because a video doesn't belong in memory.
async fn keep(body: &mut Body) -> Result<String, Problem> {
    let bad = |m: &str| Problem(StatusCode::BAD_REQUEST, m.into());
    let dir = media_dir()?;
    std::fs::create_dir_all(&dir).map_err(anyhow::Error::from)?;
    let name = random()?;
    let part = Part(dir.join(format!("{name}.part")));
    let mut file = std::fs::File::create(&part.0).map_err(anyhow::Error::from)?;
    let (mut start, mut size, mut kind) = (Vec::new(), 0u64, None);
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|_| bad("The file didn't arrive whole. Try again."))?;
        let Some(bytes) = frame.data_ref() else {
            continue;
        };
        if kind.is_none() {
            start.extend_from_slice(&bytes[..bytes.len().min(16)]);
            if start.len() >= 12 {
                kind = Some(kind_of(&start).ok_or_else(|| bad(BAD_KIND))?);
            }
        }
        size += bytes.len() as u64;
        if let Some(why) = too_big(kind.unwrap_or_default(), size) {
            return Err(bad(why));
        }
        file.write_all(bytes).map_err(anyhow::Error::from)?;
    }
    let kind = kind.ok_or_else(|| bad(BAD_KIND))?;
    let file = format!("{name}.{kind}");
    std::fs::rename(&part.0, dir.join(&file)).map_err(anyhow::Error::from)?;
    Ok(file)
}

/// Takes the unfinished file away again if the upload stops anywhere.
struct Part(PathBuf);
impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

async fn media(Path(file): Path<String>, headers: HeaderMap) -> Result<Response, Problem> {
    let gone = || Problem(StatusCode::NOT_FOUND, "Nothing here.".into());
    let path = media_path(&file).filter(|p| p.exists()).ok_or_else(gone)?;
    let asked = headers
        .get(header::RANGE)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("bytes=")?.split_once('-'))
        .and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok())));
    let (bytes, from, size) = blocking(move || {
        let mut f = std::fs::File::open(path)?;
        let size = f.metadata()?.len();
        let (from, to) = match asked {
            Some((a, b)) => (a, b.unwrap_or(u64::MAX).min(a.saturating_add(PIECE - 1))),
            None => (0, u64::MAX),
        };
        f.seek(SeekFrom::Start(from.min(size)))?;
        let mut bytes = Vec::new();
        f.take(to.saturating_sub(from).saturating_add(1))
            .read_to_end(&mut bytes)?;
        Ok((bytes, from, size))
    })
    .await?;
    let mime = formats::content_type(&file);
    let len = bytes.len() as u64;
    let mut res = Body::from(bytes).into_response();
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if asked.is_some() {
        if from >= size {
            return Ok(StatusCode::RANGE_NOT_SATISFIABLE.into_response());
        }
        let range = format!("bytes {from}-{}/{size}", from + len - 1);
        h.insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&range).map_err(anyhow::Error::from)?,
        );
        *res.status_mut() = StatusCode::PARTIAL_CONTENT;
    }
    Ok(res)
}

/// Files that no post uses, once they are a day old. A younger one may belong to a post that is
/// just being written.
fn clean_media(db: &Db) -> Result<()> {
    let used = db.media_in_use()?;
    let Ok(all) = std::fs::read_dir(media_dir()?) else {
        return Ok(());
    };
    for f in all.filter_map(Result::ok) {
        let name = f.file_name().to_string_lossy().into_owned();
        let ours = media_path(&name).is_some() || name.ends_with(".part");
        let old = f
            .metadata()?
            .modified()?
            .elapsed()
            .is_ok_and(|a| a.as_secs() > 86_400);
        if ours && old && !used.contains(&name) {
            std::fs::remove_file(f.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_a_destination_preserves_limits_but_requires_explicit_engagement_permission()
    -> Result<()> {
        let db = Db::in_memory();
        db.set_meta("post_x_account", Some(r#"{"name":"Home","key":"home"}"#))?;
        db.set_meta("post_x_others", Some(r#"[{"name":"Work","key":"work"}]"#))?;
        db.set_meta("agent_accounts", Some(r#"{"owner":{"x":"home"}}"#))?;
        db.set_meta(
            "agent_policies",
            Some(r#"{"owner":{"weekly":5,"engagement":true}}"#),
        )?;
        let settings: AgentSettings = serde_json::from_value(json!({
            "restricted": true, "assignments":{"owner":{"x":["home","work"]}}
        }))?;
        settings.save(&db)?;
        let saved = queue::policies(&db)?;
        assert_eq!(saved["owner"].weekly, Some(5));
        assert!(!saved["owner"].engagement);
        Ok(())
    }

    #[test]
    fn filtered_review_rejects_other_accounts_before_approval() {
        let seen = ["one", "two"].map(|account| SeenVersion {
            version: 1,
            revision: 1,
            account: account.into(),
        });
        let scope = ReviewScope {
            account: Some("one".into()),
        };
        assert!(scope.check(&seen[..1]).is_ok());
        assert!(scope.check(&seen).is_err());
        assert!(ReviewScope { account: None }.check(&seen).is_ok());
    }

    #[test]
    fn running_survives_silent_ticks_and_expires_after_shutdown() -> Result<()> {
        let db = Db::in_memory();
        let start = DateTime::parse_from_rfc3339("2026-12-01T12:00:00Z")?.to_utc();
        assert!(!recent(&db, start, RUNNING_SECS)?);
        for second in 0..=120 {
            let now = start + chrono::Duration::seconds(second);
            if second % TICK.as_secs() as i64 == 0 {
                heartbeat(&db, now)?;
            }
            assert!(recent(&db, now, RUNNING_SECS)?, "offline at {second}s");
        }
        assert!(!recent(
            &db,
            start + chrono::Duration::seconds(120 + RUNNING_SECS),
            RUNNING_SECS
        )?);
        heartbeat(&db, start)?;
        assert!(recent(&db, start, RUNNING_SECS)?);
        Ok(())
    }

    #[test]
    fn a_photo_or_a_sound_in_a_videos_clothes_is_not_a_video() {
        let of = |brand: &[u8]| kind_of(&[b"\0\0\0\x18ftyp", brand].concat());
        assert_eq!((of(b"isom"), of(b"qt  ")), (Some("mp4"), Some("mov")));
        for brand in [b"heic", b"mif1", b"avif", b"M4A "] {
            assert_eq!(of(brand), None);
        }
        assert_eq!(of(b"mp"), None);
    }

    #[test]
    fn files_of_every_picture_and_cover_stay_in_use() -> Result<()> {
        let db = Db::in_memory();
        let mut draft: Draft = serde_json::from_value(json!({
            "platform": "bluesky", "format": "post", "title": "", "text": "Hi", "comments": [],
            "repo": "", "tag": "", "media": "a.png", "alt": "One",
            "more_pictures": [{ "media": "b.png" }, { "media": "c.png", "alt": "Three" }],
        }))?;
        let save = |d: &Draft| {
            let one = std::slice::from_ref(d);
            queue::save(&db, Who::User, None, None, one, Utc::now())
        };
        assert_eq!(save(&draft)?.versions[0].draft, draft);
        draft.extra.cover = Some("d.jpg".into());
        draft.extra.more_pictures.clear();
        save(&draft)?;
        let mut used = db.media_in_use()?;
        used.sort();
        assert_eq!(used, ["a.png", "b.png", "c.png", "d.jpg"]);
        assert_eq!(draft.files().collect::<Vec<_>>(), ["a.png", "d.jpg"]);
        Ok(())
    }

    #[test]
    fn only_davandis_own_file_names_lead_anywhere() {
        let name = "a".repeat(43);
        assert!(media_path(&format!("{name}.png")).is_some());
        for bad in [
            "",
            "x.png",
            "../davandi.db",
            &format!("{name}.db"),
            &format!("{}/.png", "a".repeat(42)),
            &format!("{name}.png/.."),
        ] {
            assert!(media_path(bad).is_none(), "{bad}");
        }
        assert_eq!(kind_of(b"\0\0\0\x18ftypmp42"), Some("mp4"));
        assert_eq!(kind_of(b"\0\0\0\x18ftypqt  "), Some("mov"));
        assert_eq!(kind_of(b"<svg onload=1>"), None);
    }

    #[test]
    fn selected_destinations_are_scheduled_together_or_left_unchanged() -> Result<()> {
        let db = Db::in_memory();
        let now = Utc::now();
        let mut drafts = Vec::new();
        for platform in ["linkedin", "threads"] {
            db.set_meta(
                &platforms::place(platform),
                Some(r#"{"key":"example","name":"Test"}"#),
            )?;
            drafts.push(Draft {
                platform: platform.into(),
                format: "post".into(),
                text: "Hello".into(),
                ..Default::default()
            });
        }
        let post = queue::save(&db, Who::User, None, None, &drafts, now)?;
        let schedule = |second| {
            Selection {
                revision: post.revision,
                plans: post
                    .versions
                    .iter()
                    .zip([now + chrono::Duration::hours(1), second])
                    .map(|(v, at)| Selected {
                        version: v.id,
                        at,
                        account: "example".into(),
                    })
                    .collect(),
            }
            .schedule(&db, post.id, now, 0)
        };
        assert!(schedule(now).is_err());
        assert_eq!(queue::known(&db, post.id)?.revision, post.revision);
        let updated = schedule(now + chrono::Duration::hours(2))?;
        assert!(updated.versions.iter().all(|v| v.approved));
        assert_ne!(updated.versions[0].due_at, updated.versions[1].due_at);
        assert!(schedule(now + chrono::Duration::hours(3)).is_err());
        Ok(())
    }
}
