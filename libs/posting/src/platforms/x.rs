//! X, with a sign-in through the user's own X app. X charges that app for each post, so the bill
//! goes to the user and never through Davandi. The app is a "Native App", which has no secret.

use super::{Account, Connected, Files, Given, Incoming, Metrics, Platform, Publisher};
use crate::Sent;
use crate::formats::{Count, Format, POST};
use crate::net::{Net, Reply, encode};
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Duration, Utc};
use davandi_history::db::Draft;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const PLATFORM: Platform = Platform {
    id: "x",
    name: "X",
    formats: &[Format {
        platform: "x",
        platform_name: "X",
        count: Count::Weighted,
        text: 280,
        comments: 3,
        comment: 280,
        ..POST
    }],
    hosts: &["api.x.com"],
    publisher: Some(&X),
};

const TOKEN: &str = "https://api.x.com/2/oauth2/token";
const SCOPES: &str = "tweet.read tweet.write users.read offline.access";

struct X;

#[derive(Serialize, Deserialize)]
struct Login {
    client: String,
    access: String,
    /// Good for one use. Each use brings the next one.
    refresh: String,
}

fn check_client(id: &str) -> Result<&str> {
    let id = id.trim();
    ensure!(
        (20..=100).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
        "That doesn't look like a Client ID. It stands under OAuth 2.0 in your X app."
    );
    Ok(id)
}

impl Publisher for X {
    fn sign_in_url(
        &self,
        client: &str,
        redirect: &str,
        state: &str,
        challenge: &str,
    ) -> Result<String> {
        let q = [
            ("response_type", "code"),
            ("client_id", check_client(client)?),
            ("redirect_uri", redirect),
            ("scope", SCOPES),
            ("state", state),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
        ]
        .map(|(k, v)| format!("{k}={}", encode(v)));
        Ok(format!("https://x.com/i/oauth2/authorize?{}", q.join("&")))
    }

    fn connect(&self, net: &Net, given: &Given, now: DateTime<Utc>) -> Result<Connected> {
        let Given::SignIn {
            client,
            code,
            verifier,
            redirect,
            ..
        } = given
        else {
            bail!("X is connected with a sign-in.");
        };
        let client = check_client(client)?;
        let r = net
            .post(TOKEN)
            .form(vec![
                ("client_id", client),
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", redirect),
                ("code_verifier", verifier),
            ])
            .prepares()
            .send()?;
        if r.status == 400 || r.status == 401 {
            bail!(
                "X didn't accept the sign-in. Check that your app is a Native App with the callback address from step 2, and try again."
            );
        }
        let (login, renew_at) = take(&r, client, now)?;
        // X can accept a sign-in without enough credits to return the account.
        // Keep the login revocable, but it cannot publish until verified.
        let me = net
            .get("https://api.x.com/2/users/me")
            .bearer(&login.access)
            .send()
            .ok()
            .filter(|r| r.ok());
        let field = |k: &str| me.as_ref()?.body["data"][k].as_str();
        let name = field("username")
            .map(|n| format!("@{n}"))
            .unwrap_or_else(|| "your account".into());
        Ok(Connected {
            login: serde_json::to_string(&login)?,
            account: Account {
                key: field("id").unwrap_or_default().to_owned(),
                name,
                ends_at: None,
                renew_at: Some(renew_at),
                renew_idle: false,
            },
        })
    }

    fn renew(&self, net: &Net, login: &str, a: &Account, now: DateTime<Utc>) -> Result<Connected> {
        let old: Login = serde_json::from_str(login)?;
        let r = net
            .post(TOKEN)
            .form(vec![
                ("client_id", &old.client),
                ("grant_type", "refresh_token"),
                ("refresh_token", &old.refresh),
            ])
            .prepares()
            .send()?;
        // X says 400 both for an old refresh token and for one that was already used.
        if r.status == 400 {
            return Err(r.signed_out());
        }
        let (login, renew_at) = take(&r, &old.client, now)?;
        Ok(Connected {
            login: serde_json::to_string(&login)?,
            account: Account {
                renew_at: Some(renew_at),
                ..a.clone()
            },
        })
    }

    fn post(&self, net: &Net, login: &str, d: &Draft, _: &Files) -> Result<Sent> {
        let id = publish(net, login, json!({ "text": d.text }))?;
        Ok(Sent {
            url: Some(format!("https://x.com/i/web/status/{id}")),
            id,
            note: None,
        })
    }

    fn comment(&self, net: &Net, login: &str, after: &str, text: &str) -> Result<String> {
        let reply = json!({ "in_reply_to_tweet_id": after });
        publish(net, login, json!({ "text": text, "reply": reply }))
    }

    fn insights(&self, net: &Net, login: &str, post: &str) -> Result<Metrics> {
        let login = for_read(login, post)?;
        let r = net
            .get(&format!("https://api.x.com/2/tweets/{post}"))
            .bearer(&login.access)
            .query("tweet.fields", "public_metrics")
            .send()?;
        check_read(&r)?;
        let data = &r.body["data"];
        ensure!(data["id"] == post, "X didn't return the selected post.");
        let counts = &data["public_metrics"];
        ensure!(counts.is_object(), "X didn't return public post metrics.");
        Ok(Metrics {
            impressions: counts["impression_count"].as_u64(),
            likes: counts["like_count"].as_u64(),
            replies: counts["reply_count"].as_u64(),
            shares: counts["retweet_count"]
                .as_u64()
                .or_else(|| counts["repost_count"].as_u64()),
            ..Default::default()
        })
    }

