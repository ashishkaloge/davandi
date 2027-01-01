//! The saved YouTube numbers, as the dashboard and the agents see them.
//!
//! YouTube's rules bar making new metrics out of its data, so nothing is added up, subtracted or
//! compared here. Totals for a week or a month are asked from YouTube itself.

use crate::db::{ChannelNumbers, Db, Period, Top, Video};
use anyhow::Result;
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

/// Up to this many weeks are shown day by day, and longer ranges month by month.
pub const DAILY_UP_TO_WEEKS: u32 = 13;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Channel {
    pub id: String,
    pub title: String,
    /// YouTube rounds this down to three digits. None when the owner hides it.
    pub subscribers: Option<i64>,
    pub total_views: i64,
    pub videos: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stretch {
    pub from: NaiveDate,
    pub to: NaiveDate,
    #[serde(flatten)]
    pub numbers: ChannelNumbers,
}

#[derive(Debug, Serialize)]
pub struct YouTube {
    pub channel: Option<Channel>,
    /// The newest seven days that YouTube has finished counting, usually two or three days back.
    pub last_7_days: Option<Stretch>,
    pub previous_7_days: Option<Stretch>,
    /// Filled for short ranges. Days run on YouTube's clock (Pacific time).
    pub days: Vec<Period>,
    /// Filled for long ranges. The newest month isn't over yet.
    pub months: Vec<Period>,
    /// Newest first, with their numbers since they came out.
    pub latest_videos: Vec<Video>,
    pub most_watched_last_28_days: Vec<Top>,
    pub viewers_came_from_last_28_days: Vec<Top>,
}

pub fn channel(db: &Db) -> Result<Option<Channel>> {
    read(db, "youtube_channel")
}

pub fn report(db: &Db, weeks: u32) -> Result<YouTube> {
    let last: Option<Stretch> = read(db, "youtube_last_7")?;
    let (mut days, mut months) = (Vec::new(), Vec::new());
    if let (Some(id), Some(last)) = (db.meta("youtube_channel_id")?, &last) {
        if weeks <= DAILY_UP_TO_WEEKS {
            let from = last.to - Duration::days(i64::from(weeks) * 7 - 1);
            days = db.periods(&id, false, &from.to_string())?;
        } else {
            let back = weeks * 12 / 52;
            let from = first_of_month_back(last.to, back - 1);
            months = db.periods(&id, true, &from.format("%Y-%m").to_string())?;
        }
    }
    Ok(YouTube {
        channel: channel(db)?,
        previous_7_days: read(db, "youtube_previous_7")?,
        last_7_days: last,
        days,
        months,
        latest_videos: db.videos(50)?,
        most_watched_last_28_days: db.tops("video")?,
        viewers_came_from_last_28_days: db.tops("source")?,
    })
}

pub fn first_of_month_back(day: NaiveDate, months: u32) -> NaiveDate {
    let index = day.year() * 12 + day.month0() as i32 - months as i32;
    NaiveDate::from_ymd_opt(index.div_euclid(12), index.rem_euclid(12) as u32 + 1, 1).unwrap_or(day)
}

fn read<T: for<'a> Deserialize<'a>>(db: &Db, key: &str) -> Result<Option<T>> {
    Ok(db
        .meta(key)?
        .map(|v| serde_json::from_str(&v))
        .transpose()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_count_back_over_new_year() {
        let d = |s: &str| -> NaiveDate { s.parse().unwrap() };
        assert_eq!(first_of_month_back(d("2027-01-20"), 0), d("2027-01-01"));
        assert_eq!(first_of_month_back(d("2027-01-20"), 1), d("2026-12-01"));
        assert_eq!(first_of_month_back(d("2026-12-31"), 11), d("2026-01-01"));
    }

    #[test]
    fn taking_access_back_leaves_nothing_of_youtube() {
        let mut db = Db::in_memory();
        db.set_meta("github_login", Some("me")).unwrap();
        db.set_meta("youtube_channel_id", Some("UC1")).unwrap();
        let week = r#"{"from":"2026-12-17","to":"2026-12-23","views":9,"minutes_watched":1,"likes":0,"comments":0,"shares":0,"subscribers_gained":0,"subscribers_lost":0}"#;
        db.set_meta("youtube_last_7", Some(week)).unwrap();
        db.save_periods(
            "UC1",
            &[
                Period {
                    period: "2026-12-23".into(),
                    numbers: ChannelNumbers::default(),
                },
                Period {
                    period: "2026-12".into(),
                    numbers: ChannelNumbers::default(),
                },
            ],
        )
        .unwrap();
        let r = report(&db, 2).unwrap();
        assert_eq!((r.days.len(), r.months.len()), (1, 0));
        let r = report(&db, 52).unwrap();
        assert_eq!((r.days.len(), r.months.len()), (0, 1));

        db.delete_youtube().unwrap();
        let r = report(&db, 2).unwrap();
        assert!(r.last_7_days.is_none() && r.days.is_empty());
        assert!(db.periods("UC1", false, "").unwrap().is_empty());
        assert_eq!(db.meta("github_login").unwrap().as_deref(), Some("me"));
    }
}
