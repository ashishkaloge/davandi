//! Bluesky, with an app password. That is a password for one app only, which can't change the
//! account and which the user can take back at any time. It has no end date.

mod picture;
mod thread;
pub use thread::{can_reply, stable_id};

use super::{Account, Connected, Files, Given, Incoming, Metrics, Platform, Publisher};
use crate::Sent;
use crate::formats::{Count, Format, Media, POST, content_type, links};
use crate::net::{Net, SignedOut};
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, SecondsFormat, Utc};
use davandi_history::db::Draft;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

pub const PLATFORM: Platform = Platform {
    id: "bluesky",
    name: "Bluesky",
    formats: &[Format {
        platform: "bluesky",
        platform_name: "Bluesky",
        count: Count::Seen,
        text: 300,
        comments: 3,
        comment: 300,
        media: Media::Picture,
        pictures: 4,
        largest: Some(2_000_000),
        ..POST
    }],
    hosts: &["bsky.social"],
    publisher: Some(&Bluesky),
};

const API: &str = "https://bsky.social/xrpc/com.atproto";

struct Bluesky;

#[derive(Serialize, Deserialize)]
struct Login {
    did: String,
    app_password: String,
}

/// The first post of a thread and the one to answer. Every reply has to name both.
#[derive(Clone, Serialize, Deserialize)]
struct Place {
    root: PostRef,
    parent: PostRef,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct PostRef {
    uri: String,
    cid: String,
}

impl Publisher for Bluesky {
    fn connect(&self, net: &Net, given: &Given, _: DateTime<Utc>) -> Result<Connected> {
        let Given::Password { user, password } = given else {
            bail!("Bluesky is connected with a handle and an app password.");
        };
        let handle = user.trim().trim_start_matches('@');
        let password = password.trim();
        ensure!(
            handle.contains('.') && !handle.contains(char::is_whitespace),
            "Write your whole handle, such as you.bsky.social."
        );
        // Bluesky makes them as four groups of four. Anything else is likely the account's own
        // password, which Davandi must never have.
        let groups: Vec<_> = password.split('-').collect();
        let app_password = groups.len() == 4
            && groups
                .iter()
                .all(|g| g.len() == 4 && g.bytes().all(|b| b.is_ascii_alphanumeric()));
        ensure!(
            app_password,
            "That isn't an app password. Bluesky makes one for you, and it looks like abcd-efgh-ijkl-mnop. Don't use your own password here."
        );
        let s = sign_in(net, handle, password).map_err(|e| match e.is::<SignedOut>() {
            true => anyhow::anyhow!("Bluesky doesn't know this handle with this app password."),
            false => e,
        })?;
        Ok(Connected {
            login: serde_json::to_string(&Login {
                did: s.did.clone(),
                app_password: password.into(),
            })?,
            account: Account {
                key: s.did,
                name: format!("@{}", s.handle),
                ends_at: None,
                renew_at: None,
                renew_idle: false,
            },
        })
    }

    fn post(&self, net: &Net, login: &str, d: &Draft, files: &Files) -> Result<Sent> {
        let login: Login = serde_json::from_str(login)?;
        let pictures: Vec<_> = files.described(d).collect();
        let (place, uri) = publish(net, &login, &d.text, &pictures, None)?;
        let key = uri.rsplit('/').next().unwrap_or_default();
        Ok(Sent {
            id: serde_json::to_string(&place)?,
            url: Some(format!("https://bsky.app/profile/{}/post/{key}", login.did)),
            note: None,
        })
    }

    fn comment(&self, net: &Net, login: &str, after: &str, text: &str) -> Result<String> {
        let login: Login = serde_json::from_str(login)?;
        let after = serde_json::from_str(after).context("Davandi lost track of the post.")?;
        Ok(serde_json::to_string(
            &publish(net, &login, text, &[], Some(after))?.0,
        )?)
    }

    fn insights(&self, net: &Net, login: &str, post: &str) -> Result<Metrics> {
        let login: Login = serde_json::from_str(login)?;
        let root = thread::original(&login, post)?;
        let page = thread::read(net, &login, &root, "0")?;
        let row = &page["post"];
        Ok(Metrics {
            views: row["viewCount"].as_u64(),
            likes: row["likeCount"].as_u64(),
            replies: row["replyCount"].as_u64(),
            shares: row["repostCount"].as_u64(),
            ..Default::default()
        })
    }

    fn conversation(&self, net: &Net, login: &str, post: &str) -> Result<Vec<Incoming>> {
        let login: Login = serde_json::from_str(login)?;
        let root = thread::original(&login, post)?;
        let page = thread::read(net, &login, &root, "3")?;
        thread::replies(&login, &root, &page)
    }

