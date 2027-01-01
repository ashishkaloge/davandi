//! The same exact destinations govern profile access, limits and delivery.
use super::stamp;
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Utc};
use davandi_history::db::Db;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A single key keeps the original settings and API representation.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Grant {
    One(String),
    Many(Vec<String>),
}

impl Grant {
    pub fn keys(&self) -> &[String] {
        match self {
            Self::One(key) => std::slice::from_ref(key),
            Self::Many(keys) => keys,
        }
    }
}

pub type Grants = BTreeMap<String, Grant>;
pub type Assignments = BTreeMap<String, Grants>;

pub fn assignments(db: &Db) -> Result<Option<Assignments>> {
    Ok(db
        .meta("agent_accounts")?
        .map(|s| serde_json::from_str(&s))
        .transpose()?)
}

pub fn assigned(grants: &Grants, platform: &str, account: &str) -> bool {
    !account.is_empty()
        && grants
            .get(platform)
            .is_some_and(|grant| grant.keys().iter().any(|key| key == account))
}

pub fn account_keys(grants: &Grants) -> Vec<String> {
    grants.values().flat_map(Grant::keys).cloned().collect()
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pauses {
    pub all: bool,
    revision: u64,
    accounts: BTreeMap<String, BTreeMap<String, AccountPause>>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountPause {
    paused: bool,
    revision: u64,
}

impl Pauses {
    pub fn read(db: &Db) -> Result<Self> {
        Ok(db
            .meta("posting_pauses")?
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .context("Cannot verify posting pauses.")?
            .unwrap_or_default())
    }

    pub fn account(&self, platform: &str, key: &str) -> bool {
        self.accounts
            .get(platform)
            .and_then(|keys| keys.get(key))
            .is_some_and(|entry| entry.paused)
    }

    /// Requests approved before a pause cannot be picked up after a quick resume.
    pub fn revisions(&self, platform: &str, key: &str) -> (u64, u64) {
        let account = self.accounts.get(platform).and_then(|keys| keys.get(key));
        (self.revision, account.map_or(0, |entry| entry.revision))
    }
}

pub fn ensure_active(db: &Db, platform: &str, key: &str) -> Result<()> {
    let pauses = Pauses::read(db)?;
    ensure!(
        !pauses.all,
        "All publishing is paused in Settings → Posting."
    );
    ensure!(
        !pauses.account(platform, key),
        "Publishing for this account is paused in Settings → Posting."
    );
    Ok(())
}

/// Change just one switch. On resume, close any elapsed slots inside the same
/// transaction, even when the clock missed a tick or the computer was asleep.
pub fn set_paused(
    db: &Db,
    destination: Option<(&str, &str)>,
    paused: bool,
    now: DateTime<Utc>,
) -> Result<()> {
    db.all_or_nothing(|db| {
        let mut state = Pauses::read(db)?;
        if let Some((platform, key)) = destination {
            ensure!(
                !key.is_empty()
                    && crate::platforms::find(platform).is_some_and(|p| p.publisher.is_some())
                    && crate::platforms::accounts(db, platform)?
                        .iter()
                        .any(|a| a.account.key == key),
                "Select a connected posting account."
            );
            if state.account(platform, key) == paused {
                return Ok(());
            }
            let entry = state
                .accounts
                .entry(platform.into())
                .or_default()
                .entry(key.into())
                .or_default();
            entry.paused = paused;
            entry.revision = entry
                .revision
                .checked_add(1)
                .context("Invalid pause revision.")?;
        } else {
            if state.all == paused {
                return Ok(());
            }
            state.all = paused;
            state.revision = state
                .revision
                .checked_add(1)
                .context("Invalid pause revision.")?;
        }
        if !paused {
            db.miss_paused(destination, &stamp(now))?;
        }
        db.set_meta("posting_pauses", Some(&serde_json::to_string(&state)?))
    })
}
