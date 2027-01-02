//! The accounts that posts go to. The dashboard connects them, and the clock keeps them working.
//!
//! Each login is in the Keychain. The database holds only what may be shown: the account's name,
//! when its login ends, and what is wrong with it.

use crate::key;
use crate::posts::media_path;
use crate::sync::Syncer;
use crate::web::{Answer, App, Problem, blocking, challenge, random};
use anyhow::{Context, Result, ensure};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{post, put};
use axum::{Json, Router};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use davandi_history::db::{Db, Draft};
use davandi_history::lock;
use davandi_posting::net::{Net, SignedOut};
pub use davandi_posting::platforms::Shown;
use davandi_posting::platforms::{self, Connected, Files, Given, Platform, Publisher, place};
use davandi_posting::{Outlet, Sent};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// After a renewal that didn't work, such as offline, the next try waits this long.
const RETRY_MIN: i64 = 60;

/// The Keychain and SQLite cannot commit together. Check the saved key on
/// every load so even an interrupted account change cannot redirect a post.
#[derive(Serialize, Deserialize)]
struct StoredLogin {
    key: String,
    login: String,
}

fn account_key(platform: &str, subject: &str) -> String {
    if subject.trim().is_empty() {
        return String::new();
    }
    challenge(&format!("davandi/{platform}/{subject}"))
}

pub fn destinations(db: &Db) -> Result<BTreeMap<String, Vec<Shown>>> {
    let mut out = BTreeMap::new();
    for p in platforms::ALL.iter().filter(|p| p.publisher.is_some()) {
        let accounts = platforms::accounts(db, p.id)?;
        if !accounts.is_empty() {
            out.insert(p.id.to_owned(), accounts);
        }
    }
    Ok(out)
}

/// A single summary per platform for clients that only display a connection status.
/// Posting always looks up the exact key.
pub fn all(db: &Db) -> Result<BTreeMap<String, Shown>> {
    let mut out = BTreeMap::new();
    for (id, mut accounts) in destinations(db)? {
        let i = accounts.iter().position(Shown::is_ready).unwrap_or(0);
        out.insert(id, accounts.swap_remove(i));
    }
    Ok(out)
}

/// The platforms that posts really go out to.
pub fn working(all: &BTreeMap<String, Shown>) -> Vec<&str> {
    let ok = all.iter().filter(|(_, a)| a.is_ready());
    ok.map(|(id, _)| id.as_str()).collect()
}

fn find(db: &Db, id: &str, key: &str) -> Result<Option<Shown>> {
    Ok(platforms::accounts(db, id)?
        .into_iter()
        .find(|a| a.account.key == key))
}

/// The original login stays under the platform name. Other slots are permanent,
/// never an index into a list that can change.
pub(crate) fn slot(db: &Db, id: &str, key: &str) -> Result<String> {
    let primary = db.meta(&place(id))?;
    let first = match primary {
        Some(raw) => serde_json::from_str::<Shown>(&raw)?.account.key == key,
        None => db.meta(&platforms::others(id))?.is_none(),
    };
    if first {
        Ok(id.to_owned())
    } else {
        ensure!(
            !key.is_empty()
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
            "Verify the new account before adding it."
        );
        Ok(format!("{id}_{key}"))
    }
}

fn store(db: &Db, id: &str, key: &str, account: Option<&Shown>) -> Result<()> {
    if slot(db, id, key)? == id {
        let json = account.map(serde_json::to_string).transpose()?;
        return db.set_meta(&place(id), json.as_deref());
    }
    let name = platforms::others(id);
    let raw = db.meta(&name)?;
    let mut list: Vec<Shown> = serde_json::from_str(raw.as_deref().unwrap_or("[]"))?;
    match (list.iter().position(|a| a.account.key == key), account) {
        (Some(i), Some(a)) => list[i] = a.clone(),
        (None, Some(a)) => list.push(a.clone()),
        (Some(i), None) => {
            list.remove(i);
        }
        (None, None) => return Ok(()),
    }
    let json = (!list.is_empty())
        .then(|| serde_json::to_string(&list))
        .transpose()?;
    db.set_meta(&name, json.as_deref())
}

fn show(db: &Db, platform: &str, a: &Shown) -> Result<()> {
    store(db, platform, &a.account.key, Some(a))
}

