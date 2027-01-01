//! Threads, with a token that the user makes for themselves in their own Meta app. It lasts 60
//! days, and Davandi renews it long before that, without any secret of the app.

use super::meta::{about, denied, no, wait};
use super::{Account, Connected, Files, Given, Incoming, Metrics, Platform, Publisher, pasted};
use crate::Sent;
use crate::formats::{Count, Fetches, Format, POST, check_address, check_topic};
use crate::net::{Ask, Net, Reply, SignedOut};
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Duration, Utc};
use davandi_history::db::Draft;
use serde::{Deserialize, Serialize};

pub const PLATFORM: Platform = Platform {
    id: "threads",
    name: "Threads",
    formats: &[Format {
        platform: "threads",
        platform_name: "Threads",
        count: Count::EmojiBytes,
        text: 500,
        comments: 3,
        comment: 500,
        fetches: Fetches::Pictures,
        topic: true,
        ..POST
    }],
    hosts: &["graph.threads.com"],
    publisher: Some(&Threads),
};

const API: &str = "https://graph.threads.com/v1.0";
const LASTS_DAYS: i64 = 60;
const RENEW_DAYS: i64 = 7;

struct Threads;

#[derive(Serialize, Deserialize)]
struct Login {
    token: String,
    user: String,
}

fn account(key: String, name: String, ends_at: DateTime<Utc>, now: DateTime<Utc>) -> Account {
    Account {
        key,
        name,
        ends_at: Some(ends_at),
        // Never past the end, for a token that was already old when it was pasted.
        renew_at: Some((now + Duration::days(RENEW_DAYS)).min(ends_at - Duration::days(1))),
        renew_idle: true,
    }
}

impl Publisher for Threads {
    fn connect(&self, net: &Net, given: &Given, now: DateTime<Utc>) -> Result<Connected> {
        let token = pasted("Threads", given)?;
        let me = net
            .get(&format!("{API}/me?fields=id,username"))
            .query("access_token", token)
            .send()?;
        let user = me.text("id").ok_or_else(|| no(&me))?;
        let about = about(net, API, token, token)?;
        if about.misses(&["threads_content_publish"]).is_some() {
            bail!(
                "This token can only read. Add threads_content_publish in your Meta app, and generate a new token."
            );
        }
        let ends_at = about.ends_at.unwrap_or(now + Duration::days(LASTS_DAYS));
        let name = me
            .text("username")
            .map_or("your account".into(), |n| format!("@{n}"));
        Ok(Connected {
            login: serde_json::to_string(&Login {
                token: token.into(),
                user: user.clone(),
            })?,
            account: account(user, name, ends_at, now),
        })
    }

    /// The token has to be a day old for this.
    fn renew(&self, net: &Net, login: &str, a: &Account, now: DateTime<Utc>) -> Result<Connected> {
        let mut login: Login = serde_json::from_str(login)?;
        let r = net
            .get("https://graph.threads.com/refresh_access_token?grant_type=th_refresh_token")
            .query("access_token", &login.token)
            .send()?;
        login.token = r.text("access_token").ok_or_else(|| no(&r))?;
        let lasts = r.body["expires_in"].as_i64().unwrap_or(LASTS_DAYS * 86_400);
        Ok(Connected {
            login: serde_json::to_string(&login)?,
            account: account(
                a.key.clone(),
                a.name.clone(),
                now + Duration::seconds(lasts),
                now,
            ),
        })
    }

    fn post(&self, net: &Net, login: &str, d: &Draft, _: &Files) -> Result<Sent> {
        let login: Login = serde_json::from_str(login)?;
        check_topic(&d.topic)?;
        let kind = if d.image_url.is_empty() {
            "TEXT"
        } else {
            "IMAGE"
        };
        let mut fields = vec![("media_type", kind)];
        if !d.text.trim().is_empty() {
            fields.push(("text", d.text.as_str()));
        }
        if !d.image_url.is_empty() {
            check_address(&d.image_url)?;
            fields.push(("image_url", &d.image_url));
            if !d.extra.alt.is_empty() {
                fields.push(("alt_text", &d.extra.alt));
            }
        }
        if !d.topic.is_empty() {
            fields.push(("topic_tag", &d.topic));
        }
        let id = publish(net, &login, &fields, false)?;
        // The post is out, so a missing link is no reason to call it failed.
        let url = net
            .get(&format!("{API}/{id}?fields=permalink"))
            .query("access_token", &login.token)
            .send()
            .ok()
            .and_then(|r| r.text("permalink"))
            .filter(|u| {
                u.starts_with("https://www.threads.com/")
                    || u.starts_with("https://www.threads.net/")
            });
        Ok(Sent {
            id,
            url,
            note: None,
        })
    }

    fn comment(&self, net: &Net, login: &str, after: &str, text: &str) -> Result<String> {
        publish(
            net,
            &serde_json::from_str(login)?,
            &[
                ("media_type", "TEXT"),
                ("text", text),
                ("reply_to_id", after),
            ],
            true,
        )
    }

