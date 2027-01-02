//! Posting settings an agent may change after the user's yes in this chat. It changes only its
//! own profile. The switch that requires approval in Davandi stays in the dashboard.
use crate::posts::AgentSettings;
use crate::routing;
use anyhow::{Context, Result, ensure};
use davandi_history::db::{Db, Status};
use davandi_posting::queue::{self, Grant, Limits, Policy};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Change {
    /// Most posts all agents may plan for one day, 1 to 100. 0 means no limit. Omit to keep it.
    daily_limit: Option<u32>,
    /// Most actions in a week across this profile's accounts, 1 to 100. 0 means no limit. Omit to keep it.
    weekly_limit: Option<u32>,
    /// The complete list of account keys for this profile, from connections in get_posting_rules. Replaces its current list. Omit to keep it.
    accounts: Option<Vec<String>>,
    /// Whether this profile may send replies and likes that the user approved in chat. Omit to keep it.
    allow_replies: Option<bool>,
    /// The user's yes to exactly these changes, in their own words from this conversation. Never make one up.
    user_approval: String,
}

impl Change {
    /// Runs inside the caller's transaction, so a refused part leaves everything as it was.
    pub(super) fn save(self, db: &Db, profile: Option<&str>) -> Result<Value> {
        ensure!(
            !self.user_approval.trim().is_empty(),
            "Show the user the exact change and ask for their yes first."
        );
        let limits = queue::limits(db)?;
        ensure!(
            !limits.only_here,
            "The user approves everything in Davandi itself. Ask them to change this in Settings → Posting."
        );
        if let Some(daily) = self.daily_limit {
            ensure!(
                daily <= 100,
                "Choose a daily limit from 1 to 100, or 0 for none."
            );
            let daily = (daily > 0).then_some(daily);
            queue::set_limits(db, &Limits { daily, ..limits })?;
        }
        let mut lost = false;
        if self.accounts.is_some() || self.weekly_limit.is_some() || self.allow_replies.is_some() {
            let name = profile.context(
                "This connection has no profile. Connect the agent with a profile name first.",
            )?;
            let old = routing::assignments(db)?;
            // Going from shared to assigned accounts leaves the other profiles without any.
            lost = old.is_none();
            let mut assignments = old.unwrap_or_default();
            if let Some(keys) = self.accounts {
                ensure!(!keys.is_empty(), "Choose at least one account.");
                let all = crate::accounts::destinations(db)?;
                let mut grants = queue::Grants::new();
                for key in keys {
                    let (platform, _) = all
                        .iter()
                        .find(|(_, list)| list.iter().any(|a| a.account.key == key))
                        .context("Use account keys from connections in get_posting_rules.")?;
                    let before = grants.remove(platform).map(|g| g.keys().to_vec());
                    let mut keys = before.unwrap_or_default();
                    keys.push(key);
                    grants.insert(platform.clone(), Grant::Many(keys));
                }
                assignments.insert(name.to_owned(), grants);
            }
            ensure!(
                assignments.get(name).is_some_and(|g| !g.is_empty()),
                "Assign accounts to this profile first, with accounts."
            );
            let before = scheduled(db)?;
            let save = |policies| {
                AgentSettings {
                    restricted: true,
                    assignments: assignments.clone(),
                    policies,
                }
                .save(db)
            };
            // Without policies, a new account turns replies off. The user's own answer comes after.
            save(None)?;
            let mut policies = queue::policies(db)?;
            let policy: &mut Policy = policies.entry(name.to_owned()).or_default();
            if let Some(weekly) = self.weekly_limit {
                policy.weekly = (weekly > 0).then_some(weekly);
            }
            if let Some(allow) = self.allow_replies {
                policy.engagement = allow;
            }
            save(Some(policies))?;
            let held = before.saturating_sub(scheduled(db)?);
            ensure!(
                held == 0,
                "Nothing changed. Scheduled posts that would wait for approval again: {held}. Include their accounts, or ask the user to change this in Settings → Posting."
            );
        }
        let name = profile.unwrap_or_default();
        Ok(json!({
            "daily_limit_for_agents": queue::limits(db)?.daily,
            "profile": profile,
            "accounts": routing::assignments(db)?.and_then(|mut a| a.remove(name)),
            "policy": queue::policies(db)?.get(name),
            "tell_the_user": lost.then_some("Accounts are now assigned by agent. Other agents have no posting accounts until the user assigns them in Settings → Posting."),
        }))
    }
}