fn net(platform: &Platform) -> Net<'static> {
    // Tests point a debug build at a stand-in. A release build always talks to the platform.
    #[cfg(debug_assertions)]
    if let Ok(base) = std::env::var("DAVANDI_FAKE_SOCIAL") {
        return Net::stand_in(platform, &base);
    }
    Net::new(platform)
}

/// One change to the logins at a time. A renewal uses the old login up, so a second one beside
/// it, or a disconnect in the middle, would leave a broken one behind.
static CHANGE: Mutex<()> = Mutex::new(());

fn posts_to(id: &str) -> Result<(&'static Platform, &'static dyn Publisher)> {
    let p = platforms::find(id).context("Davandi doesn't know this platform.")?;
    let publisher = p
        .publisher
        .with_context(|| format!("Davandi can't post to {} yet.", p.name))?;
    Ok((p, publisher))
}

// The Keychain operation finishes before we take the database lock. A failed
// health refresh must not interrupt a token renewal or change its outcome.
fn observed<T>(_db: &Mutex<Db>, result: Result<T>) -> Result<T> {
    #[cfg(target_os = "macos")]
    key::access::refresh(_db);
    result
}

fn keep_login(db: &Mutex<Db>, p: &Platform, new: Connected) -> Result<()> {
    let saved = StoredLogin {
        key: new.account.key.clone(),
        login: new.login,
    };
    let slot = slot(&lock(db), p.id, &saved.key)?;
    observed(
        db,
        key::save_posting(&slot, &serde_json::to_string(&saved)?),
    )?;
    let shown = Shown {
        account: new.account,
        problem: None,
    };
    lock(db).all_or_nothing(|db| {
        show(db, p.id, &shown)?;
        db.set_meta(&format!("post_{slot}_tried"), None)?;
        db.set_meta(&format!("post_{slot}_said"), None)
    })
}

fn connect(db: &Mutex<Db>, id: &str, given: &Given) -> Result<()> {
    let (p, publisher) = posts_to(id)?;
    let _change = lock(&CHANGE);
    let mut new = publisher.connect(&net(p), given, Utc::now())?;
    new.account.key = account_key(id, &new.account.key);
    ensure!(
        !new.account.key.is_empty() || platforms::accounts(&lock(db), id)?.is_empty(),
        "The new account could not be verified. Your existing logins have been kept."
    );
    keep_login(db, p, new)
}

fn select(db: &Db, id: &str, key: Option<&str>) -> Result<String> {
    let accounts = platforms::accounts(db, id)?;
    if let Some(key) = key {
        ensure!(
            accounts.iter().any(|a| a.account.key == key),
            "This account isn't connected."
        );
        return Ok(key.to_owned());
    }
    ensure!(accounts.len() == 1, "Choose the account to disconnect.");
    Ok(accounts[0].account.key.clone())
}

fn disconnect(db: &Mutex<Db>, id: &str, account: Option<&str>) -> Result<()> {
    let (p, publisher) = posts_to(id)?;
    let _change = lock(&CHANGE);
    let key = select(&lock(db), id, account)?;
    let slot = slot(&lock(db), id, &key)?;
    if let Some(raw) = observed(db, key::load_posting(&slot))? {
        // Only an unverified account can use the format from before account binding.
        let login = match serde_json::from_str::<StoredLogin>(&raw) {
            Ok(saved) if saved.key == key => saved.login,
            Err(_) if key.is_empty() => raw,
            _ => anyhow::bail!("The saved account changed. Verify it before disconnecting."),
        };
        if let Err(e) = publisher.leave(&net(p), &login) {
            eprintln!("{} wasn't told about the disconnect: {e:#}", p.name);
        }
        observed(db, key::remove_posting(&slot))?;
    }
    lock(db).all_or_nothing(|db| {
        db.hold_for_account_disconnect(id, &key)?;
        store(db, id, &key, None)?;
        db.set_meta(&format!("post_{slot}_tried"), None)?;
        db.set_meta(&format!("post_{slot}_said"), None)
    })
}

