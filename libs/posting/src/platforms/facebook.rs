//! A Page on Facebook. No app can post to a personal profile. The user makes a token in their own
//! Meta app, and Davandi takes the Page's own token out of it and forgets the user's.
//!
//! - The user extends their token first, because only then does the Page's have no end.
//! - Pictures go up hidden, and the post shows them. A reel is public only after its finish.
//! - Nothing is taken back on leaving, because that would end the user's other Pages too.
//!
//! <https://developers.facebook.com/documentation/pages-api/posts> and
//! <https://developers.facebook.com/documentation/video-api/guides/reels-publishing>

use super::meta::{self, about, upload};
use super::{Account, Connected, Files, Given, Platform, Publisher, pasted};
use crate::Sent;
use crate::formats::{Format, Media, POST, links};
use crate::net::{Ask, Net, Reply, SignedOut};
use anyhow::{Context, Result, anyhow, bail, ensure};
use chrono::{DateTime, Utc};
use davandi_history::db::Draft;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

const TEXT: Format = Format {
    platform: "facebook",
    platform_name: "Facebook",
    text: 63_206,
    comments: 3,
    comment: 8_000,
    media: Media::Picture,
    pictures: 4,
    ..POST
};

pub const PLATFORM: Platform = Platform {
    id: "facebook",
    name: "Facebook",
    formats: &[
        TEXT,
        Format {
            format: "reel",
            name: "Reel",
            needs_text: false,
            media: Media::NeedsVideo,
            pictures: 1,
            ..TEXT
        },
    ],
    hosts: &["graph.facebook.com", "rupload.facebook.com"],
    publisher: Some(&Facebook),
};

const API: &str = "https://graph.facebook.com/v27.0";
const NO_POSTS: &str =
    "This token may not post on the Page. Make a new one with pages_manage_posts ticked.";
const NO_COMMENTS: &str =
    "This token may not comment on the Page. Make a new one with pages_manage_engagement ticked.";

struct Facebook;

#[derive(Serialize, Deserialize)]
struct Login {
    page: String,
    token: String,
}

impl Publisher for Facebook {
    fn connect(&self, net: &Net, given: &Given, _: DateTime<Utc>) -> Result<Connected> {
        let (user, wanted) = match given {
            Given::Page {
                token,
                organization,
            } => (pasted("Facebook", &Given::Token(token))?, *organization),
            _ => (pasted("Facebook", given)?, ""),
        };
        let covered = "me/accounts?fields=id,name,tasks,access_token&limit=100";
        let all = read(net, user, covered)?;
        let pages = all.body["data"].as_array().filter(|_| all.ok());
        let page = choose(pages.ok_or_else(|| meta::no(&all))?, wanted)?;
        // Some Pages have PROFILE_PLUS_ in front of these.
        let enough = ["CREATE_CONTENT", "MANAGE", "FULL_CONTROL"];
        let may = |task: &Value| {
            let task = task.as_str().unwrap_or_default();
            enough.iter().any(|end| task.ends_with(end))
        };
        ensure!(
            page["tasks"].as_array().is_none_or(|t| t.iter().any(may)),
            "You aren't allowed to post on this Page. Ask someone who manages it."
        );
        let (id, token) = (field(page, "id"), field(page, "access_token"));
        ensure!(
            !id.is_empty() && !token.is_empty(),
            "This token can't post on this Page. Make a new one, and tick the Page when Facebook asks."
        );
        let about = about(net, API, token, user)?;
        // First, because a new token has to be extended again.
        if let Some(missing) = about.misses(&["pages_manage_posts", "pages_read_engagement"]) {
            bail!("This token may not post on the Page. Make a new one with {missing} ticked.");
        }
        ensure!(
            about.ends_at.is_none(),
            "This token ends soon. Press Extend Access Token first, and copy the new one."
        );
        Ok(Connected {
            login: serde_json::to_string(&Login {
                page: id.into(),
                token: token.into(),
            })?,
            account: Account {
                key: id.into(),
                name: field(page, "name").into(),
                ends_at: None,
                renew_at: None,
                renew_idle: false,
            },
        })
    }