fn scheduled(db: &Db) -> Result<usize> {
    let posts = db.matching_posts(usize::MAX >> 1, |v| v.status == Status::Scheduled)?;
    Ok(posts.iter().map(|p| p.versions.len()).sum())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Utc};
    use davandi_history::db::Draft;
    use davandi_posting::platforms;
    use davandi_posting::queue::{When, Who};

    fn change(v: Value) -> Change {
        serde_json::from_value(v).unwrap()
    }

    /// Two X accounts, each with a post by Claude that the user approved in chat.
    fn two_scheduled() -> Result<Db> {
        let db = Db::in_memory();
        db.set_meta(&platforms::place("x"), Some(r#"{"key":"a","name":"One"}"#))?;
        db.set_meta(
            &platforms::others("x"),
            Some(r#"[{"key":"b","name":"Two"}]"#),
        )?;
        let (who, now) = (Who::Agent("claude"), Utc::now());
        for account in ["a", "b"] {
            let d = Draft {
                platform: "x".into(),
                format: "post".into(),
                account: account.into(),
                text: format!("Post for {account}"),
                ..Default::default()
            };
            let p = queue::save(&db, who, None, None, &[d], now)?;
            let at = When::At(now + Duration::days(2));
            queue::schedule(&db, who, p.versions[0].id, at, Some("yes"), now, 0)?;
        }
        assert_eq!(scheduled(&db)?, 2);
        Ok(db)
    }

    fn apply(db: &Db, v: Value) -> Result<Value> {
        db.all_or_nothing(|db| change(v).save(db, Some("claude")))
    }

    #[test]
    fn the_first_assignment_keeps_approved_posts() -> Result<()> {
        let db = two_scheduled()?;
        let said = apply(
            &db,
            json!({"accounts":["a","b"],"allow_replies":true,"weekly_limit":20,"daily_limit":8,"user_approval":"do it"}),
        )?;
        assert_eq!(scheduled(&db)?, 2);
        assert_eq!(said["daily_limit_for_agents"], 8);
        assert_eq!(said["policy"], json!({"weekly":20,"engagement":true}));
        assert!(said["tell_the_user"].is_string());
        Ok(())
    }

    #[test]
    fn a_choice_that_would_hold_posts_changes_nothing() -> Result<()> {
        let db = two_scheduled()?;
        let e = apply(
            &db,
            json!({"accounts":["a"],"daily_limit":8,"user_approval":"do it"}),
        );
        assert!(e.unwrap_err().to_string().contains("again: 1."));
        assert_eq!(scheduled(&db)?, 2);
        assert!(routing::assignments(&db)?.is_none());
        assert_eq!(queue::limits(&db)?.daily, Some(queue::DAILY_LIMIT));
        Ok(())
    }

    #[test]
    fn needs_a_yes_a_known_account_and_chat_approval() -> Result<()> {
        let db = two_scheduled()?;
        for v in [
            json!({"daily_limit":8,"user_approval":" "}),
            json!({"daily_limit":101,"user_approval":"yes"}),
            json!({"accounts":["unknown"],"user_approval":"yes"}),
            json!({"accounts":[],"user_approval":"yes"}),
            json!({"allow_replies":true,"user_approval":"yes"}),
        ] {
            assert!(apply(&db, v.clone()).is_err(), "{v}");
        }
        let daily = Some(5);
        queue::set_limits(
            &db,
            &Limits {
                only_here: true,
                daily,
            },
        )?;
        assert!(apply(&db, json!({"daily_limit":8,"user_approval":"yes"})).is_err());
        assert_eq!(queue::limits(&db)?.daily, Some(5));
        Ok(())
    }
}