/// The platform refused the login. That's saved, so that the dashboard can say it, and nothing
/// more is sent there.
fn note_refusal<T>(db: &Mutex<Db>, id: &str, expected: &str, r: Result<T>) -> Result<T> {
    if let Err(e) = &r
        && e.is::<SignedOut>()
    {
        let db = lock(db);
        if let Some(mut a) = find(&db, id, expected)? {
            a.problem = Some(e.to_string());
            show(&db, id, &a)?;
        }
    }
    r
}

fn checked_login(raw: &str, shown: &Shown, expected: &str) -> Result<String> {
    let saved = serde_json::from_str::<StoredLogin>(raw)
        .ok()
        .filter(|s| shown.is_ready() && shown.account.key == expected && s.key == expected)
        .context("The posting account changed. Check it and approve the post again.")?;
    Ok(saved.login)
}

/// The login, renewed first if its time has come.
fn login(
    db: &Mutex<Db>,
    net: &Net,
    p: &Platform,
    publisher: &dyn Publisher,
    expected: &str,
) -> Result<String> {
    let _change = lock(&CHANGE);
    let missing = || format!("{} isn't connected.", p.name);
    let shown = find(&lock(db), p.id, expected)?.with_context(missing)?;
    let slot = slot(&lock(db), p.id, expected)?;
    let raw = observed(db, key::load_posting(&slot))?.with_context(missing)?;
    let login = checked_login(&raw, &shown, expected)?;
    if shown.account.renew_at.is_none_or(|t| t > Utc::now()) {
        return Ok(login);
    }
    match publisher.renew(net, &login, &shown.account, Utc::now()) {
        Ok(new) => {
            ensure!(
                new.account.key == expected,
                "The account changed during renewal. Connect it again."
            );
            let login = new.login.clone();
            keep_login(db, p, new)?;
            Ok(login)
        }
        // One that still works for a while can be renewed another time.
        Err(e) if !e.is::<SignedOut>() && shown.account.ends_at.is_some_and(|t| t > Utc::now()) => {
            eprintln!("{} login not renewed: {e:#}", p.name);
            Ok(login)
        }
        Err(e) => note_refusal(db, p.id, expected, Err(e)),
    }
}

/// Reuse the exact account and token renewal path used to publish the original.
pub(crate) fn with_publisher<T>(
    db: &Mutex<Db>,
    platform: &str,
    key: &str,
    run: impl FnOnce(&dyn Publisher, &Net, &str) -> Result<T>,
) -> Result<T> {
    let (p, publisher) = posts_to(platform)?;
    let net = net(p);
    let credential = login(db, &net, p, publisher, key)?;
    note_refusal(db, platform, key, run(publisher, &net, &credential))
}

struct Connection {
    db: Arc<Mutex<Db>>,
    key: String,
    platform: &'static Platform,
    publisher: &'static dyn Publisher,
}

impl Outlet for Connection {
    fn account_key(&self) -> &str {
        &self.key
    }

    fn platform(&self) -> &'static str {
        self.platform.id
    }
    fn post(&self, draft: &Draft, may: &dyn Fn() -> Result<()>) -> Result<Sent> {
        let files = Files::of(draft, media_path)?;
        let net = net(self.platform).asking(may);
        let login = login(&self.db, &net, self.platform, self.publisher, &self.key)?;
        let sent = self.publisher.post(&net, &login, draft, &files);
        note_refusal(&self.db, self.platform.id, &self.key, sent)
    }
    fn comment(&self, after: &str, text: &str) -> Result<String> {
        let net = net(self.platform);
        let login = login(&self.db, &net, self.platform, self.publisher, &self.key)?;
        let sent = self.publisher.comment(&net, &login, after, text);
        note_refusal(&self.db, self.platform.id, &self.key, sent)
    }
}

pub fn outlets(db: &Arc<Mutex<Db>>) -> Result<Vec<Arc<dyn Outlet>>> {
    let mut out: Vec<Arc<dyn Outlet>> = Vec::new();
    for (id, accounts) in destinations(&lock(db))? {
        let (platform, publisher) = posts_to(&id)?;
        for a in accounts.into_iter().filter(Shown::is_ready) {
            out.push(Arc::new(Connection {
                db: Arc::clone(db),
                key: a.account.key,
                platform,
                publisher,
            }));
        }
    }
    Ok(out)
}

