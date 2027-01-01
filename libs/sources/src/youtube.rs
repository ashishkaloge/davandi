//! Reads the user's own channel from YouTube, after they sign in with Google. The permission it
//! asks for only allows reading, and apart from the sign-in itself every request is a GET.
//!
//! YouTube's rules bar new metrics made from its data. So each total is asked for as a total, and
//! nothing is added up here.

mod comments;

use crate::Source;
use anyhow::{Context, Result, bail};
use chrono::{Duration, NaiveDate, Utc};
use davandi_history::db::{ChannelNumbers, Db, Period, Top, Video, YouTubeSession};
use davandi_history::youtube::{Channel, Stretch, first_of_month_back};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::sync::Mutex;

/// What a sync fails with once Google no longer accepts the sign-in.
#[derive(Debug)]
pub struct SignedOut;

impl std::fmt::Display for SignedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Google ended the sign-in. Please sign in again.")
    }
}

impl std::error::Error for SignedOut {}

const SCOPES: [&str; 2] = [
    "https://www.googleapis.com/auth/youtube.readonly",
    "https://www.googleapis.com/auth/yt-analytics.readonly",
];
const NUMBERS: &str =
    "views,estimatedMinutesWatched,likes,comments,shares,subscribersGained,subscribersLost";
/// YouTube corrects recent days, so each sync reads this many again.
const READ_AGAIN_DAYS: i64 = 35;
const MAX_TITLE: usize = 200;

/// The user's own Google client, which Google gives them as a small file.
#[derive(Clone, Serialize, Deserialize)]
pub struct Client {
    pub client_id: String,
    pub client_secret: String,
}

/// Kept in the Keychain as one entry.
#[derive(Clone, Serialize, Deserialize)]
pub struct Login {
    #[serde(flatten)]
    pub client: Client,
    pub refresh_token: String,
}

struct Hosts {
    token: String,
    revoke: String,
    data: String,
    analytics: String,
}

