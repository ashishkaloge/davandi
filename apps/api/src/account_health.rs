//! Local evidence only. This report never probes a provider or opens the credential store.
use crate::{accounts, posts, routing};
use anyhow::Result;
use chrono::{Local, Utc};
use davandi_history::db::Db;
use davandi_posting::queue::{self, Pauses};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    All {
        paused: bool,
    },
    Account {
        platform: String,
        key: String,
        paused: bool,
    },
}

impl Change {
    pub fn save(self, db: &Db) -> Result<()> {
        match self {
            Self::All { paused } => queue::set_paused(db, None, paused, Utc::now()),
            Self::Account {
                platform,
                key,
                paused,
            } => queue::set_paused(db, Some((&platform, &key)), paused, Utc::now()),
        }
    }
}

pub enum Viewer<'a> {
    Dashboard,
    Agent(Option<&'a str>),
}

pub fn report(db: &Db, viewer: Viewer<'_>) -> Result<Value> {
    #[cfg(target_os = "macos")]
    let access = crate::key::access::health(db)?;
    let pauses = Pauses::read(db)?;
    let limits = queue::limits(db)?;
    let policies = queue::policies(db)?;
    let mut grants = routing::assignments(db)?;
    let mut destinations = accounts::destinations(db)?;
    if let Viewer::Agent(profile) = viewer
        && let Some(routes) = &mut grants
    {
        routes.retain(|name, _| Some(name.as_str()) == profile);
        for (platform, rows) in &mut destinations {
            rows.retain(|row| {
                routes
                    .values()
                    .any(|g| queue::assigned(g, platform, &row.account.key))
            });
        }
    }

    // Include a disconnected grant in the same scope, without guessing its old display name.
    let mut assigned = BTreeMap::<_, Vec<_>>::new();
    let today = Local::now().date_naive();
    for (profile, group) in grants.iter().flatten() {
        let policy = policies.get(profile);
        let week = policy
            .and_then(|p| p.weekly)
            .map(|max| {
                queue::weekly_usage(db, profile, &queue::account_keys(group), max, today, None)
            })
            .transpose()?;
        let assignment = json!({
            "profile":profile, "week":week,
            "engagement": !limits.only_here && policy.is_some_and(|p| p.engagement)
        });
        for (platform, grant) in group {
            for key in grant.keys() {
                assigned
                    .entry((platform.as_str(), key.as_str()))
                    .or_default()
                    .push(assignment.clone());
            }
        }
    }

    let mut result = Vec::new();
    let mut append = |platform: &str,
                      key: &str,
                      account: Option<&accounts::Shown>,
                      profiles: Vec<Value>|
     -> Result<()> {
        let (pending, scheduled, next) = db.account_queue(platform, key)?;
        let ends_at = account.and_then(|a| a.account.ends_at);
        #[cfg(target_os = "macos")]
        let (checking, blocked) = match &access {
            None => (true, false),
            Some(ids) => (
                false,
                account.is_some() && crate::key::access::posting_blocked(db, ids, platform, key)?,
            ),
        };
        #[cfg(not(target_os = "macos"))]
        let (checking, blocked) = (false, false);
        let problem = match account {
            None => Some("Disconnected. Reconnect the original account."),
            Some(_) if ends_at.is_some_and(|at| at <= Utc::now()) => {
                Some("Login expired. Reconnect this account.")
            }
            Some(a) if !a.is_ready() => Some("Check this connection in Davandi."),
            Some(_) if checking => Some("Checking saved sign-in access."),
            Some(_) if blocked => Some("macOS blocked this saved sign-in."),
            _ => None,
        };
        let paused = pauses.account(platform, key);
        result.push(json!({
            "platform":platform, "key":key, "name":account.map(|a| &a.account.name),
            "ready":problem.is_none(), "problem":problem, "ends_at":ends_at,
            "keychain_blocked":blocked,
            "renew_idle":account.is_some_and(|a| a.account.renew_idle),
            "paused":paused, "pending":pending, "scheduled":scheduled,
            "next_at":next, "assignments":profiles
        }));
        Ok(())
    };
    for (platform, list) in &destinations {
        for row in list {
            let key = row.account.key.as_str();
            let profiles = assigned
                .remove(&(platform.as_str(), key))
                .unwrap_or_default();
            append(platform, key, Some(row), profiles)?;
        }
    }
    for ((platform, key), profiles) in assigned {
        append(platform, key, None, profiles)?;
    }
    Ok(json!({
        "paused":pauses.all, "accounts":result, "restricted":grants.is_some(),
        "only_here":limits.only_here, "daily_limit":limits.daily, "running":posts::is_running(db)?
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use davandi_history::db::{Draft, Status};
    use davandi_posting::queue::{When, Who};

    fn two_accounts() -> Result<Db> {
        let db = Db::in_memory();
        db.set_meta("post_x_account", Some(r#"{"name":"First","key":"one"}"#))?;
        db.set_meta(
            "post_x_others",
            Some(r#"[{"name":"Second","key":"two"},{"name":"Private","key":"other"}]"#),
        )?;
        db.set_meta(
            "agent_accounts",
            Some(r#"{"writer":{"x":"one"},"private":{"x":"other"}}"#),
        )?;
        db.set_meta("agent_policies", Some(r#"{"writer":{"weekly":2}}"#))?;
        Ok(db)
    }

    fn draft(key: &str) -> Draft {
        Draft {
            platform: "x".into(),
            format: "post".into(),
            text: "Unpublished text".into(),
            account: key.into(),
            ..Default::default()
        }
    }

    #[test]
    fn multiple_accounts_require_a_choice_and_share_limits_but_keep_separate_approvals()
    -> Result<()> {
        let db = two_accounts()?;
        let set = |keys: Value| {
            routing::set(
                &db,
                Some(serde_json::from_value(
                    json!({"writer":{"x":keys},"private":{"x":"other"}}),
                )?),
            )
        };
        for invalid in [json!([]), json!(["one", "one"]), json!(["one", "unknown"])] {
            assert!(set(invalid).is_err());
        }
        let mut single = draft("");
        routing::Scope::for_agent(&db, Some("writer"))?.bind(&db, &mut single)?;
        assert_eq!(single.account, "one");
        set(json!(["one", "two"]))?;
        let scope = routing::Scope::for_agent(&db, Some("writer"))?;
        assert_eq!(scope.accounts(&db)?["x"].len(), 2);
        assert!(scope.bind(&db, &mut draft("")).is_err());
        assert!(scope.bind(&db, &mut draft("other")).is_err());
        let who = Who::Agent("writer");
        let now = Utc::now();
        let plan = |key| -> Result<_> {
            let mut d = draft(key);
            scope.bind(&db, &mut d)?;
            let p = queue::save(&db, who, None, None, &[d], now)?;
            queue::schedule(
                &db,
                who,
                p.versions[0].id,
                When::Now,
                Some("Approved"),
                now,
                0,
            )
        };
        let first = plan("one")?;
        let second = plan("two")?;
        assert_eq!(
            routing::week(&db, "writer", now.with_timezone(&Local).date_naive())?.davandi,
            2
        );
        assert!(queue::check_week(&db, "two", None, now, 1).is_err());
        queue::set_paused(&db, Some(("x", "two")), true, now)?;
        let report = db.read_snapshot(|db| report(db, Viewer::Agent(Some("writer"))))?;
        let rows = report["accounts"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["scheduled"], 1);
        assert_eq!(rows[0]["paused"], false);
        assert_eq!(rows[1]["paused"], true);
        assert_eq!(rows[1]["assignments"][0]["week"]["davandi"], 2);
        for private in [
            "Private",
            "private",
            "other",
            "Unpublished text",
            "Approved",
        ] {
            assert!(!report.to_string().contains(private));
        }
        set(json!("two"))?;
        let held = queue::known(&db, first.id)?;
        assert!(!held.versions[0].approved);
        assert_eq!(held.versions[0].status, Status::Waiting);
        assert_eq!(held.versions[0].draft.account, "one");
        assert!(queue::known(&db, second.id)?.versions[0].approved);
        routing::set(&db, None)?;
        assert!(!queue::known(&db, second.id)?.versions[0].approved);
        Ok(())
    }

    #[test]
    fn disconnected_grants_are_visible_only_inside_their_scope() -> Result<()> {
        let db = two_accounts()?;
        db.set_meta("post_x_account", None)?;
        let writer = report(&db, Viewer::Agent(Some("writer")))?;
        assert_eq!(writer["accounts"].as_array().unwrap().len(), 1);
        assert_eq!(writer["accounts"][0]["ready"], false);
        assert_eq!(writer["accounts"][0]["key"], "one");
        assert!(writer["accounts"][0]["problem"].is_string());
        assert_eq!(report(&db, Viewer::Agent(None))?["accounts"], json!([]));
        assert_eq!(
            report(&db, Viewer::Dashboard)?["accounts"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert!(
            serde_json::from_value::<Change>(json!({"scope":"all","key":"one","paused":false}))
                .is_err()
        );
        assert!(serde_json::from_value::<Change>(json!({"paused":false})).is_err());
        Ok(())
    }
}