/// Renews what would otherwise end while nothing is posted, and marks what has ended.
pub fn keep(db: &Mutex<Db>, now: DateTime<Utc>) {
    if let Err(e) = try_keep(db, now) {
        eprintln!("Accounts not checked: {e:#}");
    }
}

fn try_keep(db: &Mutex<Db>, now: DateTime<Utc>) -> Result<()> {
    let all = destinations(&lock(db))?;
    for (id, accounts) in all {
        let (p, publisher) = posts_to(&id)?;
        for mut a in accounts.into_iter().filter(|a| a.problem.is_none()) {
            if a.account.ends_at.is_some_and(|t| t <= now) {
                a.problem = Some(format!("The {} token has ended. Make a new one.", p.name));
                let db = lock(db);
                if find(&db, &id, &a.account.key)?
                    .is_some_and(|current| current.account == a.account)
                {
                    show(&db, &id, &a)?;
                }
                continue;
            }
            if !a.account.renew_idle || a.account.renew_at.is_none_or(|t| t > now) {
                continue;
            }
            let slot = slot(&lock(db), &id, &a.account.key)?;
            let tried = format!("post_{slot}_tried");
            {
                let db = lock(db);
                let last = db
                    .meta(&tried)?
                    .and_then(|t| t.parse::<DateTime<Utc>>().ok());
                if last.is_some_and(|t| (now - t).abs() < Duration::minutes(RETRY_MIN)) {
                    continue;
                }
                let at = now.to_rfc3339_opts(SecondsFormat::Secs, true);
                db.set_meta(&tried, Some(&at))?;
            }
            if let Err(e) = login(db, &net(p), p, publisher, &a.account.key) {
                eprintln!("{} login not renewed: {e:#}", p.name);
            }
        }
    }
    Ok(())
}

// ---- The dashboard's side ----

pub fn routes(port: u16) -> Router<Arc<Syncer>> {
    Router::new()
        .route("/accounts/{platform}", put(paste).delete(leave))
        .route(
            "/accounts/{platform}/sign-in",
            post(async move |app, id, headers, body| sign_in(app, id, headers, body, port).await),
        )
}

fn bad(e: impl std::fmt::Display) -> Problem {
    Problem(StatusCode::BAD_REQUEST, format!("{e:#}"))
}

fn needs_keychain() -> Result<(), Problem> {
    if key::can_save() {
        return Ok(());
    }
    Err(bad("Connecting an account works only on a Mac for now."))
}

#[derive(Deserialize)]
struct Pasted {
    /// The handle, for a platform that wants one beside the password
    user: Option<String>,
    organization: Option<String>,
    token: String,
}