    fn post(&self, net: &Net, login: &str, d: &Draft, files: &Files) -> Result<Sent> {
        let login: Login = serde_json::from_str(login)?;
        if d.format == "reel" {
            let video = files.attached.first().context("Add a video.")?;
            return reel(net, &login, &d.text, video);
        }
        let mut pictures = Vec::new();
        for (i, (file, alt)) in files.described(d).enumerate() {
            let shown = json!({ "media_fbid": picture(net, &login, file, alt)? });
            pictures.push((format!("attached_media[{i}]"), shown.to_string()));
        }
        let mut form = vec![("message", d.text.as_str())];
        form.extend(pictures.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        // It becomes a card, which has no place beside pictures.
        let link = links(&d.text).map(|(_, link)| ("link", link)).next();
        form.extend(link.filter(|(_, l)| pictures.is_empty() && !on_facebook(l)));
        let made = publish(net, &login, &format!("{}/feed", login.page), &form)?;
        let so = "Nothing went out. ";
        let id = made.text("id").ok_or_else(|| no(&made, so, NO_POSTS))?;
        // The post is out, so a missing link is no reason to call it failed.
        let url = read(net, &login.token, &format!("{id}?fields=permalink_url"))
            .ok()
            .and_then(|r| r.text("permalink_url"))
            .filter(|u| u.starts_with("https://www.facebook.com/"))
            .unwrap_or_else(|| format!("https://www.facebook.com/{id}"));
        Ok(Sent {
            id,
            url: Some(url),
            note: None,
        })
    }

    /// Answers with the post again, so that the next one doesn't go under this comment.
    fn comment(&self, net: &Net, login: &str, post: &str, text: &str) -> Result<String> {
        let login: Login = serde_json::from_str(login)?;
        let to = format!("{post}/comments");
        let made = publish(net, &login, &to, &[("message", text)])?;
        made.text("id").ok_or_else(|| no(&made, "", NO_COMMENTS))?;
        Ok(post.into())
    }
}

/// Empty where Facebook left it out.
fn field<'a>(page: &'a Value, name: &str) -> &'a str {
    page[name].as_str().unwrap_or_default().trim()
}

/// A token can cover several Pages, and only the user knows which one they mean.
fn choose<'a>(pages: &'a [Value], wanted: &str) -> Result<&'a Value> {
    ensure!(
        !pages.is_empty(),
        "This token covers no Page. Tick your Page when Facebook asks, and make a new token."
    );
    let wanted = wanted.trim().to_lowercase();
    let name = |p: &Value| field(p, "name").to_lowercase();
    let mut fitting = pages
        .iter()
        .filter(|p| wanted.is_empty() || field(p, "id") == wanted || name(p) == wanted);
    if let (Some(page), None) = (fitting.next(), fitting.next()) {
        return Ok(page);
    }
    let named = |p: &Value| format!("{:.60} ({})", field(p, "name"), field(p, "id"));
    let mut list: Vec<_> = pages.iter().take(10).map(named).collect();
    while list.join(", ").len() > 300 {
        list.pop();
    }
    let more = match pages.len() - list.len() {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    let list = list.join(", ");
    bail!("Type the name or the number of the Page to connect. This token covers {list}{more}.")
}

/// Facebook makes no card of its own addresses, and can refuse a post because of one.
fn on_facebook(link: &str) -> bool {
    let host = link.split(['/', ':', '?', '#']).nth(3).unwrap_or_default();
    format!(".{}", host.to_ascii_lowercase()).ends_with(".facebook.com")
}

fn read(net: &Net, token: &str, what: &str) -> Result<Reply> {
    net.get(&format!("{API}/{what}"))
        .query("access_token", token)
        .send()
}

fn write<'a>(net: &'a Net, login: &'a Login, to: &str, fields: &[(&'a str, &'a str)]) -> Ask<'a> {
    let mut form = vec![("access_token", login.token.as_str())];
    form.extend_from_slice(fields);
    net.post(&format!("{API}/{to}")).form(form)
}

/// What this sends is public at once, so it is never repeated.
fn publish(net: &Net, login: &Login, to: &str, fields: &[(&str, &str)]) -> Result<Reply> {
    let mut reply = write(net, login, to, fields).send()?;
    // Codes up to 2 are Facebook's own trouble and no refusal, even with a 400. It may be out.
    if matches!(reply.body["error"]["code"].as_i64(), Some(..=2)) {
        reply.status = reply.status.max(500);
    }
    Ok(reply)
}

/// Hidden until the post shows it.
fn picture(net: &Net, login: &Login, file: &Path, alt: &str) -> Result<String> {
    let mut form = vec![("access_token", &*login.token), ("published", "false")];
    if !alt.is_empty() {
        form.push(("alt_text_custom", alt));
    }
    let sent = net
        .post(&format!("{API}/{}/photos", login.page))
        .picture(form, file)
        .prepares()
        .send()?;
    let so = "The picture didn't arrive, so nothing went out. ";
    sent.text("id").ok_or_else(|| no(&sent, so, NO_POSTS))
}

