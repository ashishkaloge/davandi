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
    let id = web::challenge(&format!("{slot}/{account}"));
    Item { slot, label, id }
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

// Check once, off the dashboard thread. A denied read records only the
// affected slot. Polling the dashboard never reads an item or opens a dialog.
pub fn check_saved(db: &Mutex<Db>, manual_update: bool) -> Result<()> {
    let slots = connected(&lock(db))?;
    for entry in slots {
        if let Err(error) = store::load(&entry.slot)
            && manual_update
            && blocked(&error)
        {
            // The Mac owns the permission dialog. A refusal leaves Settings available.
            let _serial = lock(&ACCESS);
            let _ = review_slot(&entry.slot);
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
    blocking(move || {
        let slot = selected(&lock(&syncer.db), &request.id)?;
        // A second click never queues another prompt.
        let _serial = ACCESS
            .try_lock()
            .map_err(|_| anyhow::anyhow!("Another Keychain request is in progress."))?;
        review_slot(&slot)
    })
    .await?;
    app.ask();
    Ok(Json(json!({})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use davandi_posting::platforms;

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
