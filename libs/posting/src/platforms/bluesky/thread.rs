//! The receipt identifies the original record. Each reply carries a separate strong
//! reference so that an edit invalidates the review without losing the reply history.
use super::{Login, Place, PostRef, session};
use crate::{net::Net, platforms::Incoming};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const THREAD: &str = "https://bsky.social/xrpc/app.bsky.feed.getPostThread";

impl PostRef {
    fn author(&self) -> Result<&str> {
        self.uri
            .strip_prefix("at://")
            .and_then(|s| s.split_once("/app.bsky.feed.post/"))
            .filter(|(did, key)| {
                did.starts_with("did:")
                    && !did.contains('/')
                    && !key.is_empty()
                    && !key.contains(['/', '?', '#'])
                    && !self.cid.is_empty()
            })
            .map(|(did, _)| did)
            .context("Invalid Bluesky post reference.")
    }

    fn from_view(post: &Value) -> Result<Self> {
        let reference = Self {
            uri: post["uri"]
                .as_str()
                .context("Missing Bluesky post.")?
                .into(),
            cid: post["cid"]
                .as_str()
                .context("Missing Bluesky post version.")?
                .into(),
        };
        ensure!(
            post["author"]["did"] == reference.author()?,
            "Bluesky returned a different author."
        );
        Ok(reference)
    }

    fn matches(&self, reference: &Value) -> bool {
        reference["uri"] == self.uri && reference["cid"] == self.cid
    }
}

pub(super) fn original(login: &Login, receipt: &str) -> Result<PostRef> {
    let place: Place = serde_json::from_str(receipt).context("Missing Bluesky receipt.")?;
    ensure!(
        place.root == place.parent && place.root.author()? == login.did,
        "Select the original Bluesky post and account."
    );
    Ok(place.root)
}

pub(super) fn read(net: &Net, login: &Login, root: &PostRef, depth: &str) -> Result<Value> {
    let s = session(net, login)?;
    let mut response = net
        .get(THREAD)
        .bearer(&s.token)
        .query("uri", &root.uri)
        .query("depth", depth)
        .query("parentHeight", "0")
        .send()?;
    if !response.ok() {
        return Err(response.refused(None));
    }
    let thread = response
        .body
        .get_mut("thread")
        .context("Missing Bluesky thread.")?
        .take();
    ensure!(
        PostRef::from_view(&thread["post"])? == *root,
        "The original Bluesky post changed. Check it on Bluesky."
    );
    Ok(thread)
}

#[derive(Serialize, Deserialize)]
struct Target {
    place: Place,
    disabled: bool,
}

/// The record URI stays the same when the author changes its content.
pub fn stable_id(target: &str) -> Option<String> {
    serde_json::from_str::<Target>(target)
        .ok()
        .map(|t| t.place.parent.uri)
}

pub fn can_reply(target: &str) -> bool {
    serde_json::from_str::<Target>(target).is_ok_and(|t| !t.disabled)
}

pub(super) fn target(login: &Login, root: PostRef, target: &str) -> Result<Place> {
    let t: Target = serde_json::from_str(target).context("Select a Bluesky reply.")?;
    ensure!(!t.disabled, "Bluesky disabled replies on this post.");
    ensure!(
        t.place.root == root && t.place.parent.author()? != login.did,
        "Select another person's reply on this Bluesky post."
    );
    Ok(t.place)
}

pub(super) fn replies(login: &Login, root: &PostRef, thread: &Value) -> Result<Vec<Incoming>> {
    // Fetch two levels plus the author's own answers one level below, so a
    // pre-existing response to a nested reply also blocks a duplicate send.
    let hidden = thread["post"]["threadgate"]["record"]["hiddenReplies"].as_array();
    let mut rows = Vec::new();
    let mut stack = vec![(thread, root.clone(), None::<String>, 1)];
    while let Some((node, parent, parent_id, depth)) = stack.pop() {
        let Some(children) = node.get("replies") else {
            continue;
        };
        for child in children.as_array().context("Invalid Bluesky replies.")? {
            if matches!(
                child["$type"].as_str(),
                Some("app.bsky.feed.defs#blockedPost" | "app.bsky.feed.defs#notFoundPost")
            ) {
                continue;
            }
            let view = &child["post"];
            let author = &view["author"];
            let viewer = &author["viewer"];
            if hidden.is_some_and(|ids| ids.contains(&view["uri"]))
                || viewer["muted"] == true
                || viewer["blockedBy"] == true
                || !viewer["blocking"].is_null()
            {
                continue;
            }
            let record = &view["record"];
            let reference = PostRef::from_view(view)?;
            let own = reference.author()? == login.did;
            if depth == 3 && !own {
                continue;
            }
            // An older answer can point at the previous CID of an edited
            // comment. Its parent URI still identifies the same conversation.
            ensure!(
                root.matches(&record["reply"]["root"])
                    && record["reply"]["parent"]["uri"] == parent.uri,
                "Bluesky returned a reply from a different conversation."
            );
            let id = serde_json::to_string(&Target {
                place: Place {
                    root: root.clone(),
                    parent: reference.clone(),
                },
                disabled: view["viewer"]["replyDisabled"] == true,
            })?;
            if depth < 3 {
                stack.push((child, reference, Some(id.clone()), depth + 1));
            }
            rows.push(Incoming {
                id,
                parent: parent_id.clone(),
                author: author["handle"]
                    .as_str()
                    .map_or_else(|| "Bluesky user".into(), |h| format!("@{h}")),
                text: record["text"]
                    .as_str()
                    .context("Missing Bluesky reply text.")?
                    .into(),
                at: record["createdAt"].as_str().map(String::from),
                own,
            });
        }
    }
    Ok(rows)
}