impl Hosts {
    /// Tests point a debug build at a stand-in. A release build always talks to Google itself.
    fn get() -> Self {
        if cfg!(debug_assertions)
            && let Ok(base) = std::env::var("DAVANDI_FAKE_GOOGLE")
        {
            return Self {
                token: format!("{base}/token"),
                revoke: format!("{base}/revoke"),
                data: format!("{base}/youtube/v3"),
                analytics: format!("{base}/v2/reports"),
            };
        }
        Self {
            token: "https://oauth2.googleapis.com/token".into(),
            revoke: "https://oauth2.googleapis.com/revoke".into(),
            data: "https://www.googleapis.com/youtube/v3".into(),
            analytics: "https://youtubeanalytics.googleapis.com/v2/reports".into(),
        }
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .user_agent(concat!("davandi/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent()
}

/// Google's own page, where the user signs in and allows reading.
pub fn sign_in_url(client: &Client, redirect: &str, state: &str, challenge: &str) -> String {
    let mut url = String::from("https://accounts.google.com/o/oauth2/v2/auth?");
    for (k, v) in [
        ("client_id", client.client_id.as_str()),
        ("redirect_uri", redirect),
        ("response_type", "code"),
        ("scope", &SCOPES.join(" ")),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("access_type", "offline"),
        ("prompt", "consent"),
    ] {
        url += &format!("{k}={}&", encode(v));
    }
    url.pop();
    url
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
    refresh_token: Option<String>,
    #[serde(default)]
    scope: String,
}

fn token(client: &Client, fields: &[(&str, &str)]) -> Result<Token> {
    let mut form = vec![
        ("client_id", client.client_id.as_str()),
        ("client_secret", client.client_secret.as_str()),
    ];
    form.extend_from_slice(fields);
    let mut res = agent()
        .post(Hosts::get().token)
        .send_form(form)
        .context("couldn't reach Google")?;
    if res.status().is_success() {
        return res
            .body_mut()
            .read_json()
            .context("Google sent an answer Davandi couldn't read");
    }
    let body: Value = res.body_mut().read_json().unwrap_or_default();
    match body["error"].as_str().unwrap_or_default() {
        "invalid_grant" => bail!(SignedOut),
        "invalid_client" | "unauthorized_client" | "deleted_client" => {
            bail!("Google doesn't know this client any more. Please set it up again.")
        }
        other => bail!("Google didn't accept the sign-in ({}).", cut(other)),
    }
}

/// Turns the code that Google sent back into a lasting sign-in.
pub fn finish_sign_in(client: Client, code: &str, verifier: &str, redirect: &str) -> Result<Login> {
    let t = token(
        &client,
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", redirect),
        ],
    )?;
    let given: Vec<_> = t.scope.split(' ').collect();
    if !SCOPES.iter().all(|s| given.contains(s)) {
        bail!("Davandi needs both boxes ticked on Google's page. Please try again and tick both.");
    }
    Ok(Login {
        client,
        refresh_token: t
            .refresh_token
            .context("Google didn't send a lasting sign-in. Please try again.")?,
    })
}

/// Tells Google that Davandi gives its access back.
pub fn revoke(login: &Login) -> Result<()> {
    let res = agent()
        .post(Hosts::get().revoke)
        .send_form([("token", login.refresh_token.as_str())])
        .context("couldn't reach Google")?;
    // 400 means that the access was already gone.
    anyhow::ensure!(
        res.status().is_success() || res.status().as_u16() == 400,
        "Google didn't take the access back (error {})",
        res.status().as_u16()
    );
    Ok(())
}

pub struct YouTube {
    session: YouTubeSession,
    login: Login,
    agent: ureq::Agent,
    hosts: Hosts,
}

impl YouTube {
    pub fn new(login: Login, session: YouTubeSession) -> Self {
        Self {
            session,
            login,
            agent: agent(),
            hosts: Hosts::get(),
        }
    }

    fn get<T: DeserializeOwned>(
        &self,
        access: &str,
        url: &str,
        api: &str,
        query: &[(&str, &str)],
    ) -> Result<T> {
        let mut res = self
            .agent
            .get(url)
            .query_pairs(query.iter().copied())
            .header("Authorization", format!("Bearer {access}"))
            .call()
            .context("couldn't reach YouTube")?;
        let status = res.status().as_u16();
        let body = res.body_mut().with_config().limit(20 * 1024 * 1024);
        if status == 200 {
            return body
                .read_json()
                .context("YouTube sent an answer Davandi couldn't read");
        }
        let body: Value = body.read_json().unwrap_or_default();
        let text = body.to_string();
        let has = |word: &str| text.contains(word);
        if has("SERVICE_DISABLED") || has("accessNotConfigured") {
            bail!("The {api} is off in your Google project. Turn it on there, then update again.");
        }
        if has("commentsDisabled") {
            bail!("Comments are disabled on this video.");
        }
        if has("quotaExceeded") || has("rateLimitExceeded") || status == 429 {
            bail!("YouTube asked Davandi to slow down. It will try again later.");
        }
        match status {
            401 => bail!(SignedOut),
            _ => bail!("YouTube answered with error {status}."),
        }
    }

    fn data<T: DeserializeOwned>(&self, access: &str, what: &str, q: &[(&str, &str)]) -> Result<T> {
        let url = format!("{}/{what}", self.hosts.data);
        self.get(access, &url, "YouTube Data API v3", q)
    }

    fn numbers(
        &self,
        access: &str,
        from: NaiveDate,
        to: NaiveDate,
        metrics: &str,
        extra: &[(&str, &str)],
    ) -> Result<Vec<Vec<Value>>> {
        #[derive(Deserialize)]
        struct Table {
            #[serde(default)]
            rows: Vec<Vec<Value>>,
        }
        let (from, to) = (from.to_string(), to.to_string());
        let mut q = vec![
            ("ids", "channel==MINE"),
            ("startDate", &from),
            ("endDate", &to),
            ("metrics", metrics),
        ];
        q.extend_from_slice(extra);
        let table: Table = self.get(access, &self.hosts.analytics, "YouTube Analytics API", &q)?;
        Ok(table.rows)
    }

    fn periods(
        &self,
        access: &str,
        by: &str,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<Period>> {
        let rows = self.numbers(
            access,
            from,
            to,
            NUMBERS,
            &[("dimensions", by), ("sort", by)],
        )?;
        rows.iter()
            .map(|r| {
                Ok(Period {
                    period: text(r, 0)?,
                    numbers: channel_numbers(r, 1)?,
                })
            })
            .collect()
    }

    fn stretch(&self, access: &str, from: NaiveDate, to: NaiveDate) -> Result<Option<Stretch>> {
        let rows = self.numbers(access, from, to, NUMBERS, &[])?;
        rows.first()
            .map(|r| {
                Ok(Stretch {
                    from,
                    to,
                    numbers: channel_numbers(r, 0)?,
                })
            })
            .transpose()
    }

    fn tops(&self, access: &str, to: NaiveDate, by: &str) -> Result<Vec<Top>> {
        let rows = self.numbers(
            access,
            to - Duration::days(27),
            to,
            "views,estimatedMinutesWatched",
            &[("dimensions", by), ("sort", "-views"), ("maxResults", "10")],
        )?;
        rows.iter()
            .map(|r| {
                Ok(Top {
                    name: text(r, 0)?,
                    title: None,
                    views: number(r, 1)?,
                    minutes_watched: number(r, 2)?,
                })
            })
            .collect()
    }

    /// The newest uploads, and whatever else is among the most watched.
    fn videos(&self, access: &str, uploads: &str, watched: &[Top]) -> Result<Vec<Video>> {
        let list: List<ApiUpload> = self.data(
            access,
            "playlistItems",
            &[
                ("part", "contentDetails"),
                ("playlistId", uploads),
                ("maxResults", "50"),
            ],
        )?;
        let mut ids: Vec<_> = list
            .items
            .into_iter()
            .map(|i| i.content_details.video_id)
            .collect();
        for t in watched {
            if !ids.contains(&t.name) {
                ids.push(t.name.clone());
            }
        }
        let mut videos = Vec::new();
        for some in ids.chunks(50) {
            let list: List<ApiVideo> = self.data(
                access,
                "videos",
                &[
                    ("part", "snippet,statistics,status"),
                    ("id", &some.join(",")),
                ],
            )?;
            videos.extend(list.items.into_iter().map(|v| Video {
                id: v.id,
                title: cut(&v.snippet.title),
                published_at: v.snippet.published_at,
                privacy: v.status.privacy_status,
                views: count(&v.statistics.view_count),
                likes: count(&v.statistics.like_count),
                comments: count(&v.statistics.comment_count),
            }));
        }
        Ok(videos)
    }

    fn access(&self) -> Result<String> {
        Ok(token(
            &self.login.client,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &self.login.refresh_token),
            ],
        )?
        .access_token)
    }
}

impl Source for YouTube {
    fn sync(&self, db: &Mutex<Db>) -> Result<()> {
        let access = self.access()?;
        let mine: List<ApiChannel> = self.data(
            &access,
            "channels",
            &[
                ("part", "snippet,statistics,contentDetails"),
                ("mine", "true"),
            ],
        )?;
        let Some(c) = mine.items.into_iter().next() else {
            bail!("This Google account has no YouTube channel.");
        };
        let made: NaiveDate = c
            .snippet
            .published_at
            .get(..10)
            .and_then(|d| d.parse().ok())
            .context("YouTube didn't say when the channel began")?;
        let channel = Channel {
            id: c.id,
            title: cut(&c.snippet.title),
            subscribers: count(&c.statistics.subscriber_count)
                .filter(|_| !c.statistics.hidden_subscriber_count),
            total_views: count(&c.statistics.view_count).unwrap_or(0),
            videos: count(&c.statistics.video_count).unwrap_or(0),
        };
        let known = {
            let mut db = self.session.writer(db)?;
            // They signed in to another channel, so the first one's numbers may not stay.
            if db
                .meta("youtube_channel_id")?
                .is_some_and(|id| id != channel.id)
            {
                db.delete_youtube()?;
                db.set_meta("youtube_connected", Some("1"))?;
            }
            db.set_meta("youtube_channel_id", Some(&channel.id))?;
            db.set_meta("youtube_channel", Some(&serde_json::to_string(&channel)?))?;
            db.periods(&channel.id, false, "")?
                .last()
                .and_then(|p| p.period.parse::<NaiveDate>().ok())
        };

        // YouTube keeps every day since the channel began, so the first sync reads them all.
        let today = Utc::now().date_naive();
        let from = known.map_or(made, |d| (d - Duration::days(READ_AGAIN_DAYS)).max(made));
        let days = self.periods(&access, "day", from, today)?;
        let last = days.last().and_then(|p| p.period.parse().ok()).or(known);
        self.session.writer(db)?.save_periods(&channel.id, &days)?;

        // Nothing counted yet, as on a channel made this week.
        let Some(last) = last else {
            let videos = self.videos(&access, &c.content_details.related_playlists.uploads, &[])?;
            return self.session.writer(db)?.save_videos(&videos);
        };
        // YouTube wants whole months here, each named by its first day.
        let first_month = first_of_month_back(from, 0);
        let months = self.periods(&access, "month", first_month, first_of_month_back(last, 0))?;
        let week = self.stretch(&access, last - Duration::days(6), last)?;
        let before = self.stretch(&access, last - Duration::days(13), last - Duration::days(7))?;
        let watched = self.tops(&access, last, "video")?;
        let sources = self.tops(&access, last, "insightTrafficSourceType")?;
        let videos = self.videos(
            &access,
            &c.content_details.related_playlists.uploads,
            &watched,
        )?;

        let mut db = self.session.writer(db)?;
        db.save_periods(&channel.id, &months)?;
        for (key, value) in [("youtube_last_7", week), ("youtube_previous_7", before)] {
            let value = value.map(|v| serde_json::to_string(&v)).transpose()?;
            db.set_meta(key, value.as_deref())?;
        }
        db.save_tops("video", &watched)?;
        db.save_tops("source", &sources)?;
        db.save_videos(&videos)
    }
}

fn text(row: &[Value], i: usize) -> Result<String> {
    let v = row.get(i).and_then(Value::as_str);
    Ok(cut(v.context("YouTube left out a column")?))
}

fn number(row: &[Value], i: usize) -> Result<i64> {
    let v = row.get(i).and_then(Value::as_f64);
    Ok(v.context("YouTube left out a column")? as i64)
}

fn channel_numbers(row: &[Value], from: usize) -> Result<ChannelNumbers> {
    let n = |i: usize| number(row, from + i);
    Ok(ChannelNumbers {
        views: n(0)?,
        minutes_watched: n(1)?,
        likes: n(2)?,
        comments: n(3)?,
        shares: n(4)?,
        subscribers_gained: n(5)?,
        subscribers_lost: n(6)?,
    })
}

/// The Data API sends its counts as text.
fn count(v: &Option<String>) -> Option<i64> {
    v.as_ref()?.parse().ok()
}

fn cut(text: &str) -> String {
    text.chars().take(MAX_TITLE).collect()
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Deserialize)]
struct List<T> {
    #[serde(default = "Vec::new")]
    items: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiChannel {
    id: String,
    snippet: ApiSnippet,
    statistics: ApiChannelCounts,
    content_details: ApiChannelDetails,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiSnippet {
    title: String,
    published_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiChannelCounts {
    view_count: Option<String>,
    subscriber_count: Option<String>,
    #[serde(default)]
    hidden_subscriber_count: bool,
    video_count: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiChannelDetails {
    related_playlists: ApiPlaylists,
}

#[derive(Deserialize)]
struct ApiPlaylists {
    uploads: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiUpload {
    content_details: ApiUploadDetails,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiUploadDetails {
    video_id: String,
}

#[derive(Deserialize)]
struct ApiVideo {
    id: String,
    snippet: ApiSnippet,
    #[serde(default)]
    statistics: ApiVideoCounts,
    status: ApiVideoStatus,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ApiVideoCounts {
    view_count: Option<String>,
    like_count: Option<String>,
    comment_count: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiVideoStatus {
    privacy_status: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_google_only_to_read() {
        let client = Client {
            client_id: "id&x".into(),
            client_secret: "s3cret".into(),
        };
        let url = sign_in_url(&client, "http://127.0.0.1:4747", "st", "ch");
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?client_id=id%26x&"));
        assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A4747&"));
        assert!(!url.contains("s3cret"));
        assert!(SCOPES.iter().all(|s| s.ends_with(".readonly")));
    }
}