    fn conversation(&self, net: &Net, login: &str, post: &str) -> Result<Vec<Incoming>> {
        let login = for_read(login, post)?;
        // X bills for each returned post and user. Limit a confirmed read to one
        // page of direct replies from the past week, even if more are available.
        let r = net
            .get("https://api.x.com/2/tweets/search/recent")
            .bearer(&login.access)
            .query("query", &format!("in_reply_to_tweet_id:{post}"))
            .query("max_results", "10")
            .query("sort_order", "recency")
            .query(
                "tweet.fields",
                "author_id,in_reply_to_user_id,referenced_tweets,created_at,note_tweet",
            )
            .query("expansions", "author_id")
            .query("user.fields", "username")
            .send()?;
        check_read(&r)?;
        let rows = match r.body["data"].as_array() {
            Some(rows) if !rows.is_empty() => rows,
            _ if r.body["meta"]["result_count"] == 0 && r.body["errors"].is_null() => {
                return Ok(Vec::new());
            }
            _ => bail!("X didn't return the replies."),
        };
        let users = r.body["includes"]["users"].as_array();
        rows.iter()
            .take(10)
            .map(|row| {
                let refs = row["referenced_tweets"]
                    .as_array()
                    .or_else(|| row["referenced_posts"].as_array());
                ensure!(
                    refs.is_some_and(|refs| refs
                        .iter()
                        .any(|t| t["type"] == "replied_to" && t["id"] == post)),
                    "X returned a reply outside this post."
                );
                let author = row["author_id"]
                    .as_str()
                    .context("X didn't identify a reply author.")?;
                let name = users
                    .and_then(|users| users.iter().find(|u| u["id"] == author))
                    .and_then(|user| user["username"].as_str());
                let text = row["note_tweet"]["text"]
                    .as_str()
                    .or_else(|| row["note_post"]["text"].as_str())
                    .or_else(|| row["text"].as_str())
                    .context("X didn't return the text of a reply.")?;
                Ok(Incoming {
                    id: row["id"]
                        .as_str()
                        .context("X didn't identify a reply.")?
                        .into(),
                    parent: None,
                    author: name.map_or_else(|| "X user".into(), |name| format!("@{name}")),
                    text: text.into(),
                    at: row["created_at"].as_str().map(str::to_owned),
                    own: row["in_reply_to_user_id"] == author,
                })
            })
            .collect()
    }

    fn leave(&self, net: &Net, login: &str) -> Result<()> {
        let login: Login = serde_json::from_str(login)?;
        let r = net
            .post("https://api.x.com/2/oauth2/revoke")
            .form(vec![
                ("token", &login.refresh),
                ("client_id", &login.client),
            ])
            .send()?;
        // 400 means that it was already gone.
        ensure!(
            r.ok() || r.status == 400 || r.status == 401,
            "X didn't take the access back."
        );
        Ok(())
    }
}

fn for_read(login: &str, post: &str) -> Result<Login> {
    ensure!(
        (1..=19).contains(&post.len()) && post.bytes().all(|c| c.is_ascii_digit()),
        "Select a confirmed X post."
    );
    Ok(serde_json::from_str(login)?)
}

fn check_read(r: &Reply) -> Result<()> {
    match r.status {
        402 => bail!("X requires API credits for this read. Check your X developer account."),
        403 => bail!("Check X app access and the tweet.read and users.read permissions."),
        _ if !r.ok() => Err(r.refused(None)),
        _ => Ok(()),
    }
}

/// An access token lasts two hours. It's renewed a little early, right before a post.
fn take(r: &Reply, client: &str, now: DateTime<Utc>) -> Result<(Login, DateTime<Utc>)> {
    let access = r.text("access_token").ok_or_else(|| no(r))?;
    let refresh = r
        .text("refresh_token")
        .context("X didn't send a lasting sign-in. Please try again.")?;
    let lasts = r.body["expires_in"].as_i64().unwrap_or(7200);
    let login = Login {
        client: client.into(),
        access,
        refresh,
    };
    Ok((login, now + Duration::seconds(lasts - 300)))
}

fn publish(net: &Net, login: &str, body: serde_json::Value) -> Result<String> {
    let login: Login = serde_json::from_str(login)?;
    let made = net
        .post("https://api.x.com/2/tweets")
        .bearer(&login.access)
        .json(body)
        .send()?;
    if !made.ok() {
        return Err(no(&made));
    }
    made.body["data"]["id"]
        .as_str()
        .map(Into::into)
        .context("X took the post but didn't say which one it is. Look there.")
}

fn no(reply: &Reply) -> anyhow::Error {
    if reply.status == 402 {
        return anyhow::anyhow!(
            "Your X app has no credits left, so it didn't go out. Add some at console.x.com."
        );
    }
    let b = &reply.body;
    reply.refused(b["detail"].as_str().or(b["error_description"].as_str()))
}
