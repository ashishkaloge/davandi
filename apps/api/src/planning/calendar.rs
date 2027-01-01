use super::duplicates::Candidates;
use crate::posting_times::Time;
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Datelike, Days, Local, NaiveTime, Utc};
use davandi_history::db::{PlanningItem, Status};
use std::collections::HashSet;

pub(super) struct Calendar {
    times: [Vec<NaiveTime>; 7],
    busy: HashSet<i64>,
    pub candidates: Candidates,
}

impl Calendar {
    pub fn new(times: &[Time], items: Vec<PlanningItem>) -> Result<Self> {
        ensure!(
            !times.is_empty(),
            "Save posting times for this account first."
        );
        let mut days: [Vec<NaiveTime>; 7] = Default::default();
        for time in times {
            days.get_mut(usize::from(time.day))
                .context("Invalid posting day.")?
                .push(NaiveTime::parse_from_str(&time.at, "%H:%M")?);
        }
        for day in &mut days {
            day.sort_unstable();
        }
        let mut busy = HashSet::new();
        for item in &items {
            if matches!(
                item.status,
                Status::Scheduled | Status::Waiting | Status::Sending
            ) && let Some(at) = &item.at
            {
                busy.insert(DateTime::parse_from_rfc3339(at)?.timestamp().div_euclid(60));
            }
        }
        Ok(Self {
            times: days,
            busy,
            candidates: Candidates::new(items),
        })
    }

    /// Walk wall dates, not 24-hour durations. Skip both missing and ambiguous
    /// local minutes. Each proposal reserves its own minute only in this preview.
    pub fn next(&mut self, now: DateTime<Utc>) -> Result<DateTime<Local>> {
        let today = now.with_timezone(&Local).date_naive();
        for offset in 0..7 * (self.busy.len() as u64 + 3) {
            let day = today
                .checked_add_days(Days::new(offset))
                .context("Invalid date.")?;
            for time in &self.times[day.weekday().num_days_from_monday() as usize] {
                let Some(at) = day.and_time(*time).and_local_timezone(Local).single() else {
                    continue;
                };
                if at > now && self.busy.insert(at.timestamp().div_euclid(60)) {
                    return Ok(at);
                }
            }
        }
        bail!("No future posting time available. Check saved posting times.")
    }
}
