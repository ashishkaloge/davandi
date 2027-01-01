//! Turns saved history into the numbers people and agents see.
//!
//! Two rules hold everywhere here. A number nobody recorded is `None`, never zero. And views
//! and clones are compared over full UTC days only, so a half-finished today never looks like
//! a drop.

use crate::db::{Activity, ActivityFilter, DailyTraffic, Db, Problem, Referrer, Repo};
use anyhow::Result;
use chrono::{DateTime, Duration, NaiveDate, SecondsFormat, Utc};
use serde::Serialize;
use std::collections::HashMap;

/// GitHub's traffic pages cover today and the 13 days before it.
const GITHUB_KEEPS_DAYS: i64 = 14;
pub const DEFAULT_WEEKS: u32 = 13;
pub const MAX_WEEKS: u32 = 52;

/// A count over seven days that may have holes in it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Week {
    /// None when none of the seven days was recorded.
    pub count: Option<i64>,
    pub days_recorded: u32,
}

#[derive(Debug, Serialize)]
pub struct TrafficTile {
    /// The last seven full UTC days, ending yesterday.
    pub last_7_days: Week,
    pub previous_7_days: Week,
    /// Today so far. GitHub's own numbers run a few hours behind.
    pub today_so_far: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct TotalTile {
    pub total: i64,
    /// Gained in the last seven days, up to now.
    pub new_last_7_days: i64,
}

#[derive(Debug, Serialize)]
pub struct WeekPoint {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub views: Week,
    pub clones: Week,
    /// True while GitHub still has these days itself. Older weeks exist only in Davandi.
    pub still_on_github: bool,
}

/// One UTC day. None means that nobody recorded it.
#[derive(Debug, Serialize)]
pub struct DayPoint {
    pub day: NaiveDate,
    pub views: Option<i64>,
    pub clones: Option<i64>,
    pub still_on_github: bool,
}

#[derive(Debug, Serialize)]
pub struct CountPoint {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub count: i64,
}

#[derive(Debug, Serialize)]
pub struct RepoRow {
    #[serde(flatten)]
    pub repo: Repo,
    pub views_last_7_days: Week,
    pub clones_last_7_days: Week,
    pub new_stars_last_7_days: i64,
    /// Oldest first, ending with today so far.
    pub views_per_day_last_14_days: Vec<Option<i64>>,
}

#[derive(Debug, Serialize)]
pub struct Overview {
    pub summary: String,
    pub views: TrafficTile,
    pub clones: TrafficTile,
    pub stars: TotalTile,
    pub forks: TotalTile,
    pub weeks: Vec<WeekPoint>,
    /// The last 28 days, ending with today so far.
    pub days: Vec<DayPoint>,
    pub repos: Vec<RepoRow>,
    pub visitor_sources_last_14_days: Vec<Referrer>,
    /// The first day with any saved views or clones.
    pub traffic_since: Option<String>,
    pub recent_activity: Vec<Activity>,
}

#[derive(Debug, Serialize)]
pub struct RepoReport {
    pub repo: Repo,
    pub summary: String,
    pub views: TrafficTile,
    pub clones: TrafficTile,
    pub stars: TotalTile,
    pub forks: TotalTile,
    pub open_issues: i64,
    pub weeks: Vec<WeekPoint>,
    /// The last 28 days, ending with today so far.
    pub days: Vec<DayPoint>,
    pub commits_per_week: Vec<CountPoint>,
    /// Stars at the end of each week, counting only stars that are still there today.
    pub stars_by_week: Vec<CountPoint>,
    pub visitor_sources_last_14_days: Vec<Referrer>,
    pub traffic_since: Option<String>,
    pub recent_activity: Vec<Activity>,
    pub problems: Vec<Problem>,
}

pub fn overview(db: &Db, now: DateTime<Utc>, weeks: u32, utc_offset_min: i32) -> Result<Overview> {
    let traffic = TrafficDays::load(db, None)?;
    let views = traffic.tile(now, |d| d.views);
    let clones = traffic.tile(now, |d| d.clones);
    let repos = repo_rows(db, now)?;
    let shown = || repos.iter().filter(|r| r.repo.visible);
    let stars = TotalTile {
        total: shown().map(|r| r.repo.stars).sum(),
        new_last_7_days: recent(db, None, "star", now)?,
    };
    let forks = TotalTile {
        total: shown().map(|r| r.repo.forks).sum(),
        new_last_7_days: recent(db, None, "fork", now)?,
    };
    let commits = recent(db, None, "commit", now)?;
    Ok(Overview {
        summary: summary(
            &views,
            stars.new_last_7_days,
            forks.new_last_7_days,
            commits,
        ),
        weeks: traffic.weeks(now, weeks),
        days: traffic.days(now, 28),
        traffic_since: traffic.first(),
        visitor_sources_last_14_days: db.referrers(None)?,
        recent_activity: db.activity(&ActivityFilter {
            utc_offset_min,
            limit: 8,
            ..Default::default()
        })?,
        views,
        clones,
        stars,
        forks,
        repos,
    })
}

pub fn repo_rows(db: &Db, now: DateTime<Utc>) -> Result<Vec<RepoRow>> {
    db.repos()?
        .into_iter()
        .map(|repo| {
            let traffic = TrafficDays::load(db, Some(repo.id))?;
            Ok(RepoRow {
                views_last_7_days: traffic.tile(now, |d| d.views).last_7_days,
                clones_last_7_days: traffic.tile(now, |d| d.clones).last_7_days,
                new_stars_last_7_days: recent(db, Some(repo.id), "star", now)?,
                views_per_day_last_14_days: traffic
                    .days(now, GITHUB_KEEPS_DAYS)
                    .into_iter()
                    .map(|d| d.views)
                    .collect(),
                repo,
            })
        })
        .collect()
}

pub fn repo(
    db: &Db,
    repo: Repo,
    now: DateTime<Utc>,
    weeks: u32,
    utc_offset_min: i32,
) -> Result<RepoReport> {
    let id = Some(repo.id);
    let traffic = TrafficDays::load(db, id)?;
    let views = traffic.tile(now, |d| d.views);
    let stars = TotalTile {
        total: repo.stars,
        new_last_7_days: recent(db, id, "star", now)?,
    };
    let forks = TotalTile {
        total: repo.forks,
        new_last_7_days: recent(db, id, "fork", now)?,
    };
    let commits = recent(db, id, "commit", now)?;
    Ok(RepoReport {
        summary: summary(
            &views,
            stars.new_last_7_days,
            forks.new_last_7_days,
            commits,
        ),
        clones: traffic.tile(now, |d| d.clones),
        views,
        open_issues: db.open_issues(repo.id)?,
        weeks: traffic.weeks(now, weeks),
        days: traffic.days(now, 28),
        commits_per_week: per_week(&db.event_times(id, "commit", "")?, now, weeks),
        stars_by_week: running_total(&db.event_times(id, "star", "")?, repo.stars, now, weeks),
        visitor_sources_last_14_days: db.referrers(id)?,
        traffic_since: traffic.first(),
        recent_activity: db.activity(&ActivityFilter {
            repo_id: id,
            utc_offset_min,
            limit: 10,
            ..Default::default()
        })?,
        problems: db
            .problems()?
            .into_iter()
            .filter(|p| p.repo == repo.name)
            .collect(),
        stars,
        forks,
        repo,
    })
}

struct TrafficDays(HashMap<NaiveDate, DailyTraffic>);

impl TrafficDays {
    fn load(db: &Db, repo: Option<i64>) -> Result<Self> {
        let days = db.daily_traffic(repo, "", "9999")?;
        Ok(Self(
            days.into_iter()
                .filter_map(|d| Some((d.day.parse().ok()?, d)))
                .collect(),
        ))
    }

