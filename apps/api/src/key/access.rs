//! macOS has a single interaction switch for this process. Serialise every
//! Keychain operation. Only a manual update or a Settings request may show a dialog.
use super::{GITHUB_ACCOUNT, YOUTUBE_ACCOUNT, posting, store, system};
use crate::{
    accounts,
    web::{self, Answer, App, blocking},
};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
};
use davandi_history::{db::Db, lock};
use security_framework::{base::Error, os::macos::keychain::SecKeychain};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::BTreeSet, sync::Mutex};

static ACCESS: Mutex<()> = Mutex::new(());
static BLOCKED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub(super) fn silent<T>(slot: &str, op: impl FnOnce() -> Result<T>) -> Result<T> {
    let _serial = lock(&ACCESS);
    let _quiet = SecKeychain::disable_user_interaction()?;
    ensure!(
        !SecKeychain::user_interaction_allowed()?,
        "Cannot check Keychain access silently."
    );
    let result = op();
    match &result {
        Err(e) if blocked(e) => {
            lock(&BLOCKED).insert(slot.into());
        }
        Ok(_) => {
            lock(&BLOCKED).remove(slot);
        }
        _ => {}
    }
    result
}

pub(super) fn is_blocked(slot: &str) -> bool {
    lock(&BLOCKED).contains(slot)
}

pub(super) fn blocked(error: &anyhow::Error) -> bool {
    // Authentication failed, interaction not allowed, interaction required.
    matches!(
        error.downcast_ref::<Error>().map(|e| e.code()),
        Some(-25293 | -25308 | -25315)
    )
}

#[derive(Serialize, Debug, PartialEq)]
struct Item {
    #[serde(skip)]
    slot: String,
    label: String,
    id: String,
}

fn item(slot: String, label: String, account: &str) -> Item {
    let id = item_id(&slot, account);
    Item { slot, label, id }
}

fn item_id(slot: &str, account: &str) -> String {
    web::challenge(&format!("{slot}/{account}"))
}

// No user-supplied Keychain slot. Rebuild the list from current connection
// metadata, including the stable account key when two accounts share a platform.
fn connected(db: &Db) -> Result<Vec<Item>> {
    let mut items = vec![];
    for (flag, slot, label) in [
        ("has_key", GITHUB_ACCOUNT, "GitHub"),
        ("youtube_connected", YOUTUBE_ACCOUNT, "YouTube reports"),
    ] {
        if db.meta(flag)?.is_some() {
            items.push(item(slot.into(), label.into(), ""));
        }
    }
    for (id, destinations) in accounts::destinations(db)? {
        for a in destinations {
            let slot = accounts::slot(db, &id, &a.account.key)?;
            let name = davandi_posting::platforms::find(&id)
                .context("Unknown platform")?
                .name;
            items.push(item(
                posting(&slot),
                format!("{name} · {}", a.account.name),
                &a.account.key,
            ));
        }
    }
    Ok(items)
}

// MCP is a separate, read-only process. Share only opaque IDs, never the
// Keychain contents. A reused primary slot must not flag its new occupant.
const HEALTH: &str = "keychain_blocked_ids";
const CHECKING: &str = "checking";

pub fn begin_check(db: &Db) -> Result<()> {
    db.set_meta(HEALTH, Some(CHECKING))
}

pub fn health(db: &Db) -> Result<Option<BTreeSet<String>>> {
    match db.meta(HEALTH)?.as_deref() {
        Some(CHECKING) => Ok(None),
        Some(ids) => Ok(Some(serde_json::from_str(ids)?)),
        None => Ok(Some(BTreeSet::new())),
    }
}

pub fn posting_blocked(
    db: &Db,
    ids: &BTreeSet<String>,
    platform: &str,
    account: &str,
) -> Result<bool> {
    if ids.is_empty() {
        return Ok(false);
    }
    let slot = accounts::slot(db, platform, account)?;
    Ok(ids.contains(&item_id(&posting(&slot), account)))
}

