//! Instagram, for a Business or Creator account, with a token from the user's own Meta app.
//!
//! - A video goes up from this computer. A picture can't: Instagram only fetches one from a public
//!   address.
//! - Each post is prepared in a container first. Only the last request makes it public.
//! - Stories aren't offered. Their format stays, so that drafts from version 0.6 still open.
//!
//! <https://developers.facebook.com/documentation/instagram-platform/content-publishing>

use super::meta::{self, about, upload, wait};
use super::{Account, Connected, Files, Given, Platform, Publisher, pasted};
use crate::Sent;
use crate::formats::{Fetches, Format, Media, POST, check_address};
use crate::net::{Ask, Held, Net, Reply, SignedOut};
use anyhow::{Context, Result, anyhow, bail, ensure};
use chrono::{DateTime, Utc};
use davandi_history::db::Draft;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

const PHOTO: Format = Format {
    platform: "instagram",
    platform_name: "Instagram",
    text: 2_200,
    needs_text: false,
    comments: 3,
    comment: 2_200,
    media: Media::NeedsPicture,
    fetches: Fetches::Jpegs,
    ..POST
};

pub const PLATFORM: Platform = Platform {
    id: "instagram",
    name: "Instagram",
    formats: &[
        PHOTO,
        Format {
            format: "reel",
            name: "Reel",
            media: Media::NeedsVideo,
            largest: Some(300_000_000),
            fetches: Fetches::Nothing,
            ..PHOTO
        },
        Format {
            format: "story",
            name: "Story",
            shown: false,
            text: 0,
            comments: 0,
            comment: 0,
            media: Media::NeedsEither,
            fetches: Fetches::Nothing,
            // Keeps an old draft out of the schedule.
            check: |_| Some(NO_STORY),
            ..PHOTO
        },
    ],
    // A video goes to the second one.
    hosts: &["graph.facebook.com", "rupload.facebook.com"],
    publisher: Some(&Instagram),
};

const API: &str = "https://graph.facebook.com/v27.0";
/// Starts the id of a post that is out when Instagram didn't say which one it is.
const UNKNOWN: &str = "unknown";
const NO_STORY: &str = "Davandi can't post stories. Make it a post or a reel.";
const MAY_NOT_POST: &str =
    "This token may not post on Instagram. Make a new one with instagram_content_publish ticked.";
const MAY_NOT_COMMENT: &str = "This token may not comment on Instagram. Make a new one with instagram_manage_comments ticked.";

struct Instagram;

#[derive(Serialize, Deserialize)]
struct Login {
    token: String,
    user: String,
    name: String,
}

impl Publisher for Instagram {
    fn connect(&self, net: &Net, given: &Given, _: DateTime<Utc>) -> Result<Connected> {
        let Given::Password { user, password } = given else {
            bail!("Instagram is connected with the account's name and a token.");
        };
        let name = user.trim().trim_start_matches('@');
        let allowed = |b: u8| b.is_ascii_alphanumeric() || b == b'.' || b == b'_';
        ensure!(
            (1..=30).contains(&name.len()) && name.bytes().all(allowed),
            "Write the account's username, such as @yourname."
        );
        let mut all = accounts(net, pasted("Instagram", &Given::Token(password))?)?;
        ensure!(
            !all.is_empty(),
            "This token covers no Instagram account. Check that it is a Business or Creator account. For a system user, check that both the app and account are assigned. For Facebook Login, check the linked Page."
        );
        let Some(at) = all.iter().position(|a| a.name.eq_ignore_ascii_case(name)) else {
            let others: Vec<_> = all.iter().take(5).map(|a| format!("@{}", a.name)).collect();
            let others = others.join(", ");
            bail!("This token doesn't cover @{name}. It covers {others}.");
        };
        let login = all.swap_remove(at);
        // Without an answer to this, the token can be good all the same.
        let about = about(net, API, &login.token, &login.token).ok();
        let missing = |a: &meta::About| a.misses(&["instagram_content_publish"]).is_some();
        ensure!(!about.as_ref().is_some_and(missing), MAY_NOT_POST);
        Ok(Connected {
            login: serde_json::to_string(&login)?,
            account: Account {
                key: login.user,
                name: format!("@{}", login.name),
                ends_at: about.and_then(|a| a.ends_at),
                renew_at: None,
                renew_idle: false,
            },
        })
    }