    fn first(&self) -> Option<String> {
        self.0.keys().min().map(ToString::to_string)
    }

    fn week_ending(&self, end: NaiveDate, pick: impl Fn(&DailyTraffic) -> Option<i64>) -> Week {
        let found: Vec<i64> = (0..7)
            .filter_map(|i| self.0.get(&(end - Duration::days(i))).and_then(&pick))
            .collect();
        Week {
            count: (!found.is_empty()).then(|| found.iter().sum()),
            days_recorded: found.len() as u32,
        }
    }

    fn tile(
        &self,
        now: DateTime<Utc>,
        pick: impl Fn(&DailyTraffic) -> Option<i64> + Copy,
    ) -> TrafficTile {
        let today = now.date_naive();
        let yesterday = today - Duration::days(1);
        TrafficTile {
            last_7_days: self.week_ending(yesterday, pick),
            previous_7_days: self.week_ending(yesterday - Duration::days(7), pick),
            today_so_far: self.0.get(&today).and_then(pick),
        }
    }

    fn days(&self, now: DateTime<Utc>, count: i64) -> Vec<DayPoint> {
        let today = now.date_naive();
        (0..count)
            .rev()
            .map(|back| {
                let day = today - Duration::days(back);
                let saved = self.0.get(&day);
                DayPoint {
                    day,
                    views: saved.and_then(|d| d.views),
                    clones: saved.and_then(|d| d.clones),
                    still_on_github: back < GITHUB_KEEPS_DAYS,
                }
            })
            .collect()
    }

