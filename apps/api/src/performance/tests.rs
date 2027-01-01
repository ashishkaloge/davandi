use super::*;
use davandi_history::db::{Draft, Status, Yes};
use serde_json::json;

const AT: &str = "2026-12-02T01:00:00+05:30";

fn published(db: &Db, post: i64, platform: &str, account: &str) -> Result<i64> {
    let draft = Draft {
        platform: platform.into(),
        format: "post".into(),
        account: account.into(),
        text: "Omitted body".into(),
        ..Default::default()
    };
    db.save_draft(post, &draft)?;
    let version = db
        .post(post)?
        .unwrap()
        .version(platform, "post")
        .unwrap()
        .id;
    db.set_status(version, Status::Sent, None, None)?;
    db.set_approved(
        version,
        Some(Yes {
            account,
            at: AT,
            place: "Davandi",
            words: Some("Omitted approval"),
        }),
    )?;
    db.record_sent(version, None, AT, Some("Omitted receipt"))?;
    Ok(version)
}

fn counts(db: &Db, version: i64, latest: Option<u64>, day: u64, week: Option<u64>) -> Result<()> {
    db.save_insights(
        version,
        &json!({
            "latest":{"at":"2026-12-11T06:00:00Z","likes":latest,"impressions":200},
            "day":{"at":"2026-12-03T06:00:00Z","likes":day},
            "week": week.map(|likes| json!({"at":"2026-12-09T06:00:00Z","likes":likes}))
        })
        .to_string(),
    )
}

#[test]
fn coverage_and_deltas_are_for_same_post_and_metric_before_ranking() -> Result<()> {
    let db = Db::in_memory();
    let new = || published(&db, db.new_post(None, AT)?, "x", "one");
    let first = new()?;
    counts(&db, first, Some(5), 7, Some(3))?;
    db.set_status(first, Status::Partly, None, None)?;
    let second = new()?;
    counts(&db, second, Some(0), 0, Some(0))?;
    let third = new()?;
    counts(&db, third, None, 8, None)?;
    new()?;
    let omitted = new()?;
    db.set_destination(omitted, "changed")?;
    db.set_status(new()?, Status::Draft, None, None)?;
    db.record_sent(new()?, None, AT, None)?;
    for source in ["github", "youtube"] {
        published(&db, db.new_post(None, AT)?, source, "source")?;
    }

    let mut q = Request::default();
    let result = q.collect(&db, None, q.validate()?)?;
    assert_eq!(result.accounts.len(), 1);
    let account = &result.accounts[0];
    assert_eq!(account.published, 4);
    assert_eq!(
        json!(account.coverage),
        json!({"latest":2,"day":3,"week":2,"paired":2})
    );
    assert_eq!(account.top_posts.len(), 2);
    assert_eq!(account.top_posts[0].version_id, first);
    assert_eq!(account.top_posts[0].change_day_to_week, Some(-4));
    assert_eq!(account.top_posts[1].value(Reading::Latest), Some(0));
    assert_eq!(account.top_posts[1].change_day_to_week, Some(0));
    assert_eq!(account.other_posts.as_ref().unwrap().len(), 2);

    q.limit = Some(1);
    q.reading = Some(Reading::Day);
    let account = &q.collect(&db, None, q.validate()?)?.accounts[0];
    assert_eq!(account.top_posts.len(), 1);
    assert_eq!(account.top_posts[0].version_id, third);
    assert!(account.top_posts[0].change_day_to_week.is_none());
    assert_eq!(account.other_posts.as_ref().unwrap().len(), 3);
    assert!(account.recommendation.contains("by 1"));
    q.metric = Some(Metric::Impressions);
    let account = &q.collect(&db, None, q.validate()?)?.accounts[0];
    assert!(account.top_posts.is_empty());
    assert_eq!(account.coverage.latest, 3);
    Ok(())
}