    fn post(&self, net: &Net, login: &str, d: &Draft, files: &Files) -> Result<Sent> {
        let login: Login = serde_json::from_str(login)?;
        let mut fields = Vec::new();
        if !d.text.trim().is_empty() {
            fields.push(("caption", d.text.as_str()));
        }
        let video = match d.format.as_str() {
            "post" => {
                check_address(&d.image_url)?;
                fields.push(("image_url", &d.image_url));
                if !d.extra.alt.is_empty() {
                    fields.push(("alt_text", &d.extra.alt));
                }
                None
            }
            "reel" => {
                fields.push(("media_type", "REELS"));
                fields.push(("upload_type", "resumable"));
                fields.push(("share_to_feed", "true"));
                Some(files.attached.first().context("Add a video.")?)
            }
            _ => bail!(NO_STORY),
        };
        let made = write(net, &login, &format!("{}/media", login.user), fields)
            .prepares()
            .send()?;
        let container = made.text("id").ok_or_else(|| no(&made, MAY_NOT_POST))?;
        if let Some(video) = video {
            send_video(net, &login, &made, video)?;
        }
        let (tries, seconds) = if video.is_some() { (20, 30) } else { (15, 2) };
        ready(net, &login, &container, tries, seconds)?;
        let Some(id) = publish(net, &login, &container)? else {
            return Ok(Sent {
                id: format!("{UNKNOWN} {container}"),
                url: None,
                note: Some("It's on Instagram, but Instagram didn't say where. Look there.".into()),
            });
        };
        // The post is out, so a missing link is no reason to call it failed.
        let url = look(net, &login.token, &id, "permalink")
            .send()
            .ok()
            .and_then(|r| r.text("permalink"))
            .filter(|u| u.starts_with("https://www.instagram.com/"));
        Ok(Sent {
            id,
            url,
            note: None,
        })
    }

    /// Every comment stands below the post itself, so the next one follows the post as well.
    fn comment(&self, net: &Net, login: &str, after: &str, text: &str) -> Result<String> {
        ensure!(
            !after.starts_with(UNKNOWN),
            "Instagram didn't say which post it is, so add the comment on Instagram yourself."
        );
        let login: Login = serde_json::from_str(login)?;
        let to = format!("{after}/comments");
        let made = write(net, &login, &to, vec![("message", text)]).send()?;
        made.text("id").ok_or_else(|| no(&made, MAY_NOT_COMMENT))?;
        Ok(after.into())
    }
}

/// The accounts that a token covers, each with the token that posts to it.
fn accounts(net: &Net, token: &str) -> Result<Vec<Login>> {
    let one = |token: &str, a: &Value| {
        Some(Login {
            token: token.into(),
            user: a["id"].as_str()?.into(),
            name: a["username"].as_str()?.into(),
        })
    };
    let list = "me/assigned_instagram_accounts?limit=100";
    let own = look(net, token, list, "id,username").send()?;
    let own = rows(&own, |a| one(token, a));
    let dead = own.as_ref().is_err_and(|e| e.is::<SignedOut>());
    if dead || own.as_ref().is_ok_and(|all| !all.is_empty()) {
        return own;
    }
    // A token from Facebook Login finds an account through its Page. The Page's own token posts.
    let fields = "name,access_token,instagram_business_account{id,username}";
    let pages = look(net, token, "me/accounts?limit=100", fields).send()?;
    let found = rows(&pages, |p| {
        let token = p["access_token"].as_str()?;
        one(token, &p["instagram_business_account"])
    })?;
    // If there's no Page either, an error of the first list is what the user has to know.
    if found.is_empty() { own } else { Ok(found) }
}

/// The accounts in a list. It's empty for a token that has no such list or may not ask for it.
fn rows(r: &Reply, one: impl Fn(&Value) -> Option<Login>) -> Result<Vec<Login>> {
    match r.body["data"].as_array() {
        Some(rows) => Ok(rows.iter().filter_map(one).collect()),
        None if matches!(codes(r)[0], 10 | 100 | 200..=299) => Ok(Vec::new()),
        None => Err(meta::no(r)),
    }
}

fn look<'a>(net: &'a Net, token: &'a str, at: &str, fields: &'a str) -> Ask<'a> {
    net.get(&format!("{API}/{at}"))
        .query("fields", fields)
        .query("access_token", token)
}

fn write<'a>(
    net: &'a Net,
    login: &'a Login,
    to: &str,
    mut fields: Vec<(&'a str, &'a str)>,
) -> Ask<'a> {
    fields.push(("access_token", &login.token));
    net.post(&format!("{API}/{to}")).form(fields)
}

