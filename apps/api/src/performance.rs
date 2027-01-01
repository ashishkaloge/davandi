//! Local reports on confirmed publications. No provider reads, file sync or credential access.
use crate::{
    routing::Scope,
    social::{History, Sample},
    web::{Answer, App, Problem, with_db},
};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
};
use chrono::{DateTime, NaiveDate, Utc};
use davandi_history::db::Db;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::BTreeMap};

#[cfg(test)]
mod tests;

#[derive(Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// First publication day, YYYY-MM-DD UTC. Omit for all earlier posts.
    from: Option<String>,
    /// Last publication day, inclusive, YYYY-MM-DD UTC. Omit for all later posts.
    to: Option<String>,
    /// threads, linkedin, bluesky or x. Omit to keep all platforms in separate groups.
    platform: Option<String>,
    /// Opaque account key from get_posting_rules.
    account: Option<String>,
    /// Count to rank by. Defaults to likes (reactions on LinkedIn).
    metric: Option<Metric>,
    /// Compare the latest (default), day (24–48 hours) or week (7–8 days) readings.
    reading: Option<Reading>,
    /// Top posts per account, 1 to 50. Default 5. Coverage always includes all matches.
    limit: Option<usize>,
}

#[derive(Clone, Copy, Deserialize, JsonSchema, Serialize)]
#[serde(rename_all = "lowercase")]
enum Metric {
    Views,
    Impressions,
    Likes,
    Replies,
    Shares,
}

#[derive(Clone, Copy, Deserialize, JsonSchema, Serialize)]
#[serde(rename_all = "lowercase")]
enum Reading {
    Latest,
    Day,
    Week,
}

#[derive(Serialize)]
pub struct Report {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    metric: Metric,
    reading: Reading,
    accounts: Vec<Account>,
}

#[derive(Serialize)]
struct Account {
    platform: String,
    account: String,
    published: usize,
    coverage: Coverage,
    recommendation: String,
    top_posts: Vec<Post>,
    // Only the dashboard needs the remaining rows for a complete local CSV.
    #[serde(skip_serializing_if = "Option::is_none")]
    other_posts: Option<Vec<Post>>,
}

#[derive(Serialize)]
struct Coverage {
    latest: usize,
    day: usize,
    week: usize,
    paired: usize,
}

#[derive(Serialize)]
struct Post {
    version_id: i64,
    sent_at: DateTime<Utc>,
    latest: Option<Count>,
    day: Option<Count>,
    week: Option<Count>,
    change_day_to_week: Option<i128>,
}

#[derive(Serialize)]
struct Count {
    at: DateTime<Utc>,
    value: Option<u64>,
}

impl Metric {
    fn sample(self, sample: Sample) -> Count {
        let m = sample.counters;
        Count {
            at: sample.at,
            value: match self {
                Metric::Views => m.views,
                Metric::Impressions => m.impressions,
                Metric::Likes => m.likes,
                Metric::Replies => m.replies,
                Metric::Shares => m.shares,
            },
        }
    }
}

impl Post {
    fn value(&self, reading: Reading) -> Option<u64> {
        match reading {
            Reading::Latest => &self.latest,
            Reading::Day => &self.day,
            Reading::Week => &self.week,
        }
        .as_ref()?
        .value
    }
}

fn publication_date(value: &Option<String>) -> Result<Option<NaiveDate>> {
    value
        .as_deref()
        .map(|s| {
            s.parse::<NaiveDate>()
                .ok()
                .filter(|date| date.to_string() == s && s.len() == 10)
                .context("Use YYYY-MM-DD for publication dates.")
        })
        .transpose()
}

impl Request {
    fn validate(&self) -> Result<Report> {
        ensure!(
            matches!(
                self.platform.as_deref(),
                None | Some("threads" | "linkedin" | "bluesky" | "x")
            ),
            "Choose Threads, LinkedIn, Bluesky or X. GitHub and YouTube have separate reports."
        );
        ensure!(
            self.account.as_ref().is_none_or(|s| !s.trim().is_empty()),
            "Choose an account or omit the filter."
        );
        ensure!(
            self.limit.is_none_or(|limit| (1..=50).contains(&limit)),
            "Choose between 1 and 50 top posts per account."
        );
        let from = publication_date(&self.from)?;
        let to = publication_date(&self.to)?;
        ensure!(
            from.zip(to).is_none_or(|(a, b)| a <= b),
            "Choose an end date on or after the start date."
        );
        Ok(Report {
            from,
            to,
            metric: self.metric.unwrap_or(Metric::Likes),
            reading: self.reading.unwrap_or(Reading::Latest),
            accounts: Vec::new(),
        })
    }