    fn weeks(&self, now: DateTime<Utc>, weeks: u32) -> Vec<WeekPoint> {
        let today = now.date_naive();
        week_ends(today - Duration::days(1), weeks)
            .map(|to| WeekPoint {
                from: to - Duration::days(6),
                to,
                views: self.week_ending(to, |d| d.views),
                clones: self.week_ending(to, |d| d.clones),
                still_on_github: to > today - Duration::days(GITHUB_KEEPS_DAYS),
            })
            .collect()
    }
}

/// Last days of consecutive weeks, oldest first, the newest one being `last`.
fn week_ends(last: NaiveDate, weeks: u32) -> impl Iterator<Item = NaiveDate> {
    (0..i64::from(weeks))
        .rev()
        .map(move |i| last - Duration::weeks(i))
}

/// Commits and stars are known to the minute, so their last week runs through today.
fn per_week(times: &[String], now: DateTime<Utc>, weeks: u32) -> Vec<CountPoint> {
    week_ends(now.date_naive(), weeks)
        .map(|to| {
            let from = to - Duration::days(6);
            let (a, b) = (from.to_string(), (to + Duration::days(1)).to_string());
            let count = times.iter().filter(|t| **t >= a && **t < b).count() as i64;
            CountPoint { from, to, count }
        })
        .collect()
}

fn running_total(times: &[String], total: i64, now: DateTime<Utc>, weeks: u32) -> Vec<CountPoint> {
    week_ends(now.date_naive(), weeks)
        .map(|to| {
            let next = (to + Duration::days(1)).to_string();
            let later = times.iter().filter(|t| **t >= next).count() as i64;
            CountPoint {
                from: to - Duration::days(6),
                to,
                count: total - later,
            }
        })
        .collect()
}

fn recent(db: &Db, repo: Option<i64>, kind: &str, now: DateTime<Utc>) -> Result<i64> {
    let from = (now - Duration::days(7)).to_rfc3339_opts(SecondsFormat::Secs, true);
    Ok(db.event_times(repo, kind, &from)?.len() as i64)
}

/// 1234 as "1,234", the way the rest of the page writes numbers.
fn num(n: i64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// One plain sentence on what changed. It gives plain differences, never percentages, because
/// "up 100%" from 2 views to 4 means nothing.
fn summary(views: &TrafficTile, stars: i64, forks: i64, commits: i64) -> String {
    let mut parts = Vec::new();
    for (n, one, many) in [
        (stars, "new star", "new stars"),
        (forks, "new fork", "new forks"),
        (commits, "commit", "commits"),
    ] {
        if n > 0 {
            parts.push(format!("{} {}", num(n), if n == 1 { one } else { many }));
        }
    }
    let (now, before) = (views.last_7_days, views.previous_7_days);
    let views = match (now.count, before.count) {
        (Some(a), Some(b)) if now.days_recorded == 7 && before.days_recorded == 7 => {
            Some(match a - b {
                0 => format!("views stayed at {}", num(a)),
                d if d > 0 => format!("views are up by {}, to {}", num(d), num(a)),
                d => format!("views are down by {}, to {}", num(-d), num(a)),
            })
        }
        (Some(a), _) => Some(format!(
            "{} {}",
            num(a),
            if a == 1 { "view" } else { "views" }
        )),
        _ => None,
    };
    if parts.is_empty() {
        return match views {
            Some(v) => format!("This week: no new stars, forks or commits, and {v}."),
            None => "This week: no new stars, forks or commits.".into(),
        };
    }
    match views {
        Some(v) => format!("This week: {}, and {v}.", parts.join(", ")),
        None => match parts.split_last() {
            Some((last, rest)) if !rest.is_empty() => {
                format!("This week: {} and {last}.", rest.join(", "))
            }
            _ => format!("This week: {}.", parts[0]),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Event, RepoUpdate, Traffic, TrafficDay};

    fn at(t: &str) -> DateTime<Utc> {
        t.parse().unwrap()
    }

    fn repo_update(id: i64, name: &str) -> RepoUpdate {
        RepoUpdate {
            id,
            full_name: name.into(),
            description: None,
            private: false,
            fork: false,
            archived: false,
            created_at: "2026-01-01T00:00:00Z".into(),
            pushed_at: None,
            stars: 3,
            forks: 0,
        }
    }

    fn db_with_repo() -> (Db, i64) {
        let mut db = Db::in_memory();
        db.save_repos(&[repo_update(7, "me/one")], "2026-12-26")
            .unwrap();
        (db, 7)
    }

    fn day(day: &str, count: i64) -> TrafficDay {
        TrafficDay {
            day: day.into(),
            count,
            uniques: 1,
        }
    }

    fn star(login: &str, at: &str) -> Event {
        Event {
            kind: "star",
            key: login.into(),
            at: at.into(),
            actor: None,
            title: None,
            state: None,
        }
    }

    #[test]
    fn unrecorded_days_are_missing_and_not_zero() {
        let (mut db, id) = db_with_repo();
        db.save_traffic(
            id,
            Traffic::Views,
            &[day("2026-12-24", 0), day("2026-12-25", 5)],
            1,
        )
        .unwrap();
        let o = overview(&db, at("2026-12-26T10:00:00Z"), 3, 0).unwrap();
        assert_eq!(
            o.views.last_7_days,
            Week {
                count: Some(5),
                days_recorded: 2
            }
        );
        assert_eq!(
            o.views.previous_7_days,
            Week {
                count: None,
                days_recorded: 0
            }
        );
        assert_eq!(o.clones.last_7_days.count, None);
        assert_eq!(o.weeks[0].views.count, None);
        let days: Vec<_> = o.days.iter().rev().take(4).map(|d| d.views).collect();
        assert_eq!(days, [None, Some(5), Some(0), None]);
        assert_eq!(o.days.iter().filter(|d| d.still_on_github).count(), 14);
        assert_eq!(o.repos[0].views_per_day_last_14_days.len(), 14);
    }

    #[test]
    fn today_is_kept_out_of_the_weekly_comparison() {
        let (mut db, id) = db_with_repo();
        let days: Vec<_> = (12..=26)
            .map(|d| day(&format!("2026-12-{d}"), 10))
            .collect();
        db.save_traffic(id, Traffic::Views, &days, 1).unwrap();
        let o = overview(&db, at("2026-12-26T00:30:00Z"), 13, 0).unwrap();
        assert_eq!(o.views.last_7_days.count, Some(70));
        assert_eq!(o.views.previous_7_days.count, Some(70));
        assert_eq!(o.views.today_so_far, Some(10));
        assert!(o.summary.contains("views stayed at 70"), "{}", o.summary);
        assert_eq!(o.weeks.iter().filter(|w| w.still_on_github).count(), 2);
    }

    #[test]
    fn a_later_sync_never_lowers_a_day() {
        let (mut db, id) = db_with_repo();
        db.save_traffic(id, Traffic::Views, &[day("2026-12-25", 9)], 1)
            .unwrap();
        db.save_traffic(id, Traffic::Views, &[day("2026-12-25", 4)], 1)
            .unwrap();
        assert_eq!(
            db.daily_traffic(Some(id), "", "9").unwrap()[0].views,
            Some(9)
        );
    }

    #[test]
    fn a_removed_star_stops_counting_and_comes_back() {
        let (mut db, id) = db_with_repo();
        let (a, b) = ("2026-12-20T00:00:00Z", "2026-12-21T00:00:00Z");
        db.save_all_stars(id, &[star("a", a), star("b", b)])
            .unwrap();
        db.save_all_stars(id, &[star("b", b)]).unwrap();
        assert_eq!(db.event_times(None, "star", "").unwrap(), [b]);
        db.save_all_stars(id, &[star("a", a), star("b", b)])
            .unwrap();
        assert_eq!(db.event_times(None, "star", "").unwrap().len(), 2);
    }

    #[test]
    fn star_history_ends_at_the_current_total() {
        let t = [
            "2026-12-01T00:00:00Z",
            "2026-12-15T00:00:00Z",
            "2026-12-26T01:00:00Z",
        ]
        .map(String::from);
        let points = running_total(&t, 3, at("2026-12-26T10:00:00Z"), 5);
        assert_eq!(
            points.iter().map(|p| p.count).collect::<Vec<_>>(),
            [0, 1, 1, 2, 3]
        );
    }

    #[test]
    fn activity_pages_keep_every_event_at_the_boundary_timestamp() {
        let (mut db, id) = db_with_repo();
        let at = "2026-12-25T19:30:00Z";
        let stars: Vec<_> = (0..100).map(|i| star(&format!("{i:02}"), at)).collect();
        db.save_events(id, &stars).unwrap();
        let filter = ActivityFilter {
            kind: Some("star"),
            limit: 50,
            ..Default::default()
        };
        let first = db.activity_page(&filter, None).unwrap();
        assert_eq!(first.len(), 50);
        assert!(first[..49].iter().all(|a| a.next_cursor.is_none()));
        let cursor = serde_json::from_str(first[49].next_cursor.as_deref().unwrap()).unwrap();

        // A newer row arriving between requests must not shift page two.
        db.save_events(id, &[star("new", "2026-12-26T00:00:00Z")])
            .unwrap();
        let second = db.activity_page(&filter, Some(&cursor)).unwrap();
        assert_eq!(second.len(), 50);
        assert!(second.iter().all(|a| a.next_cursor.is_none()));
        assert!(
            first
                .iter()
                .chain(&second)
                .map(|a| &a.key)
                .eq(stars.iter().rev().map(|s| &s.key))
        );
    }

    #[test]
    fn activity_cursor_crosses_repos_and_kinds_without_splitting_commit_days() {
        let mut db = Db::in_memory();
        db.save_repos(
            &[repo_update(7, "me/one"), repo_update(8, "me/two")],
            "2026-12-26",
        )
        .unwrap();
        let at = "2026-12-25T19:30:00Z";
        let commit = |key, time| Event {
            kind: "commit",
            ..star(key, time)
        };
        db.save_events(
            8,
            &[
                commit("a", at),
                commit("b", at),
                commit("c", "2026-12-25T18:31:00Z"),
                commit("d", "2026-12-25T18:29:00Z"),
            ],
        )
        .unwrap();
        db.save_events(7, &[commit("b", at), star("b", at)])
            .unwrap();

        let filter = ActivityFilter {
            utc_offset_min: 330,
            limit: 1,
            ..Default::default()
        };
        let mut cursor = None;
        for (repo, kind, key, count) in [
            ("me/two", "commit", "b", 3),
            ("me/one", "star", "b", 1),
            ("me/one", "commit", "b", 1),
            ("me/two", "commit", "d", 1),
        ] {
            let page = db.activity_page(&filter, cursor.as_ref()).unwrap();
            assert_eq!(page.len(), 1);
            let a = &page[0];
            assert_eq!(
                (a.repo.as_str(), a.kind.as_str(), a.key.as_str(), a.count),
                (repo, kind, key, count)
            );
            cursor = a
                .next_cursor
                .as_deref()
                .map(|s| serde_json::from_str(s).unwrap());
        }
        assert!(cursor.is_none());

        let older = db
            .activity(&ActivityFilter {
                before: Some(at),
                ..filter
            })
            .unwrap();
        assert_eq!(older[0].key, "d");
        assert!(older[0].next_cursor.is_none());
    }

    #[test]
    fn commits_are_grouped_by_the_readers_own_day() {
        let (mut db, id) = db_with_repo();
        let commit = |key: &str, at: &str| Event {
            kind: "commit",
            key: key.into(),
            at: at.into(),
            actor: None,
            title: Some(key.into()),
            state: None,
        };
        // 11 PM and 1 AM in India on the 25th and 26th, but the same day in UTC.
        db.save_events(
            id,
            &[
                commit("late", "2026-12-25T17:30:00Z"),
                commit("early", "2026-12-25T19:30:00Z"),
            ],
        )
        .unwrap();
        let groups = |offset| {
            db.activity(&ActivityFilter {
                utc_offset_min: offset,
                limit: 9,
                ..Default::default()
            })
            .unwrap()
        };
        assert_eq!(groups(330).len(), 2);
        let utc = groups(0);
        assert_eq!(
            (utc.len(), utc[0].count, utc[0].title.as_deref()),
            (1, 2, Some("early"))
        );
    }

    #[test]
    fn summary_reads_like_a_sentence() {
        let week = |n: Option<i64>, d| Week {
            count: n,
            days_recorded: d,
        };
        let tile = |a, b| TrafficTile {
            last_7_days: a,
            previous_7_days: b,
            today_so_far: None,
        };
        let full = tile(week(Some(184), 7), week(Some(168), 7));
        assert_eq!(
            summary(&full, 3, 0, 0),
            "This week: 3 new stars, and views are up by 16, to 184."
        );
        assert_eq!(
            [7, 999, 1000, 1234567].map(num),
            ["7", "999", "1,000", "1,234,567"]
        );
        let first_day = tile(week(Some(1), 7), week(Some(9), 6));
        assert_eq!(
            summary(&first_day, 0, 0, 0),
            "This week: no new stars, forks or commits, and 1 view."
        );
        let none = tile(week(None, 0), week(None, 0));
        assert_eq!(
            summary(&none, 1, 0, 4),
            "This week: 1 new star and 4 commits."
        );
    }
}