    fn conversation(&self, net: &Net, login: &str, post: &str) -> Result<Vec<Incoming>> {
        let login: Login = serde_json::from_str(login)?;
        media_id(post)?;
        let mut replies = Vec::new();
        let mut after = None::<String>;
        // Trust the cursor only. Paging links can carry tokens and must never be followed.
        for _ in 0..10 {
            let mut req = net.get(&format!("{API}/{post}/conversation"))
                .query("fields","id,username,text,timestamp,is_reply_owned_by_me,root_post,replied_to,hide_status")
                .query("reverse", "true")
                .query("limit", "50")
                .query("access_token", &login.token);
            if let Some(cursor) = &after {
                req = req.query("after", cursor);
            }
            let page = req.send()?;
            for item in data(&page, "threads_read_replies")? {
                // Hidden and restricted conversations stay on Threads.
                if !matches!(
                    item["hide_status"].as_str(),
                    None | Some("NOT_HUSHED" | "UNHUSHED")
                ) {
                    continue;
                }
                ensure!(
                    item["root_post"]["id"].as_str() == Some(post),
                    "Threads returned a reply from a different conversation."
                );
                let id = item["id"].as_str().context("Missing Threads reply ID.")?;
                media_id(id)?;
                let parent = item["replied_to"]["id"].as_str().filter(|&id| id != post);
                let at = item["timestamp"].as_str().and_then(|s| {
                    DateTime::parse_from_rfc3339(s)
                        .or_else(|_| DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%z"))
                        .ok()
                        .map(|t| t.to_rfc3339())
                });
                replies.push(Incoming {
                    id: id.into(),
                    parent: parent.map(String::from),
                    author: item["username"]
                        .as_str()
                        .map(|n| format!("@{n}"))
                        .unwrap_or_else(|| "Threads user".into()),
                    text: item["text"].as_str().unwrap_or_default().into(),
                    at,
                    own: item["is_reply_owned_by_me"]
                        .as_bool()
                        .context("Threads didn't identify the reply owner.")?,
                });
            }
            if page.body["paging"]["next"].as_str().is_none() {
                return Ok(replies);
            }
            let next = page.body["paging"]["cursors"]["after"]
                .as_str()
                .filter(|s| !s.is_empty() && Some(*s) != after.as_deref())
                .context("Missing next page of Threads replies.")?;
            after = Some(next.to_owned());
        }
        bail!("This conversation has more than ten pages. Check it on Threads.")
    }

    fn insights(&self, net: &Net, login: &str, post: &str) -> Result<Metrics> {
        let login: Login = serde_json::from_str(login)?;
        media_id(post)?;
        let page = net
            .get(&format!("{API}/{post}/insights"))
            .query("metric", "views,likes,replies,shares")
            .query("access_token", &login.token)
            .send()?;
        let rows = data(&page, "threads_manage_insights")?;
        let get = |name: &str| {
            let row = rows.iter().find(|m| m["name"] == name)?;
            row["values"][0]["value"].as_u64()
        };
        Ok(Metrics {
            views: get("views"),
            likes: get("likes"),
            replies: get("replies"),
            shares: get("shares"),
            ..Default::default()
        })
    }

    fn respond(
        &self,
        net: &Net,
        login: &str,
        post: &str,
        target: &str,
        text: &str,
    ) -> Result<String> {
        media_id(post)?;
        media_id(target)?;
        ensure!(
            target != post && !text.trim().is_empty() && Count::EmojiBytes.of(text) <= 500,
            "Choose a reply and enter up to 500 characters."
        );
        publish(
            net,
            &serde_json::from_str(login)?,
            &[
                ("media_type", "TEXT"),
                ("text", text),
                ("reply_to_id", target),
            ],
            false,
        )
    }
}

fn media_id(id: &str) -> Result<()> {
    ensure!(
        !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()),
        "Invalid Threads media ID."
    );
    Ok(())
}

fn data<'a>(page: &'a Reply, scope: &str) -> Result<&'a [serde_json::Value]> {
    if denied(page) {
        bail!("Check {scope} in your Meta app and reconnect Threads with a new token.");
    }
    if !page.ok() || !page.body["error"].is_null() {
        return Err(if page.body["error"]["code"] == 190 {
            page.signed_out()
        } else {
            page.refused(None)
        });
    }
    page.body["data"]
        .as_array()
        .map(Vec::as_slice)
        .context("Threads didn't return a list.")
}

fn write<'a>(net: &'a Net, login: &'a Login, to: &str, fields: &[(&'a str, &'a str)]) -> Ask<'a> {
    let mut form = vec![("access_token", login.token.as_str())];
    form.extend_from_slice(fields);
    net.post(&format!("{API}/{}/{to}", login.user)).form(form)
}

/// Nothing is public until the final call, which is never repeated.
fn publish(net: &Net, login: &Login, fields: &[(&str, &str)], follow_up: bool) -> Result<String> {
    let mut tries = 0;
    let ready = loop {
        let made = write(net, login, "threads", fields).prepares().send()?;
        if let Some(id) = made.text("id") {
            break id;
        }
        let e = no(&made);
        tries += 1;
        // A post that has only just gone out can't be answered for a moment.
        if !follow_up || tries == 4 || e.is::<SignedOut>() {
            return Err(e);
        }
        net.pause(4);
    };
    let look = || {
        net.get(&format!("{API}/{ready}?fields=status,error_message"))
            .query("access_token", &login.token)
            .prepares()
            .send()
    };
    wait(net, look, "status", 15, 2)?;
    let out = write(net, login, "threads_publish", &[("creation_id", &ready)]).send()?;
    if !out.ok() {
        return Err(no(&out));
    }
    out.text("id")
        .context("Threads took the post but didn't say which one it is. Look there.")
}