    pub fn for_agent(self, db: &Db, scope: &Scope) -> Result<Report> {
        self.collect(db, Some(scope), self.validate()?)
    }

    fn collect(&self, db: &Db, scope: Option<&Scope>, mut report: Report) -> Result<Report> {
        let metric = report.metric;
        let mut groups = BTreeMap::<_, Vec<Post>>::new();
        db.performance_posts(
            self.platform.as_deref(),
            self.account.as_deref(),
            |version, saved| {
                let draft = version.draft;
                if scope.is_some_and(|s| !s.permits(&draft)) {
                    return Ok(());
                }
                let sent_at = version
                    .sent_at
                    .context("Missing publication date.")?
                    .parse::<DateTime<Utc>>()?;
                let date = sent_at.date_naive();
                if report.from.is_some_and(|from| date < from)
                    || report.to.is_some_and(|to| date > to)
                {
                    return Ok(());
                }
                let history: History = saved
                    .as_deref()
                    .map(serde_json::from_str)
                    .transpose()
                    .context("Could not read a saved performance check.")?
                    .unwrap_or_default();
                let day = history.day.map(|s| metric.sample(s));
                let week = history.week.map(|s| metric.sample(s));
                let change_day_to_week = day
                    .as_ref()
                    .and_then(|s| s.value)
                    .zip(week.as_ref().and_then(|s| s.value))
                    .map(|(d, w)| i128::from(w) - i128::from(d));
                groups
                    .entry((draft.platform, draft.account))
                    .or_default()
                    .push(Post {
                        version_id: version.id,
                        sent_at,
                        latest: history.latest.map(|s| metric.sample(s)),
                        day,
                        week,
                        change_day_to_week,
                    });
                Ok(())
            },
        )?;
        for ((platform, account), mut posts) in groups {
            let reading = report.reading;
            posts.sort_unstable_by_key(|p| Reverse((p.value(reading), p.sent_at, p.version_id)));
            let count = |r| posts.iter().filter(|p| p.value(r).is_some()).count();
            let coverage = Coverage {
                latest: count(Reading::Latest),
                day: count(Reading::Day),
                week: count(Reading::Week),
                paired: posts
                    .iter()
                    .filter(|p| p.change_day_to_week.is_some())
                    .count(),
            };
            let published = posts.len();
            let ranked = count(reading);
            let recommendation = recommend(&posts[..ranked], reading);
            let others = posts.split_off(ranked.min(self.limit.unwrap_or(5)));
            report.accounts.push(Account {
                platform,
                account,
                published,
                coverage,
                recommendation,
                top_posts: posts,
                other_posts: scope.is_none().then_some(others),
            });
        }
        Ok(report)
    }
}

fn recommend(posts: &[Post], reading: Reading) -> String {
    let [first, second, ..] = posts else {
        return if posts.is_empty() {
            "No counts for this selection. Try another metric or reading.".into()
        } else {
            "Only one post has a count. Compare at least two posts at the same age before choosing a format.".into()
        };
    };
    let Some((lead, runner_up)) = first.value(reading).zip(second.value(reading)) else {
        return "Both posts need a count for a comparison.".into();
    };
    if lead == runner_up {
        return "The leading posts are tied. Compare another metric before choosing a format."
            .into();
    }
    if matches!(reading, Reading::Latest) {
        return format!(
            "Post #{} leads, but the latest checks can cover different ages. Compare the 24-hour or 7-day readings before reusing its approach.",
            first.version_id
        );
    }
    format!(
        "Try the opening style of post #{} in one more draft and compare it at the same age. It led the next post by {} for this metric. One result cannot explain why.",
        first.version_id,
        lead - runner_up
    )
}

pub async fn dashboard(State(app): App, Query(q): Query<Request>) -> Answer<Report> {
    let report = q
        .validate()
        .map_err(|e| Problem(StatusCode::BAD_REQUEST, e.to_string()))?;
    with_db(&app, move |db| q.collect(db, None, report))
        .await
        .map(Json)
}