/// Tries the token on the platform first, and saves it only if the platform accepts it.
async fn paste(State(app): App, Path(id): Path<String>, Json(body): Json<Pasted>) -> Answer {
    needs_keychain()?;
    tokio::task::spawn_blocking(move || {
        let given = match (&body.user, &body.organization) {
            (None, Some(org)) if ["linkedin", "facebook"].contains(&&*id) => Given::Page {
                token: &body.token,
                organization: org,
            },
            (_, Some(_)) => anyhow::bail!("Only LinkedIn and Facebook have Pages."),
            (Some(user), None) => Given::Password {
                user,
                password: &body.token,
            },
            (None, None) => Given::Token(&body.token),
        };
        connect(&app.db, &id, &given)
    })
    .await
    .map_err(anyhow::Error::from)?
    .map_err(|e| {
        // It was never connected, so "connect it again" would be the wrong advice.
        if let Some(SignedOut(name)) = e.downcast_ref() {
            return bad(format!(
                "{name} doesn't accept this token. Copy it again, or make a new one."
            ));
        }
        bad(e)
    })?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct Leave {
    account: Option<String>,
}

async fn leave(State(app): App, Path(id): Path<String>, Query(q): Query<Leave>) -> Answer {
    tokio::task::spawn_blocking(move || {
        disconnect(&app.db, &id, q.account.as_deref())?;
        let _ = lock(&app.joining).take_if(|j| j.platform == id);
        Ok::<(), anyhow::Error>(())
    })
    .await
    .map_err(anyhow::Error::from)?
    .map_err(bad)?;
    Ok(Json(json!({})))
}

/// Between sending the user to the platform and the platform sending them back.
pub struct Joining {
    platform: String,
    client: String,
    secret: String,
    state: String,
    verifier: String,
    redirect: String,
    /// Where the dashboard was open, since its settings belong to that address.
    back_to: String,
    since: DateTime<Utc>,
}

/// The user's own app on the platform. A platform that shows its secret only once can go without
/// both the next time.
#[derive(Deserialize)]
struct SignIn {
    client: Option<String>,
    secret: Option<String>,
    /// The account to sign in to again.
    account: Option<String>,
}

/// The app that this account was connected with, or else the one that reads its numbers.
fn own_app(
    db: &Mutex<Db>,
    id: &str,
    publisher: &dyn Publisher,
    account: Option<&str>,
) -> Result<(String, String)> {
    let slot = match account {
        Some(key) => Some(slot(&lock(db), id, key)?),
        None => None,
    };
    let saved = slot
        .map(|s| observed(db, key::load_posting(&s)))
        .transpose()?
        .flatten();
    let app = saved
        .and_then(|raw| serde_json::from_str::<StoredLogin>(&raw).ok())
        .and_then(|saved| publisher.own_app(&saved.login));
    if let Some(app) = app {
        return Ok(app);
    }
    let reads = (id == "youtube").then(key::load_youtube).transpose()?;
    let reads = reads.flatten().context("Choose the app to sign in with.")?;
    Ok((reads.client.client_id, reads.client.client_secret))
}

/// What went wrong when the platform sent the user back, for the page that asked.
const PROBLEM: &str = "post_sign_in_problem";

pub fn sign_in_problem(db: &Db) -> Result<Option<String>> {
    db.meta(PROBLEM)
}

/// Makes the one-time secrets and answers with the address of the platform's own sign-in page.
async fn sign_in(
    State(app): App,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<SignIn>,
    port: u16,
) -> Answer {
    needs_keychain()?;
    let (p, publisher) = posts_to(&id).map_err(bad)?;
    let (state, verifier) = (random()?, random()?);
    let (client, secret) = match body.client {
        Some(client) => (client, body.secret.unwrap_or_default()),
        None => {
            let (db, account) = (Arc::clone(&app.db), body.account);
            tokio::task::spawn_blocking(move || own_app(&db, p.id, publisher, account.as_deref()))
                .await
                .map_err(anyhow::Error::from)?
                .map_err(bad)?
        }
    };
    let client = client.trim().to_owned();
    let redirect = match publisher.comes_home() {
        true => format!("http://127.0.0.1:{port}"),
        false => format!("http://127.0.0.1:{port}/callback/{}", p.id),
    };
    let url = publisher
        .sign_in_url(&client, &redirect, &state, &challenge(&verifier))
        .map_err(bad)?;
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    *lock(&app.joining) = Some(Joining {
        platform: id,
        client,
        secret,
        state,
        verifier,
        redirect,
        back_to: format!("http://{host}/{}", p.id),
        since: Utc::now(),
    });
    Ok(Json(json!({ "url": url })))
}

#[derive(Deserialize)]
pub struct FromPlatform {
    pub state: Option<String>,
    pub code: Option<String>,
}

/// Which platform the user comes back from when it sends them to the bare address.
pub fn comes_from(app: &Syncer, state: &str) -> Option<String> {
    let joining = lock(&app.joining);
    let j = joining.as_ref().filter(|j| j.state == state)?;
    Some(j.platform.clone())
}

/// Where a platform sends the user back to.
pub async fn back(
    State(app): App,
    Path(id): Path<String>,
    Query(q): Query<FromPlatform>,
) -> Response {
    // Works once, only for the sign-in that was started here, and only for a while.
    let started = lock(&app.joining)
        .take_if(|j| j.platform == id && q.state.as_ref() == Some(&j.state))
        .filter(|j| (Utc::now() - j.since).num_minutes().abs() < 30);
    let Some(j) = started else {
        let known = posts_to(&id).map_or("", |(p, _)| p.id);
        return Redirect::to(&format!("/{known}?sign-in=expired")).into_response();
    };
    let Some(code) = q.code else {
        return Redirect::to(&format!("{}?sign-in=declined", j.back_to)).into_response();
    };
    let back = j.back_to.clone();
    let db = Arc::clone(&app.db);
    let done = blocking(move || {
        let given = Given::SignIn {
            client: &j.client,
            secret: &j.secret,
            code: &code,
            verifier: &j.verifier,
            redirect: &j.redirect,
        };
        connect(&app.db, &j.platform, &given)
    })
    .await;
    let problem = done.err().map(|Problem(_, message)| message);
    let ended = if problem.is_some() { "refused" } else { "done" };
    let _ = blocking(move || lock(&db).set_meta(PROBLEM, problem.as_deref())).await;
    Redirect::to(&format!("{back}?sign-in={ended}")).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_approved_account_against_both_stores() {
        let a = account_key("linkedin", "first");
        let b = account_key("linkedin", "second");
        assert!(!a.is_empty() && a != b && a != account_key("x", "first"));
        assert!(account_key("linkedin", " ").is_empty());
        let mut shown: Shown = serde_json::from_value(json!({"name":"Test","key":a})).unwrap();
        let saved = |key: &str| json!({"key":key,"login":"fixture"}).to_string();
        assert!(checked_login(&saved(&a), &shown, &a).is_ok());
        shown.account.name = "Renamed".into();
        assert!(checked_login(&saved(&a), &shown, &a).is_ok());
        assert!(checked_login(&saved(&b), &shown, &a).is_err());
        assert!(checked_login(&saved(&a), &shown, &b).is_err());
        shown.account.key = b.clone();
        assert!(checked_login(&saved(&b), &shown, &a).is_err());
    }

    fn shown(key: &str) -> Shown {
        serde_json::from_value(json!({"name":"Same display name","key": key})).unwrap()
    }

    #[test]
    fn multiple_logins_keep_their_own_slots_even_if_the_first_leaves() -> Result<()> {
        let db = Db::in_memory();
        let a = shown("first");
        let mut b = shown("second");
        show(&db, "x", &a)?;
        assert_eq!(select(&db, "x", None)?, "first");
        show(&db, "x", &b)?;
        assert!(select(&db, "x", None).is_err());
        assert!(select(&db, "x", Some("missing")).is_err());
        assert_eq!(select(&db, "x", Some("second"))?, "second");
        assert!(slot(&db, "x", "").is_err());
        let first = slot(&db, "x", "first")?;
        let second = slot(&db, "x", "second")?;
        assert_eq!(first, "x");
        assert_ne!(second, first);
        b.account.name = "Renamed".into();
        show(&db, "x", &b)?;
        let accounts = platforms::accounts(&db, "x")?;
        assert_eq!(accounts.len(), 2);
        assert_eq!(accounts[0].account, a.account);
        assert_eq!(accounts[1].account, b.account);
        store(&db, "x", "first", None)?;
        assert_eq!(slot(&db, "x", "second")?, second);
        assert_eq!(select(&db, "x", None)?, "second");
        assert!(find(&db, "x", "first")?.is_none());
        store(&db, "x", "second", None)?;
        assert!(destinations(&db)?.is_empty());
        Ok(())
    }

    #[test]
    fn account_problems_leave_the_other_outlets_available() -> Result<()> {
        let db = Db::in_memory();
        show(&db, "x", &shown("a"))?;
        show(&db, "x", &shown("b"))?;
        let db = Arc::new(Mutex::new(db));
        let both = outlets(&db)?;
        assert_eq!(
            both.iter().map(|a| a.account_key()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        let denied = note_refusal::<()>(&db, "x", "a", Err(SignedOut("X").into()));
        assert!(denied.is_err());
        assert!(find(&lock(&db), "x", "a")?.unwrap().problem.is_some());
        assert!(find(&lock(&db), "x", "b")?.unwrap().problem.is_none());
        let one = outlets(&db)?;
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].account_key(), "b");
        assert_eq!(destinations(&lock(&db))?["x"].len(), 2);
        Ok(())
    }

    #[test]
    fn old_logins_wait_for_verification() {
        let db = Db::in_memory();
        db.set_meta(&place("linkedin"), Some(r#"{"name":"Older account"}"#))
            .unwrap();
        let accounts = all(&db).unwrap();
        let old = &accounts["linkedin"];
        assert!(old.problem.is_some());
        assert!(working(&accounts).is_empty());
        assert!(checked_login("{}", old, "").is_err());
    }
}