fn remember(db: &Db, initial: bool) -> Result<()> {
    let previous = db.meta(HEALTH)?;
    if !initial && previous.as_deref() == Some(CHECKING) {
        return Ok(());
    }
    let blocked = lock(&BLOCKED).clone();
    let ids = if blocked.is_empty() {
        None
    } else {
        let ids: BTreeSet<_> = connected(db)?
            .into_iter()
            .filter(|i| blocked.contains(&i.slot))
            .map(|i| i.id)
            .collect();
        Some(serde_json::to_string(&ids)?)
    };
    if ids != previous {
        db.set_meta(HEALTH, ids.as_deref())?;
    }
    Ok(())
}

pub fn refresh(db: &Mutex<Db>) {
    if remember(&lock(db), false).is_err() {
        eprintln!("Couldn't update saved sign-in health.");
    }
}

// Check every sign-in before the first dialog. While the user decides,
// the dashboard and agents must already know which accounts are blocked.
pub fn check_saved(db: &Mutex<Db>, manual_update: bool) -> Result<()> {
    check_all(
        db,
        manual_update,
        |slot| drop(store::load(slot)),
        |id| request_access(db, id, false),
    )
}

fn check_all(
    db: &Mutex<Db>,
    manual_update: bool,
    mut check: impl FnMut(&str),
    mut review: impl FnMut(&str) -> Result<()>,
) -> Result<()> {
    let slots = connected(&lock(db))?;
    for entry in &slots {
        check(&entry.slot);
    }
    remember(&lock(db), true)?;
    if manual_update {
        for entry in slots {
            if is_blocked(&entry.slot) {
                // A cancelled request must not prevent review of the remaining accounts.
                let _ = review(&entry.id);
            }
        }
    }
    Ok(())
}

