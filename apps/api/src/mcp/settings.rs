//! Posting settings an agent may change after the user's yes in this chat. It changes only its
//! own profile. The switch that requires approval in Davandi stays in the dashboard.
use crate::posts::AgentSettings;
use crate::routing;
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Local, Weekday};
use davandi_history::db::{Db, Status};
use davandi_posting::queue::{self, Grant, Limits, Policy};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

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
            let before = scheduled(db, name)?;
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
            let after = scheduled(db, name)?;
            let held = before.total.saturating_sub(after.total);
            ensure!(
                held == 0,
                "Nothing changed. Scheduled posts that would wait for approval again: {held}. Switching from shared accounts requires a new review. Check the assignments in Settings → Posting."
            );
            ensure!(
                after.over_limit.is_subset(&before.over_limit),
                "Nothing changed. The weekly limit would prevent a scheduled post from going out. Check the accounts and limit in Settings → Posting."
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

#[derive(Default)]
struct Schedule {
    total: usize,
    over_limit: BTreeSet<i64>,
}

// A weekly limit covers all posts on these accounts, including dashboard approvals.
// Compare version IDs so an existing conflict doesn't prevent an unrelated change.
fn scheduled(db: &Db, name: &str) -> Result<Schedule> {
    let posts = db.matching_posts(usize::MAX >> 1, |v| v.status == Status::Scheduled)?;
    let mut result = Schedule::default();
    let limit = queue::policies(db)?.get(name).and_then(|p| p.weekly);
    let grants = routing::assignments(db)?
        .and_then(|mut m| m.remove(name))
        .unwrap_or_default();
    let keys = queue::account_keys(&grants);
    let mut weeks = BTreeMap::new();
    for v in posts.into_iter().flat_map(|p| p.versions) {
        result.total += 1;
        let Some(max) = limit else { continue };
        if !keys.contains(&v.draft.account) {
            continue;
        }
        let due = v
            .due_at
            .context("Missing scheduled time.")?
            .parse::<DateTime<Local>>()?;
        let monday = due.date_naive().week(Weekday::Mon).first_day();
        if let std::collections::btree_map::Entry::Vacant(entry) = weeks.entry(monday) {
            // None includes the scheduled post and its follow-up comments in the total.
            let usage = queue::weekly_usage(db, name, &keys, max, monday, None)?;
            entry.insert(usage.exceeds_limit(0));
        }
        if weeks[&monday] {
            result.over_limit.insert(v.id);
        }
    }
    Ok(result)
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
    fn two_scheduled(assigned: bool) -> Result<Db> {
        let db = Db::in_memory();
        db.set_meta(&platforms::place("x"), Some(r#"{"key":"a","name":"One"}"#))?;
        db.set_meta(
            &platforms::others("x"),
            Some(r#"[{"key":"b","name":"Two"}]"#),
        )?;
        if assigned {
            routing::set(
                &db,
                Some(serde_json::from_value(json!({"claude":{"x":["a","b"]}}))?),
            )?;
        }
        let who = Who::Agent(if assigned { "claude" } else { "Claude" });
        let now = Utc::now();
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
        assert_eq!(scheduled(&db, "claude")?.total, 2);
        Ok(db)
    }

    fn apply(db: &Db, v: Value) -> Result<Value> {
        db.all_or_nothing(|db| change(v).save(db, Some("claude")))
    }

    #[test]
    fn keeping_assigned_accounts_keeps_approved_posts() -> Result<()> {
        let db = two_scheduled(true)?;
        let said = apply(
            &db,
            json!({"accounts":["a","b"],"allow_replies":true,"weekly_limit":20,"daily_limit":8,"user_approval":"do it"}),
        )?;
        assert_eq!(scheduled(&db, "claude")?.total, 2);
        assert_eq!(said["daily_limit_for_agents"], 8);
        assert_eq!(said["policy"], json!({"weekly":20,"engagement":true}));
        assert!(said["tell_the_user"].is_null());
        Ok(())
    }

    #[test]
    fn shared_client_name_is_not_a_profile_approval() -> Result<()> {
        let db = two_scheduled(false)?;
        let e = apply(&db, json!({"accounts":["a","b"],"user_approval":"yes"}));
        assert!(e.unwrap_err().to_string().contains("again: 2."));
        assert!(routing::assignments(&db)?.is_none());
        assert_eq!(scheduled(&db, "claude")?.total, 2);
        // The same switch in the dashboard deliberately returns both to review.
        routing::set(
            &db,
            Some(serde_json::from_value(json!({"claude":{"x":["a","b"]}}))?),
        )?;
        assert_eq!(scheduled(&db, "claude")?.total, 0);
        Ok(())
    }

    #[test]
    fn a_new_weekly_conflict_rolls_back_every_setting() -> Result<()> {
        let db = two_scheduled(true)?;
        apply(&db, json!({"weekly_limit":2,"user_approval":"yes"}))?;
        let e = apply(
            &db,
            json!({"daily_limit":8,"weekly_limit":1,"allow_replies":true,"user_approval":"yes"}),
        );
        assert!(e.unwrap_err().to_string().contains("weekly limit"));
        assert_eq!(queue::limits(&db)?.daily, Some(queue::DAILY_LIMIT));
        let policy = &queue::policies(&db)?["claude"];
        assert_eq!(policy.weekly, Some(2));
        assert!(!policy.engagement);
        assert_eq!(scheduled(&db, "claude")?.total, 2);
        Ok(())
    }

    #[test]
    fn an_existing_weekly_conflict_does_not_block_an_unrelated_change() -> Result<()> {
        let db = two_scheduled(true)?;
        db.set_meta("agent_policies", Some(r#"{"claude":{"weekly":1}}"#))?;
        assert_eq!(scheduled(&db, "claude")?.over_limit.len(), 2);
        let said = apply(&db, json!({"allow_replies":true,"user_approval":"yes"}))?;
        assert_eq!(said["policy"], json!({"weekly":1,"engagement":true}));
        assert_eq!(scheduled(&db, "claude")?.total, 2);
        Ok(())
    }

    #[test]
    fn a_choice_that_would_hold_posts_changes_nothing() -> Result<()> {
        let db = two_scheduled(true)?;
        let e = apply(
            &db,
            json!({"accounts":["a"],"daily_limit":8,"user_approval":"do it"}),
        );
        assert!(e.unwrap_err().to_string().contains("again: 1."));
        assert_eq!(scheduled(&db, "claude")?.total, 2);
        assert!(queue::assigned(
            &routing::assignments(&db)?.unwrap()["claude"],
            "x",
            "b"
        ));
        assert_eq!(queue::limits(&db)?.daily, Some(queue::DAILY_LIMIT));
        Ok(())
    }

    #[test]
    fn needs_a_yes_a_known_account_and_chat_approval() -> Result<()> {
        let db = two_scheduled(false)?;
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