    fn respond(
        &self,
        net: &Net,
        login: &str,
        post: &str,
        target: &str,
        text: &str,
    ) -> Result<String> {
        let login: Login = serde_json::from_str(login)?;
        let root = thread::original(&login, post)?;
        let after = thread::target(&login, root, target)?;
        let format = &PLATFORM.formats[0];
        ensure!(
            !text.trim().is_empty()
                && format.count.of(text) <= format.comment
                && text.len() <= 3000,
            "Enter a Bluesky reply of up to 300 characters."
        );
        Ok(publish(net, &login, text, &[], Some(after))?.1)
    }
}

struct Session {
    did: String,
    handle: String,
    token: String,
}

/// A session lasts minutes, and posts are rare, so each one starts its own.
fn sign_in(net: &Net, who: &str, password: &str) -> Result<Session> {
    let r = net
        .post(&format!("{API}.server.createSession"))
        .json(json!({ "identifier": who, "password": password }))
        .prepares()
        .send()?;
    match (r.text("did"), r.text("accessJwt")) {
        (Some(did), Some(token)) => Ok(Session {
            did,
            token,
            handle: r.text("handle").unwrap_or_else(|| who.into()),
        }),
        _ => Err(r.refused(None)),
    }
}

fn session(net: &Net, login: &Login) -> Result<Session> {
    let s = sign_in(net, &login.did, &login.app_password)?;
    ensure!(
        s.did == login.did,
        "The Bluesky account changed. Connect it again."
    );
    Ok(s)
}

fn publish(
    net: &Net,
    login: &Login,
    text: &str,
    pictures: &[(&Path, &str)],
    after: Option<Place>,
) -> Result<(Place, String)> {
    let s = session(net, login)?;
    let images = pictures
        .iter()
        .map(|(file, alt)| upload(net, &s, file, alt))
        .collect::<Result<Vec<_>>>()?;
    let mut record = json!({
        "$type": "app.bsky.feed.post",
        "text": text,
        "createdAt": Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
    });
    let marks = marks(text);
    if !marks.is_empty() {
        record["facets"] = marks.into();
    }
    if !images.is_empty() {
        record["embed"] = json!({ "$type": "app.bsky.embed.images", "images": images });
    }
    if let Some(p) = &after {
        record["reply"] = json!({ "root": p.root, "parent": p.parent });
    }
    let made = net
        .post(&format!("{API}.repo.createRecord"))
        .bearer(&s.token)
        .json(json!({ "repo": s.did, "collection": "app.bsky.feed.post", "record": record }))
        .send()?;
    if !made.ok() {
        return Err(made.refused(None));
    }
    let (Some(uri), Some(cid)) = (made.text("uri"), made.text("cid")) else {
        bail!("Bluesky took the post but didn't say which one it is. Look there.");
    };
    let this = PostRef {
        uri: uri.clone(),
        cid,
    };
    let root = after.map_or_else(|| this.clone(), |p| p.root);
    Ok((Place { root, parent: this }, uri))
}

/// Nobody sees the picture before a post names it, so a post never goes out with one missing.
fn upload(net: &Net, s: &Session, file: &Path, alt: &str) -> Result<Value> {
    let bytes = std::fs::read(file).context("A picture of this post is gone.")?;
    let size = picture::size(&bytes);
    let clean = picture::alone(&bytes)
        .context("A picture of this post is broken. Save it again and add it once more.")?;
    let r = net
        .post(&format!("{API}.repo.uploadBlob"))
        .bearer(&s.token)
        .bytes(clean, content_type(&file.to_string_lossy()))
        .prepares()
        .send()?;
    let blob = &r.body["blob"];
    if !r.ok() || !blob.is_object() {
        return Err(r.refused(None).context("A picture didn't arrive"));
    }
    let mut image = json!({ "alt": alt, "image": blob });
    // It shows a picture as a square until it knows this.
    if let Some((width, height)) = size {
        image["aspectRatio"] = json!({ "width": width, "height": height });
    }
    Ok(image)
}

/// Bluesky makes nothing clickable by itself. The app that posts says where the links and
/// hashtags are, in bytes.
fn marks(text: &str) -> Vec<Value> {
    let mark = |from: usize, len: usize, what: Value| json!({ "index": { "byteStart": from, "byteEnd": from + len }, "features": [what] });
    let mut out: Vec<_> = links(text)
        .map(|(at, l)| {
            let link = json!({ "$type": "app.bsky.richtext.facet#link", "uri": l });
            mark(at, l.len(), link)
        })
        .collect();
    for (at, _) in text.match_indices('#') {
        let before = text[..at].chars().next_back();
        let rest = &text[at + 1..];
        let end = rest
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        let tag = &rest[..end];
        // A number alone, like #42, is an issue and not a subject.
        if before.is_none_or(char::is_whitespace)
            && tag.chars().any(char::is_alphabetic)
            && tag.chars().count() <= 64
        {
            let what = json!({ "$type": "app.bsky.richtext.facet#tag", "tag": tag });
            out.push(mark(at, end + 1, what));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_links_and_hashtags_by_their_bytes() {
        let m = marks("🚀 https://a.dev. #rust #42 a#b");
        assert_eq!(m.len(), 2, "{m:?}");
        assert_eq!(m[0]["index"], json!({ "byteStart": 5, "byteEnd": 18 }));
        assert_eq!(m[0]["features"][0]["uri"], "https://a.dev");
        assert_eq!(m[1]["features"][0]["tag"], "rust");
    }

    #[test]
    fn never_takes_the_accounts_own_password() {
        let net = Net::new(&PLATFORM);
        let connect = |user, password| {
            let given = Given::Password { user, password };
            let e = Bluesky.connect(&net, &given, Utc::now()).err().unwrap();
            e.to_string()
        };
        for bad in ["hunter2", "my-own-long-password", "abcd-efgh-ijkl", ""] {
            assert!(connect("me.bsky.social", bad).contains("app password"));
        }
        assert!(connect("me", "abcd-efgh-ijkl-mnop").contains("whole handle"));
    }
}
