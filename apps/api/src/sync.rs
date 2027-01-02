//! Keeps the history up to date while Davandi is running.

use crate::{key, notify, update};
use anyhow::Result;
use chrono::{DateTime, SecondsFormat, Utc};
use davandi_history::{
    db::{Db, YouTubeSession},
    lock,
};
use davandi_sources::youtube::{Client, SignedOut, YouTube};
use davandi_sources::{Source, github::GitHub};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

pub const EVERY_MIN: i64 = 60;
const RETRY_MIN: i64 = 10;
/// How often to look at the clock. Checking real time, instead of sleeping for an hour, means
/// a Mac that just woke up catches up within a minute.
const TICK: Duration = Duration::from_secs(60);

/// Between sending the user to Google and Google sending them back.
pub struct SigningIn {
    pub session: YouTubeSession,
    pub state: String,
    pub verifier: String,
    pub client: Client,
    pub redirect: String,
    /// Where the dashboard was open, since its settings belong to that address.
    pub back_to: String,
    pub since: DateTime<Utc>,
}

pub struct Syncer {
    pub db: Arc<Mutex<Db>>,
    pub signing_in: Mutex<Option<SigningIn>>,
    /// The same for a platform that posts are sent to.
    pub joining: Mutex<Option<crate::accounts::Joining>>,
    /// Serialises Keychain changes without locking history while Google revokes access.
    pub youtube_change: Mutex<()>,
    running: AtomicBool,
    asked: Notify,
}