fn send_video(net: &Net, login: &Login, made: &Reply, video: &Path) -> Result<()> {
    let to = made.text("uri").ok_or_else(|| no(made, MAY_NOT_POST))?;
    let r = upload(net, &to, &login.token, video)?;
    match r.body["debug_info"]["type"].as_str() {
        _ if r.ok() => Ok(()),
        // Meta often says this while it's still working. The container's status is what counts.
        Some("ProcessingFailedError") if r.status == 400 => Ok(()),
        Some(_) => Err(r.refused(Some("the video didn't arrive, so nothing went out."))),
        None => Err(no(&r, MAY_NOT_POST)),
    }
}

/// Waits for the container. One that fails gives the number of the reason in its status text.
fn ready(net: &Net, login: &Login, container: &str, tries: u32, seconds: u64) -> Result<()> {
    let state = || look(net, &login.token, container, "status_code,status").prepares();
    wait(net, || state().send(), "status_code", tries, seconds).map_err(|e| {
        let said = e.to_string();
        let numbers = said.split(|c: char| !c.is_ascii_digit());
        let known = numbers.filter_map(|n| n.parse().ok()).find_map(plain);
        known.map_or(e, |what| anyhow!(what))
    })
}

/// The one public step. Answers with None when it's out and Instagram didn't say which post it is.
/// Only a clear "not ready" is asked again, because nothing went out then.
fn publish(net: &Net, login: &Login, container: &str) -> Result<Option<String>> {
    let to = format!("{}/media_publish", login.user);
    for _ in 0..3 {
        let not_ready = match write(net, login, &to, vec![("creation_id", container)]).send() {
            Ok(r) if r.text("id").is_some() => return Ok(r.text("id")),
            Ok(r) if (400..500).contains(&r.status) => match codes(&r) {
                [_, 2207027] => true,
                // It can be out in spite of these. 1, 2 and 2207001 are problems of Meta's own.
                [1 | 2, _] | [_, 2207001 | 2207032 | 2207051] => false,
                _ => return Err(no(&r, MAY_NOT_POST)),
            },
            Err(e) if e.is::<Held>() => return Err(e),
            _ => false,
        };
        net.pause(5);
        let state = look(net, &login.token, container, "status_code").send();
        if state.is_ok_and(|r| r.body["status_code"] == "PUBLISHED") {
            return Ok(None);
        }
        ensure!(
            not_ready,
            "Instagram didn't say whether it went out. Look there before you try again."
        );
    }
    bail!("Instagram still wasn't ready to publish it, so nothing went out. Try again later.")
}

/// Meta's code for a refusal, and its subcode, which says more.
fn codes(r: &Reply) -> [u64; 2] {
    ["code", "error_subcode"].map(|k| r.body["error"][k].as_u64().unwrap_or_default())
}

fn no(r: &Reply, may_not: &'static str) -> anyhow::Error {
    let codes = codes(r);
    match codes.into_iter().find_map(plain) {
        Some(what) => anyhow!(what),
        None if matches!(codes[0], 10 | 200..=299) => anyhow!(may_not),
        None => meta::no(r),
    }
}

/// What the user can do something about, by Meta's number for it. Each means that nothing went out.
fn plain(number: u64) -> Option<&'static str> {
    Some(match number {
        9004 | 2207052 => {
            "Instagram couldn't fetch the picture from its address. The address has to open for everyone, without a sign-in or a redirect."
        }
        2207003 => "The address of the picture answered too slowly.",
        2207004 => "The picture is over 8 MB.",
        2207005 => "Instagram takes only JPEG pictures.",
        2207009 => "Instagram takes pictures from 4:5 to 1.91:1 only. This one is taller or wider.",
        2207010 => "The caption is too long or has too many hashtags. 30 is the most.",
        2207042 => {
            "This account has reached Instagram's own limit for a day. Nothing went out. Try again tomorrow."
        }
        2207008 | 2207020 => "Instagram waited too long for this one. Nothing went out. Try again.",
        2207026 | 2207053 | 2207082 | 2207085 => {
            "Instagram couldn't use the video, so nothing went out. An upright MP4 with H.264 and AAC works."
        }
        2207050 => {
            "Instagram didn't take this, because the account is restricted. Open Instagram and do what it asks."
        }
        1772107 => "Instagram didn't add the comment.",
        _ => return None,
    })
}