#[test]
fn profile_filters_each_version_before_reading_samples_and_omits_private_fields() -> Result<()> {
    let db = Db::in_memory();
    let post = db.new_post(None, AT)?;
    let allowed = published(&db, post, "x", "one")?;
    counts(&db, allowed, Some(23), 1, None)?;
    let sibling = published(&db, post, "threads", "hidden")?;
    db.save_insights(sibling, "not json")?;
    let other = published(&db, db.new_post(None, AT)?, "x", "other-account")?;
    counts(&db, other, Some(99), 45, None)?;
    db.set_meta("agent_accounts", Some(r#"{"owner":{"x":"one"}}"#))?;
    let read = |q: Request, who| {
        db.read_snapshot(|db| {
            let scope = Scope::for_agent(db, who)?;
            q.for_agent(db, &scope)
        })
    };
    assert!(read(Request::default(), None)?.accounts.is_empty());
    let report = read(Request::default(), Some("owner"))?;
    assert_eq!(report.accounts.len(), 1);
    let group = &report.accounts[0];
    assert_eq!(group.published, 1);
    assert_eq!(group.top_posts[0].version_id, allowed);
    let encoded = serde_json::to_string(&report)?;
    for hidden in ["hidden", "Omitted", "other-account", "other_posts"] {
        assert!(!encoded.contains(hidden));
    }
    let denied: Request = serde_json::from_value(json!({"account":"other-account"}))?;
    assert!(read(denied, Some("owner"))?.accounts.is_empty());
    db.set_meta(
        "agent_accounts",
        Some(r#"{"owner":{"x":["one","other-account"]}}"#),
    )?;
    let both = read(Request::default(), Some("owner"))?;
    assert_eq!(both.accounts.len(), 2);
    assert_eq!(both.accounts[0].top_posts[0].version_id, allowed);
    assert_eq!(both.accounts[1].top_posts[0].version_id, other);
    Ok(())
}

#[test]
fn inclusive_utc_range_filters_and_invalid_requests() -> Result<()> {
    let db = Db::in_memory();
    for (platform, key) in [("x", "a"), ("x", "b"), ("threads", "a")] {
        published(&db, db.new_post(None, AT)?, platform, key)?;
    }
    let mut q: Request = serde_json::from_value(json!({
        "platform":"x","account":"a","from":"2026-12-01","to":"2026-12-01"
    }))?;
    let report = q.collect(&db, None, q.validate()?)?;
    assert_eq!(report.accounts.len(), 1);
    assert_eq!(report.accounts[0].published, 1);
    q.from = Some("2026-12-02".into());
    assert!(q.validate().is_err());
    q.to = None;
    assert!(q.collect(&db, None, q.validate()?)?.accounts.is_empty());
    for invalid in [
        json!({"from":"2026-02-30"}),
        json!({"platform":"github"}),
        json!({"account":""}),
        json!({"limit":0}),
        json!({"limit":51}),
    ] {
        assert!(
            serde_json::from_value::<Request>(invalid)?
                .validate()
                .is_err()
        );
    }
    for invalid in [
        json!({"metric":"reach"}),
        json!({"reading":"hour"}),
        json!({"refresh":true}),
    ] {
        assert!(serde_json::from_value::<Request>(invalid).is_err());
    }
    Ok(())
}

#[test]
fn dashboard_and_agent_accept_the_same_filter_names_and_ranking() -> Result<()> {
    let uri = "/performance?metric=shares&reading=week&platform=threads&account=ab%2Bcd&from=2026-11-05&limit=2".parse()?;
    let Query(web) = Query::<Request>::try_from_uri(&uri)?;
    let agent: Request = serde_json::from_value(json!({
        "metric":"shares", "reading":"week", "platform":"threads", "account":"ab+cd",
        "from":"2026-11-05", "limit":2
    }))?;
    let db = Db::in_memory();
    let version = published(&db, db.new_post(None, AT)?, "threads", "ab+cd")?;
    db.save_insights(
        version,
        &json!({"week":{"at":"2026-12-09T05:30:00Z","shares":4}}).to_string(),
    )?;
    let dashboard = web.collect(&db, None, web.validate()?)?;
    let scoped = agent.for_agent(&db, &Scope::for_agent(&db, None)?)?;
    let top = &dashboard.accounts[0].top_posts;
    assert_eq!(top[0].value(Reading::Week), Some(4));
    assert_eq!(json!(top), json!(scoped.accounts[0].top_posts));
    assert!(scoped.accounts[0].other_posts.is_none());
    Ok(())
}
