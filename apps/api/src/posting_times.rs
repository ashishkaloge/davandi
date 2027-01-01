//! Reusable local wall times are suggestions, never instructions to send.
use crate::accounts;
use anyhow::{Result, ensure};
use davandi_history::db::Db;
use davandi_posting::platforms::Shown;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize, Serialize, Eq, PartialEq, Ord, PartialOrd)]
pub struct Time {
    pub(crate) day: u8,
    pub(crate) at: String,
}

#[derive(Deserialize)]
pub struct Change {
    account: String,
    times: Vec<Time>,
}

fn key(account: &str) -> String {
    format!("posting_times_{account}")
}

impl Change {
    pub fn save(mut self, db: &Db) -> Result<()> {
        db.all_or_nothing(|db| {
            ensure!(
                accounts::destinations(db)?
                    .values()
                    .flatten()
                    .any(|a| a.is_ready() && a.account.key == self.account),
                "Choose a connected account."
            );
            for t in &self.times {
                ensure!(
                    t.day < 7
                        && t.at.len() == 5
                        && chrono::NaiveTime::parse_from_str(&t.at, "%H:%M")
                            .is_ok_and(|time| time.format("%H:%M").to_string() == t.at),
                    "Choose a weekday and valid time."
                );
            }
            self.times.sort();
            self.times.dedup();
            let data = (!self.times.is_empty())
                .then(|| serde_json::to_string(&self.times))
                .transpose()?;
            db.set_meta(&key(&self.account), data.as_deref())
        })
    }
}

// MCP passes only the accounts assigned to the requesting profile.
pub fn for_accounts(
    db: &Db,
    accounts: &BTreeMap<String, Vec<Shown>>,
) -> Result<BTreeMap<String, Vec<Time>>> {
    let mut times = BTreeMap::new();
    for account in accounts.values().flatten() {
        let id = &account.account.key;
        if let Some(raw) = db.meta(&key(id))? {
            times.insert(id.clone(), serde_json::from_str(&raw)?);
        }
    }
    Ok(times)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_deduplicated_validated_and_private_to_the_account() -> Result<()> {
        let db = Db::in_memory();
        db.set_meta(
            "post_threads_account",
            Some(r#"{"key":"one","name":"Test"}"#),
        )?;
        let save = |account: &str, day, at: &str| {
            Change {
                account: account.into(),
                times: (0..2).map(|_| Time { day, at: at.into() }).collect(),
            }
            .save(&db)
        };
        save("one", 6, "00:00")?;
        assert!(save("two", 3, "12:45").is_err());
        assert!(save("one", 7, "01:30").is_err());
        assert!(save("one", 0, "25:30").is_err());
        let all = accounts::destinations(&db)?;
        assert_eq!(for_accounts(&db, &all)?["one"].len(), 1);
        assert!(for_accounts(&db, &BTreeMap::new())?.is_empty());
        Change {
            account: "one".into(),
            times: vec![],
        }
        .save(&db)?;
        assert!(for_accounts(&db, &all)?.is_empty());
        Ok(())
    }
}