impl Syncer {
    pub fn new(db: Arc<Mutex<Db>>) -> Self {
        Self {
            db,
            signing_in: Mutex::new(None),
            joining: Mutex::new(None),
            youtube_change: Mutex::new(()),
            running: AtomicBool::new(false),
            asked: Notify::new(),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    /// Asks for a sync now. If one is running, another follows it.
    pub fn ask(&self) {
        self.asked.notify_one();
    }

    pub async fn run(self: Arc<Self>, manual_update: bool) {
        // A slow network request must not delay clock-based cleanup.
        tokio::join!(
            self.run_syncs(),
            self.check_saved(manual_update),
            self.check_clock(),
            self.look_for_updates()
        );
    }

    async fn look_for_updates(&self) {
        loop {
            let db = Arc::clone(&self.db);
            let looked = tokio::task::spawn_blocking(move || update::check(&db, Utc::now())).await;
            if let Ok(Err(e)) = looked {
                eprintln!("Couldn't look for a new version: {e:#}");
            }
            tokio::time::sleep(TICK).await;
        }
    }

    async fn check_saved(&self, _manual_update: bool) {
        #[cfg(target_os = "macos")]
        {
            let db = Arc::clone(&self.db);
            if !matches!(
                tokio::task::spawn_blocking(move || key::access::check_saved(&db, _manual_update))
                    .await,
                Ok(Ok(()))
            ) {
                eprintln!("Couldn't check access to saved sign-ins.");
            }
        }
    }

    async fn check_clock(&self) {
        loop {
            let db = Arc::clone(&self.db);
            let _ = tokio::task::spawn_blocking(move || say_what_is_due(&db)).await;
            tokio::time::sleep(TICK).await;
        }
    }

    async fn run_syncs(&self) {
        loop {
            let mut asked = false;
            if !SOURCES
                .iter()
                .any(|p| should_sync(&lock(&self.db), Utc::now(), p, false))
            {
                tokio::select! {
                    () = self.asked.notified() => asked = true,
                    () = tokio::time::sleep(TICK) => continue,
                }
            }
            self.running.store(true, Ordering::Release);
            let db = Arc::clone(&self.db);
            let _ = tokio::task::spawn_blocking(move || sync_all(&db, asked)).await;
            self.running.store(false, Ordering::Release);
        }
    }
}

/// Each source keeps its own times and its own error, under its own prefix, so that trouble with
/// one never holds up the other. GitHub's has no prefix because it came first.
const SOURCES: [&str; 2] = ["", "youtube_"];

fn should_sync(db: &Db, now: DateTime<Utc>, prefix: &str, asked: bool) -> bool {
    let flag = if prefix.is_empty() {
        "has_key"
    } else {
        "youtube_connected"
    };
    matches!(db.meta(flag), Ok(Some(_))) && (asked || is_due(db, now, prefix))
}

fn sync_all(db: &Mutex<Db>, asked: bool) {
    for prefix in SOURCES {
        if !should_sync(&lock(db), Utc::now(), prefix, asked) {
            continue;
        }
        if let Err(e) = sync_once(db, prefix) {
            eprintln!("Sync didn't finish: {e:#}");
        }
    }
}

fn say_what_is_due(db: &Mutex<Db>) {
    if let Err(e) = expire_youtube(&mut lock(db), Utc::now()) {
        eprintln!("YouTube cleanup didn't finish: {e:#}");
    }
    let offset = notify::local_offset_min();
    let notes = notify::due(&lock(db), Utc::now(), offset);
    show(notes);
}

/// A notification that can't be shown never stops a sync.
fn show(notes: Result<Vec<notify::Note>>) {
    let sent = notes.and_then(|list| list.iter().try_for_each(notify::send));
    if let Err(e) = sent
        && notify::CAN_SEND
    {
        eprintln!("Notification not shown: {e:#}");
    }
}

/// When the next round is planned, for the dashboard to show. None before the first one.
pub fn next_sync(db: &Db) -> Option<String> {
    let after = |key: &str, min: i64| -> Option<DateTime<Utc>> {
        let t: DateTime<Utc> = db.meta(key).ok()??.parse().ok()?;
        Some(t + chrono::Duration::minutes(min))
    };
    let next = after("last_sync", EVERY_MIN)?.max(after("last_try", RETRY_MIN)?);
    Some(next.to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn is_due(db: &Db, now: DateTime<Utc>, prefix: &str) -> bool {
    let since = |key: &str| -> Option<i64> {
        let t: DateTime<Utc> = db.meta(&format!("{prefix}{key}")).ok()??.parse().ok()?;
        Some((now - t).num_minutes())
    };
    let ok = since("last_sync");
    match (since("last_try"), ok) {
        // Negative means the clock was moved back; treat that as due.
        (Some(tried), _) if (0..RETRY_MIN).contains(&tried) => false,
        (_, Some(done)) => !(0..EVERY_MIN).contains(&done),
        _ => true,
    }
}

/// One full round for one source. The outcome is saved, so the dashboard can say what happened.
fn sync_once(db: &Mutex<Db>, prefix: &str) -> Result<()> {
    let now = || Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
    let session = {
        let mut db = lock(db);
        if !prefix.is_empty() {
            expire_youtube(&mut db, Utc::now())?;
        }
        db.set_meta(&format!("{prefix}last_try"), Some(&now()))?;
        db.youtube_session()
    };
    let result = if prefix.is_empty() {
        sync_github(db)
    } else {
        sync_youtube(db, session)
    };
    finish_sync(&mut lock(db), prefix, session, Utc::now(), result)
}

fn finish_sync(
    db: &mut Db,
    prefix: &str,
    session: YouTubeSession,
    now: DateTime<Utc>,
    result: Result<bool>,
) -> Result<()> {
    if !prefix.is_empty() {
        // A late error or success belongs to the old connection too.
        if db.youtube_session() != session || expire_youtube(db, now)? {
            return Ok(());
        }
        if !matches!(result, Ok(false)) {
            keep_youtubes_rules(db, now, result.as_ref().err())?;
        }
    }
    match &result {
        // Not connected. That isn't an error: the dashboard offers to connect it.
        Ok(false) => {}
        Ok(true) => {
            db.set_meta(
                &format!("{prefix}last_sync"),
                Some(&now.to_rfc3339_opts(SecondsFormat::Secs, true)),
            )?;
            db.set_meta(&format!("{prefix}last_error"), None)?;
        }
        Err(e) => db.set_meta(&format!("{prefix}last_error"), Some(&e.to_string()))?,
    }
    result.map(|_| ())
}

fn sync_github(db: &Mutex<Db>) -> Result<bool> {
    let Some(k) = key::load()? else {
        return Ok(false);
    };
    let before = notify::Before::take(&lock(db), Utc::now())?;
    let result = GitHub::new(k).sync(db);
    // Even after a failure, since the parts that did arrive won't be new next time.
    let news = before.news(&lock(db), Utc::now());
    show(news);
    result.map(|()| true)
}

/// YouTube lets these numbers be kept only while the channel's owner allows it, and names and
/// titles for 30 days after they were last read.
const KEEP_DAYS: i64 = 30;

fn sync_youtube(db: &Mutex<Db>, session: YouTubeSession) -> Result<bool> {
    let Some(login) = key::load_youtube()? else {
        return Ok(false);
    };
    YouTube::new(login, session).sync(db)?;
    Ok(true)
}

pub fn youtube_connected(db: &mut Db) -> Result<()> {
    db.invalidate_youtube_session();
    for key in [
        "youtube_last_error",
        "youtube_signed_out_at",
        "youtube_expired",
        "youtube_said",
        "youtube_sign_in_problem",
    ] {
        db.set_meta(key, None)?;
    }
    db.set_meta("youtube_connected", Some("1"))
}

pub fn disconnect_youtube(db: &mut Db) -> Result<()> {
    db.invalidate_youtube_session();
    db.delete_youtube()
}

/// The day the numbers have to go, once Google has ended the access.
pub fn youtube_deleted_after(db: &Db) -> Result<Option<DateTime<Utc>>> {
    Ok(db
        .meta("youtube_signed_out_at")?
        .and_then(|t| t.parse::<DateTime<Utc>>().ok())
        .map(|t| t + chrono::Duration::days(KEEP_DAYS)))
}

/// Once recorded, the deadline survives offline retries and restarts. Keep the
/// client available for signing back in, without starting another grace period.
pub fn expire_youtube(db: &mut Db, now: DateTime<Utc>) -> Result<bool> {
    if !youtube_deleted_after(db)?.is_some_and(|deadline| deadline <= now) {
        return Ok(false);
    }
    disconnect_youtube(db)?;
    db.set_meta("youtube_connected", Some("1"))?;
    db.set_meta("youtube_expired", Some("1"))?;
    Ok(true)
}

fn keep_youtubes_rules(
    db: &mut Db,
    now: DateTime<Utc>,
    error: Option<&anyhow::Error>,
) -> Result<()> {
    let Some(error) = error else {
        db.set_meta("youtube_expired", None)?;
        return db.set_meta("youtube_signed_out_at", None);
    };
    if error.is::<SignedOut>()
        && db.meta("youtube_signed_out_at")?.is_none()
        && db.meta("youtube_expired")?.is_none()
    {
        let at = now.to_rfc3339_opts(SecondsFormat::Secs, true);
        db.set_meta("youtube_signed_out_at", Some(&at))?;
    }
    if db
        .meta("youtube_last_sync")?
        .and_then(|t| t.parse::<DateTime<Utc>>().ok())
        .is_some_and(|last| (now - last).num_days() >= KEEP_DAYS)
    {
        db.delete_youtube_titles()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_sources_do_not_wake_or_read_the_keychain() -> Result<()> {
        let db = Db::in_memory();
        for asked in [false, true] {
            for prefix in SOURCES {
                assert!(!should_sync(&db, Utc::now(), prefix, asked));
            }
        }
        db.set_meta("has_key", Some("1"))?;
        assert!(should_sync(&db, Utc::now(), "", false));
        assert!(!should_sync(&db, Utc::now(), "youtube_", true));
        Ok(())
    }

    #[test]
    fn syncs_hourly_and_retries_sooner_after_a_failure() {
        let db = Db::in_memory();
        let now: DateTime<Utc> = "2026-12-26T10:00:00Z".parse().unwrap();
        assert!(is_due(&db, now, ""));
        db.set_meta("last_try", Some("2026-12-26T09:55:00Z"))
            .unwrap();
        assert!(!is_due(&db, now, ""));
        db.set_meta("last_try", Some("2026-12-26T09:45:00Z"))
            .unwrap();
        assert!(is_due(&db, now, ""));
        db.set_meta("last_sync", Some("2026-12-26T09:45:00Z"))
            .unwrap();
        assert!(!is_due(&db, now, ""));
        assert_eq!(next_sync(&db).as_deref(), Some("2026-12-26T10:45:00Z"));
        db.set_meta("last_sync", Some("2026-12-26T08:59:00Z"))
            .unwrap();
        assert!(is_due(&db, now, ""));
    }

    fn periods() -> [davandi_history::db::Period; 1] {
        [davandi_history::db::Period {
            period: "2026-12-01".into(),
            numbers: davandi_history::db::ChannelNumbers {
                views: 10,
                ..Default::default()
            },
        }]
    }

    #[test]
    fn disconnect_rejects_delayed_data_and_status_even_after_reconnecting() {
        for reconnect in [false, true] {
            let db = Mutex::new(Db::in_memory());
            youtube_connected(&mut lock(&db)).unwrap();
            let old = lock(&db).youtube_session();
            old.writer(&db)
                .unwrap()
                .save_periods("old", &periods())
                .unwrap();
            std::thread::scope(|scope| {
                let (send, receive) = std::sync::mpsc::channel();
                let db = &db;
                let late = scope.spawn(move || {
                    receive.recv().unwrap();
                    let saved = old
                        .writer(db)
                        .and_then(|mut db| db.save_periods("old", &periods()));
                    assert!(saved.is_err());
                    for outcome in [Ok(true), Err(anyhow::anyhow!(SignedOut))] {
                        finish_sync(&mut lock(db), "youtube_", old, Utc::now(), outcome).unwrap();
                    }
                });
                disconnect_youtube(&mut lock(db)).unwrap();
                if reconnect {
                    youtube_connected(&mut lock(db)).unwrap();
                    let current = lock(db).youtube_session();
                    current
                        .writer(db)
                        .unwrap()
                        .save_periods("new", &periods())
                        .unwrap();
                }
                send.send(()).unwrap();
                late.join().unwrap();
            });
            let db = lock(&db);
            assert!(db.periods("old", false, "").unwrap().is_empty());
            assert_eq!(
                db.periods("new", false, "").unwrap().len(),
                usize::from(reconnect)
            );
            for key in [
                "youtube_signed_out_at",
                "youtube_last_sync",
                "youtube_last_error",
            ] {
                assert!(db.meta(key).unwrap().is_none());
            }
        }
    }

    #[test]
    fn offline_on_day_31_does_not_extend_the_deadline() {
        let mut db = Db::in_memory();
        let start = "2026-12-02T00:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let session = db.youtube_session();
        db.save_periods("one", &periods()).unwrap();
        let signed_out = anyhow::anyhow!(SignedOut).context("while reading the channel");
        assert!(finish_sync(&mut db, "youtube_", session, start, Err(signed_out)).is_err());
        let offline = || Err(anyhow::anyhow!("offline"));
        assert!(
            finish_sync(
                &mut db,
                "youtube_",
                session,
                start + chrono::Duration::days(29),
                offline()
            )
            .is_err()
        );
        assert_eq!(db.periods("one", false, "").unwrap().len(), 1);
        finish_sync(
            &mut db,
            "youtube_",
            session,
            start + chrono::Duration::days(31),
            offline(),
        )
        .unwrap();
        assert!(db.periods("one", false, "").unwrap().is_empty());
        assert!(db.meta("youtube_expired").unwrap().is_some());
        assert!(db.meta("youtube_last_error").unwrap().is_none());
    }

    #[test]
    fn signing_back_in_before_expiry_keeps_the_numbers() {
        let mut db = Db::in_memory();
        db.save_periods("one", &periods()).unwrap();
        db.set_meta("youtube_signed_out_at", Some("2026-12-02T00:00:00Z"))
            .unwrap();
        youtube_connected(&mut db).unwrap();
        assert!(!expire_youtube(&mut db, "2027-01-02T00:00:00Z".parse().unwrap()).unwrap());
        assert_eq!(db.periods("one", false, "").unwrap().len(), 1);
    }

    #[test]
    fn youtube_goes_once_access_has_been_gone_for_30_days() {
        let mut db = Db::in_memory();
        let at = |t: &str| -> DateTime<Utc> { t.parse().unwrap() };
        let gone = anyhow::anyhow!(SignedOut);
        db.set_meta("youtube_last_sync", Some("2026-12-01T00:00:00Z"))
            .unwrap();
        db.set_meta("youtube_channel", Some("{}")).unwrap();
        db.set_meta("youtube_last_7", Some("{}")).unwrap();
        keep_youtubes_rules(&mut db, at("2026-12-02T00:00:00Z"), Some(&gone)).unwrap();
        keep_youtubes_rules(&mut db, at("2026-12-31T12:00:00Z"), Some(&gone)).unwrap();
        assert!(db.meta("youtube_channel").unwrap().is_none(), "names go");
        assert!(db.meta("youtube_last_7").unwrap().is_some());
        assert!(expire_youtube(&mut db, at("2027-01-01T00:00:00Z")).unwrap());
        assert!(db.meta("youtube_last_7").unwrap().is_none(), "numbers go");

        assert!(!expire_youtube(&mut db, at("2027-01-02T00:00:00Z")).unwrap());
        keep_youtubes_rules(&mut db, at("2027-01-02T00:00:00Z"), Some(&gone)).unwrap();
        assert!(youtube_deleted_after(&db).unwrap().is_none());

        // Being offline is not being signed out.
        youtube_connected(&mut db).unwrap();
        let offline = anyhow::anyhow!("couldn't reach YouTube");
        db.set_meta("youtube_last_7", Some("{}")).unwrap();
        keep_youtubes_rules(&mut db, at("2027-06-01T00:00:00Z"), Some(&offline)).unwrap();
        assert!(db.meta("youtube_last_7").unwrap().is_some());
    }
}