pub fn pending(db: &Db) -> Result<serde_json::Value> {
    if lock(&BLOCKED).is_empty() {
        return Ok(json!([]));
    }
    Ok(json!(
        connected(db)?
            .into_iter()
            .filter(|i| is_blocked(&i.slot))
            .collect::<Vec<_>>()
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    id: String,
}

fn selected(db: &Db, id: &str) -> Result<String> {
    let target = connected(db)?
        .into_iter()
        .find(|i| i.id == id && is_blocked(&i.slot))
        .context("This connection changed. Refresh the page.")?;
    Ok(target.slot)
}

// Callers hold ACCESS, with no database lock during the dialog.
fn review_slot(slot: &str) -> Result<()> {
    #[cfg(debug_assertions)]
    ensure!(
        std::env::var("DAVANDI_TEST_STORE").as_deref() != Ok("1"),
        "No interactive access in tests."
    );
    ensure!(
        is_blocked(slot),
        "Access already changed. Refresh the page."
    );
    let _ = system::read(slot)
        .context("Access was not granted. Your saved sign-in is unchanged.")?
        .context("This sign-in is missing. Connect the account again.")?;
    let _quiet = SecKeychain::disable_user_interaction()?;
    ensure!(
        matches!(system::read(slot), Ok(Some(_))),
        "Access is still blocked for background use. Check the sign-in before scheduling."
    );
    lock(&BLOCKED).remove(slot);
    Ok(())
}

fn request_access(db: &Mutex<Db>, id: &str, from_settings: bool) -> Result<()> {
    let slot = selected(&lock(db), id)?;
    {
        // A second click must not queue a duplicate dialog.
        let _serial = if from_settings {
            ACCESS
                .try_lock()
                .map_err(|_| anyhow::anyhow!("Another Keychain request is in progress."))?
        } else {
            lock(&ACCESS)
        };
        review_slot(&slot)?;
    }
    remember(&lock(db), false)
}

pub async fn review(State(app): App, headers: HeaderMap, Json(request): Json<Request>) -> Answer {
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if headers.get(header::ORIGIN).and_then(|v| v.to_str().ok())
        != Some(format!("http://{host}").as_str())
    {
        return Err(web::Problem(
            StatusCode::FORBIDDEN,
            "Review access in the Davandi dashboard.".into(),
        ));
    }
    let syncer = app.clone();
    blocking(move || request_access(&syncer.db, &request.id, true)).await?;
    app.ask();
    Ok(Json(json!({})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account_health::{Viewer, report};
    use davandi_posting::platforms;

    #[test]
    fn manual_update_offers_each_denied_item_and_keeps_settings_available() -> Result<()> {
        let db = Mutex::new(Db::in_memory());
        let rows = || -> Result<Vec<serde_json::Value>> {
            Ok(report(&lock(&db), Viewer::Dashboard)?["accounts"]
                .as_array()
                .unwrap()
                .clone())
        };
        check_all(
            &db,
            true,
            |_| panic!("fresh install"),
            |_| panic!("unexpected dialog"),
        )?;
        lock(&db).set_meta(
            &platforms::place("threads"),
            Some(r#"{"key":"a","name":"First"}"#),
        )?;
        lock(&db).set_meta(
            &platforms::others("threads"),
            Some(r#"[{"key":"b","name":"Second"},{"key":"c","name":"Third"}]"#),
        )?;
        begin_check(&lock(&db))?;
        assert!(rows()?.iter().all(|r| r["ready"] == false));
        let denied = |slot: &str| {
            let result: Result<()> = silent(slot, || {
                if slot.ends_with("_c") {
                    return Ok(());
                }
                Err(Error::from_code(-25308).into())
            });
            assert_eq!(result.is_ok(), slot.ends_with("_c"));
        };
        check_all(&db, false, denied, |_| panic!("background dialog"))?;
        let mut offered = vec![];
        check_all(&db, true, denied, |id| {
            let slot = selected(&lock(&db), id)?;
            offered.push(slot.clone());
            let health = rows()?;
            assert_eq!(health[0]["keychain_blocked"], true);
            assert_eq!(health[1]["ready"], false);
            assert_eq!(health[2]["ready"], true);
            if offered.len() == 1 {
                anyhow::bail!("User declined");
            }
            silent(&slot, || Ok(()))?;
            refresh(&db);
            Ok(())
        })?;
        assert_eq!(offered, ["post_threads", "post_threads_b"]);
        let remaining = pending(&lock(&db))?;
        assert_eq!(remaining.as_array().unwrap().len(), 1);
        assert_eq!(rows()?[1]["ready"], true);
        let retry = selected(&lock(&db), remaining[0]["id"].as_str().unwrap())?;
        assert_eq!(retry, offered[0]);
        silent(&retry, || Ok(()))?;
        refresh(&db);
        assert!(rows()?.iter().all(|r| r["ready"] == true));
        assert_eq!(pending(&lock(&db))?, json!([]));
        Ok(())
    }

    #[test]
    fn only_blocked_current_slots_can_request_access() -> Result<()> {
        let db = Db::in_memory();
        assert!(connected(&db)?.is_empty());
        assert!(selected(&db, "github").is_err());
        db.set_meta("has_key", Some("1"))?;
        db.set_meta("youtube_connected", Some("1"))?;
        db.set_meta(
            &platforms::place("x"),
            Some(r#"{"key":"one","name":"First"}"#),
        )?;
        db.set_meta(
            &platforms::others("x"),
            Some(r#"[{"key":"two","name":"Second"}]"#),
        )?;
        let items = connected(&db)?;
        assert_eq!(
            items.iter().map(|i| i.slot.as_str()).collect::<Vec<_>>(),
            ["github", "youtube", "post_x", "post_x_two"]
        );
        let entry = &items[3];
        assert!(selected(&db, &entry.id).is_err());
        for code in [-25293, -25308, -25315] {
            let result: Result<()> = silent(&entry.slot, || {
                ensure!(!SecKeychain::user_interaction_allowed()?);
                Err(anyhow::Error::new(Error::from_code(code)).context("blocked"))
            });
            assert!(result.is_err());
            assert_eq!(selected(&db, &entry.id)?, entry.slot);
            assert!(selected(&db, &items[2].id).is_err());
            let list = pending(&db)?;
            assert_eq!(list.as_array().unwrap().len(), 1);
            assert!(!list.to_string().contains(&entry.slot));
            db.set_meta(&platforms::others("x"), None)?;
            assert!(selected(&db, &entry.id).is_err());
            assert_eq!(pending(&db)?, json!([]));
            db.set_meta(
                &platforms::others("x"),
                Some(r#"[{"key":"two","name":"Second"}]"#),
            )?;
            silent(&entry.slot, || Ok(()))?;
            assert!(!is_blocked(&entry.slot));
        }
        Ok(())
    }
}
