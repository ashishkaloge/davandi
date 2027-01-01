//! What the platforms on Meta's Graph API have in common.

use crate::net::{Net, Reply};
use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Utc};
use std::path::Path;

/// Meta answers with 400 or 500 for a token it no longer takes, and says so in the code. The same
/// for one that asked too often.
pub fn no(reply: &Reply) -> anyhow::Error {
    let e = &reply.body["error"];
    match e["code"].as_u64() {
        Some(190) => reply.signed_out(),
        Some(4 | 17 | 32 | 341 | 613 | 80_000..=80_014) => reply.slow_down(),
        _ => reply.refused(e["error_user_msg"].as_str().or(e["message"].as_str())),
    }
}

/// Whether the token lacks a permission for what was asked.
pub fn denied(reply: &Reply) -> bool {
    let code = reply.body["error"]["code"].as_u64();
    reply.status == 403 || matches!(code, Some(10 | 200..=299))
}

/// What Meta knows about a token. It's a help and not a condition, so each part can be missing.
pub struct About {
    may: Option<Vec<String>>,
    pub ends_at: Option<DateTime<Utc>>,
}

/// `asker` is a token that may ask about `token`. That can be the same one.
pub fn about(net: &Net, api: &str, token: &str, asker: &str) -> Result<About> {
    let r = net
        .get(&format!("{api}/debug_token"))
        .query("input_token", token)
        .query("access_token", asker)
        .send()?;
    let data = &r.body["data"];
    let words = |all: &Vec<serde_json::Value>| {
        let all = all.iter().filter_map(|s| s.as_str());
        all.map(Into::into).collect()
    };
    Ok(About {
        may: data["scopes"].as_array().map(words),
        ends_at: data["expires_at"]
            .as_i64()
            .filter(|t| *t > 0)
            .and_then(|t| DateTime::from_timestamp(t, 0)),
    })
}

impl About {
    /// The first of these permissions that the token doesn't have.
    pub fn misses<'a>(&self, needed: &[&'a str]) -> Option<&'a str> {
        let may = self.may.as_ref()?;
        let missing = |n: &&&str| !may.iter().any(|m| m == **n);
        needed.iter().find(missing).copied()
    }
}

/// Sends a video from this computer to the address that Meta gave for it. Nothing is public yet.
pub fn upload(net: &Net, to: &str, token: &str, video: &Path) -> Result<Reply> {
    let size = video
        .metadata()
        .context("The video isn't there any more.")?
        .len();
    net.post(to)
        .header("authorization", format!("OAuth {token}"))
        .header("offset", "0")
        .header("file_size", size.to_string())
        .file(video)
        .prepares()
        .send()
}

/// Waits until Meta has worked through what it was given. Nothing is public before that.
/// Right after it was made, Meta can say for a moment that there's no such thing. A look that fails
/// says nothing about it either, so the next one counts.
pub fn wait(
    net: &Net,
    look: impl Fn() -> Result<Reply>,
    field: &str,
    tries: u32,
    seconds: u64,
) -> Result<()> {
    let mut unknown = 0;
    let mut trouble = None;
    for _ in 0..tries {
        let state = match look() {
            Ok(s) if s.status >= 500 && s.body["error"]["code"] != 190 => Err(no(&s)),
            state => state,
        };
        let state = match state {
            Ok(state) => state,
            Err(e) => {
                trouble = Some(e);
                net.pause(seconds);
                continue;
            }
        };
        trouble = None;
        match state.body[field].as_str() {
            Some("IN_PROGRESS") => net.pause(seconds),
            Some("ERROR" | "EXPIRED") => {
                let why = ["error_message", "status"]
                    .iter()
                    .find_map(|k| state.body[*k].as_str())
                    .unwrap_or("no reason given");
                let why: String = why.chars().take(200).collect();
                anyhow::bail!("Meta couldn't use it, so it didn't go out: {why}");
            }
            _ if state.ok() => return Ok(()),
            _ if state.body["error"]["code"] == 100 && unknown < 3 => {
                unknown += 1;
                net.pause(seconds);
            }
            _ => return Err(no(&state)),
        }
    }
    Err(trouble.unwrap_or_else(|| {
        anyhow!("Meta was still working on it after a long wait, so it didn't go out.")
    }))
}
