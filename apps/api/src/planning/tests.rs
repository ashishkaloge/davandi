use super::*;
use chrono::{Local, TimeZone};
use serde_json::json;

fn setup() -> Result<(Db, DateTime<Utc>)> {
    let db = Db::in_memory();
    db.set_meta(
        "post_threads_account",
        Some(r#"{"key":"a","name":"Studio"}"#),
    )?;
    db.set_meta(
        "post_threads_others",
        Some(r#"[{"key":"b","name":"Team"}]"#),
    )?;
    for key in ["a", "b"] {
        db.set_meta(
            &format!("posting_times_{key}"),
            Some(r#"[{"day":0,"at":"09:30"},{"day":0,"at":"11:00"}]"#),
        )?;
    }
    let now = Local
        .with_ymd_and_hms(2030, 1, 7, 9, 0, 0)
        .single()
        .unwrap();
    Ok((db, now.with_timezone(&Utc)))
}

fn draft(db: &Db, key: &str, text: &str, now: DateTime<Utc>) -> Result<i64> {
    let d = Draft {
        account: key.into(),
        platform: "threads".into(),
        format: "post".into(),
        text: text.into(),
        ..Default::default()
    };
    Ok(queue::save(db, Who::User, None, None, &[d], now)?.versions[0].id)
}

fn status(db: &Db, id: i64) -> Status {
    db.post_of(id).unwrap().unwrap().versions[0].status
}

#[test]
fn proposals_use_all_reservations_and_only_schedule_after_review() -> Result<()> {
    let (db, now) = setup()?;
    let a = draft(&db, "a", "One", now)?;
    let b = draft(&db, "a", "Two", now)?;
    let c = draft(&db, "b", "Three", now)?;
    for (i, status) in [Status::Waiting, Status::Scheduled, Status::Sending]
        .into_iter()
        .enumerate()
    {
        let id = draft(&db, "a", "Taken", now)?;
        let due = now + Duration::minutes([30, 120, 7 * 1440 + 30][i]) + Duration::seconds(42);
        db.set_status(id, status, Some(&due.to_rfc3339()), None)?;
    }
    let query = Selection {
        version_ids: vec![b, c, a],
    };
    let preview = db.read_snapshot(|db| query.suggest(db, None, now))?;
    assert_eq!(status(&db, b), Status::Draft);
    let times: Vec<_> = preview
        .plans
        .iter()
        .map(|p| p.at.parse::<DateTime<Utc>>().unwrap())
        .collect();
    assert_eq!(
        times,
        [
            now + Duration::days(7) + Duration::hours(2),
            now + Duration::minutes(30),
            now + Duration::days(14) + Duration::minutes(30)
        ]
    );
    let reviewed: Proposal = serde_json::from_value(json!(preview))?;
    reviewed.approve(&db, || now)?;
    for id in [a, b, c] {
        assert_eq!(status(&db, id), Status::Scheduled);
    }
    assert!(query.suggest(&db, None, now).is_err());
    Ok(())
}

#[test]
fn no_catch_up_or_partial_batch_on_conflict_pause_or_failure() -> Result<()> {
    let (db, now) = setup()?;
    let a = draft(&db, "a", "One", now)?;
    let b = draft(&db, "a", "Two", now)?;
    let preview = || {
        Selection {
            version_ids: vec![a, b],
        }
        .suggest(&db, None, now)
    };
    assert!(
        preview()?
            .approve(&db, || now + Duration::minutes(30))
            .is_err()
    );
    let mut ticks = [now, now, now, now + Duration::minutes(30)].into_iter();
    assert!(preview()?.approve(&db, || ticks.next().unwrap()).is_err());
    assert_eq!(status(&db, a), Status::Draft);
    let approved = preview()?;
    let another = draft(&db, "a", "Taken", now)?;
    db.set_status(another, Status::Waiting, Some(&approved.plans[1].at), None)?;
    assert!(approved.approve(&db, || now).is_err());
    let stale = preview()?;
    db.touch_post(stale.plans[1].post_id, &now.to_rfc3339())?;
    assert!(stale.approve(&db, || now).is_err());
    let paused = preview()?;
    queue::set_paused(&db, None, true, now)?;
    assert!(paused.approve(&db, || now).is_err());
    queue::set_paused(&db, None, false, now)?;
    let empty = draft(&db, "a", "", now)?;
    let invalid = Selection {
        version_ids: vec![a, empty],
    }
    .suggest(&db, None, now)?;
    assert!(invalid.approve(&db, || now).is_err());
    assert_eq!(status(&db, a), Status::Draft);
    assert_eq!(status(&db, b), Status::Draft);
    Ok(())
}

#[test]
fn duplicates_stay_scoped_and_include_old_selected_drafts() -> Result<()> {
    let (db, now) = setup()?;
    let text = "A small change to the workshop opening time this week";
    let old = now - Duration::days(31);
    let a = draft(&db, "a", text, now)?;
    let b = draft(&db, "a", &format!("{}!", text), old)?;
    let other = draft(&db, "b", text, now)?;
    let query = Selection {
        version_ids: vec![a, b],
    };
    db.set_meta("agent_accounts", Some(r#"{"studio":{"threads":"a"}}"#))?;
    let scope = Scope::for_agent(&db, Some("studio"))?;
    let check = |key: &str, text: &str| {
        Check {
            platform: "threads".into(),
            account: key.into(),
            text: text.into(),
            version_id: Some(a),
        }
        .check(&db, Some(&scope), now)
    };
    assert!(check("a", text)?.matches.is_empty());
    assert!(check("b", text).is_err());
    let preview = query.suggest(&db, Some(&scope), now)?;
    assert_eq!(json!(preview.plans[0].matches)[0]["similarity"], "similar");
    assert_eq!(json!(preview.plans[1].matches)[0]["version_id"], a);
    db.set_status(b, Status::Waiting, None, None)?;
    assert_eq!(check("a", text)?.matches.len(), 1);
    let sent = draft(&db, "a", &text.to_uppercase(), old)?;
    db.set_status(sent, Status::Partly, Some(&now.to_rfc3339()), None)?;
    assert_eq!(json!(check("a", text)?.matches)[0]["similarity"], "same");
    assert!(check("a", "  ")?.matches.is_empty());
    for version_ids in [vec![], vec![a, a], vec![a, other], vec![a, b], vec![a; 201]] {
        assert!(
            Selection { version_ids }
                .suggest(&db, Some(&scope), now)
                .is_err()
        );
    }
    Ok(())
}