/// Only the finish makes it public. From then on it counts as sent, unless Facebook says itself
/// that it couldn't use the video.
fn reel(net: &Net, login: &Login, text: &str, video: &Path) -> Result<Sent> {
    let reels = format!("{}/video_reels", login.page);
    let so = "The video didn't arrive, so nothing went out. ";
    let place = write(net, login, &reels, &[("upload_phase", "start")])
        .prepares()
        .send()?;
    let (Some(id), Some(to)) = (place.text("video_id"), place.text("upload_url")) else {
        return Err(no(&place, so, NO_POSTS));
    };
    let arrived = upload(net, &to, &login.token, video)?;
    if arrived.body["success"] != true {
        return Err(no(&arrived, so, NO_POSTS));
    }
    let look = |fields: &str| read(net, &login.token, &format!("{id}?fields={fields}"));
    if let Ok(state) = look("status") {
        usable(&state.body["status"])?;
    }
    let finish = [
        ("video_id", &*id),
        ("upload_phase", "finish"),
        ("video_state", "PUBLISHED"),
        ("description", text),
    ];
    let out = publish(net, login, &reels, &finish)?;
    if out.body["success"] != true {
        return Err(no(&out, "Nothing went out. ", NO_POSTS));
    }
    let mut note = Some("Facebook is still working on this reel. Look there in a while.".into());
    for _ in 0..60 {
        let Some(state) = look("status,permalink_url").ok().filter(Reply::ok) else {
            break;
        };
        let status = &state.body["status"];
        if status["publishing_phase"]["status"] == "complete" || usable(status)? == "ready" {
            note = None;
            break;
        }
        net.pause(10);
    }
    let url = Some(format!("https://www.facebook.com/reel/{id}"));
    Ok(Sent { id, url, note })
}

/// The state of the video. Stops at an error in any phase first, because nothing is public then.
fn usable(status: &Value) -> Result<&str> {
    let phases = ["uploading_phase", "processing_phase", "publishing_phase"].map(|p| &status[p]);
    let state = status["video_status"].as_str().unwrap_or_default();
    let over = matches!(state, "error" | "expired" | "upload_failed");
    let failed = |p: &&Value| p["status"] == "error" || !p["error"].is_null();
    if !over && !phases.iter().any(failed) {
        return Ok(state);
    }
    let why = phases.iter().find_map(|p| p["error"]["message"].as_str());
    let why = why.unwrap_or("no reason given");
    bail!("Nothing went out. Facebook couldn't use the video: {why:.200}")
}

/// Why Facebook refused something. `so` goes first and says what that means for the post, and
/// `denied` is for a permission that the token doesn't have.
fn no(reply: &Reply, so: &str, denied: &str) -> anyhow::Error {
    let number = |k: &str| reply.body["error"][k].as_u64();
    let (code, detail) = (number("code"), number("error_subcode"));
    let missing = matches!(code, Some(10 | 200..=299)).then_some(denied);
    if let Some(why) = detail.and_then(plain).or(code.and_then(plain)).or(missing) {
        return anyhow!("{so}{why}");
    }
    let e = meta::no(reply);
    let limit = e.to_string() == reply.slow_down().to_string();
    // A limit is a refusal with any status. A dead login and an unclear answer explain themselves.
    match limit || (300..500).contains(&reply.status) && !e.is::<SignedOut>() {
        true => anyhow!("{so}{e}"),
        false => e,
    }
}

/// What the user can do something about, by the number that Facebook gives it.
fn plain(number: u64) -> Option<&'static str> {
    Some(match number {
        33 => "The Page or the post isn't there any more, or this token can't see it.",
        459 | 464 => {
            "Facebook wants you to confirm your account first. Open facebook.com, do what it asks, and try again."
        }
        368 => {
            "Facebook has blocked posting on this Page for a while. Look there before you try again."
        }
        506 => "Facebook refused this because it's the same as your last post.",
        1_609_005 | 1_609_008 => "Facebook couldn't use the link in this post.",
        324 | 1_366_046 => "Facebook couldn't use the picture. Try a JPEG or PNG under 4 MB.",
        1_363_128 => "A reel has to be 3 to 90 seconds long.",
        1_363_040 => "The shape of a reel has to be between 16:9 and 9:16.",
        1_363_127 => "A reel needs at least 540 by 960 pixels.",
        1_363_129 => "A reel needs 24 to 60 frames a second.",
        1_404_078 | 4_854_002 => {
            "Facebook wants you to confirm who you are before you post on this Page. Open facebook.com to do it."
        }
        1_404_102 | 1_346_003 => "Facebook says this breaks its rules.",
        1_404_112 => "This Page can't post for now. Look at its Page quality on Facebook.",
        _ => return None,
    })
}
