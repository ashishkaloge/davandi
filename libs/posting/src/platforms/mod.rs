//! One module for each platform, and nothing about a platform outside its module. To add one,
//! read `docs/adding-a-platform.md`.
//!
//! A module gets the login of its own platform handed to it and never looks for one. Davandi
//! keeps each login in its own Keychain entry.

pub mod bluesky;
pub mod facebook;
pub mod github;
pub mod instagram;
pub mod linkedin;
mod meta;
pub mod threads;
pub mod x;
pub mod youtube;

use crate::Sent;
use crate::formats::Format;
use crate::net::Net;
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Utc};
use davandi_history::db::{Db, Draft};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Every platform, in the order that the dashboard shows them.
pub const ALL: &[&Platform] = &[
    &github::PLATFORM,
    &youtube::PLATFORM,
    &linkedin::PLATFORM,
    &threads::PLATFORM,
    &x::PLATFORM,
    &bluesky::PLATFORM,
    &instagram::PLATFORM,
    &facebook::PLATFORM,
];

pub fn find(id: &str) -> Option<&'static Platform> {
    ALL.iter().find(|p| p.id == id).copied()
}

pub struct Platform {
    /// Lower case, without spaces. It never changes, because drafts and logins are saved under it.
    pub id: &'static str,
    pub name: &'static str,
    pub formats: &'static [Format],
    /// The only addresses that its module can reach.
    pub hosts: &'static [&'static str],
    /// None for a platform that supports drafts and previews only.
    pub publisher: Option<&'static dyn Publisher>,
}

/// What the user gave to connect their account.
pub enum Given<'a> {
    /// Pasted into the card
    Token(&'a str),
    Page {
        token: &'a str,
        organization: &'a str,
    },
    /// A name together with a password made for Davandi alone, never the account's own
    Password { user: &'a str, password: &'a str },
    /// From the platform's own page, where the user signed in
    SignIn {
        client: &'a str,
        /// Empty where the platform gives an app on a computer none. Where it does, it isn't
        /// really one, but the platform asks for it.
        secret: &'a str,
        code: &'a str,
        verifier: &'a str,
        redirect: &'a str,
    },
}

/// A login and what may be shown about it. The login is the module's own to read: Davandi only
/// keeps it safe and hands it back.
pub struct Connected {
    pub login: String,
    pub account: Account,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    /// On connect the platform supplies its immutable user ID. The API replaces it with
    /// an opaque account key before storing or showing it. Renewals keep that key.
    #[serde(default)]
    pub key: String,
    pub name: String,
    /// When the platform stops taking the login, unless it is renewed.
    #[serde(default)]
    pub ends_at: Option<DateTime<Utc>>,
    /// From when on Davandi should renew it.
    #[serde(default)]
    pub renew_at: Option<DateTime<Utc>>,
    /// Whether to renew it even when nothing is posted, so that it never ends.
    #[serde(default)]
    pub renew_idle: bool,
}

/// The account details shared by the dashboard and the queue. No credentials.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shown {
    #[serde(flatten)]
    pub account: Account,
    #[serde(default)]
    pub problem: Option<String>,
}

impl Shown {
    pub fn is_ready(&self) -> bool {
        self.problem.is_none()
            && !self.account.key.is_empty()
            && self.account.ends_at.is_none_or(|end| end > Utc::now())
    }
}

pub fn place(platform: &str) -> String {
    format!("post_{platform}_account")
}

pub fn others(platform: &str) -> String {
    format!("post_{platform}_others")
}

/// The original account keeps its own slot. Extra accounts stay in connection order,
/// even after the first one is disconnected.
pub fn accounts(db: &Db, platform: &str) -> Result<Vec<Shown>> {
    let first = db.meta(&place(platform))?;
    let more = db.meta(&others(platform))?;
    let mut list: Vec<Shown> = serde_json::from_str(more.as_deref().unwrap_or("[]"))?;
    if let Some(first) = first {
        list.insert(0, serde_json::from_str(&first)?);
    }
    for a in &mut list {
        if a.account.key.is_empty() && a.problem.is_none() {
            let name = find(platform).map_or(platform, |p| p.name);
            a.problem = Some(format!(
                "Connect {name} again to verify the posting account."
            ));
        }
    }
    Ok(list)
}

/// A short-lived view of a comment on a confirmed publication. Provider IDs stay local.
#[derive(Debug, Clone)]
pub struct Incoming {
    pub id: String,
    pub parent: Option<String>,
    pub author: String,
    pub text: String,
    pub at: Option<String>,
    pub own: bool,
}

/// Leave counters absent when a provider or permission does not expose them.
#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Metrics {
    pub views: Option<u64>,
    pub impressions: Option<u64>,
    pub likes: Option<u64>,
    pub replies: Option<u64>,
    pub shares: Option<u64>,
}

/// Where a post's own files are on this computer.
#[derive(Debug, Default)]
pub struct Files {
    /// Its pictures in order, or its one video. As many as [`Draft::attached`] names.
    pub attached: Vec<PathBuf>,
    pub cover: Option<PathBuf>,
}

impl Files {
    /// All of them or none, so that a post never goes out without a part of it.
    pub fn of(draft: &Draft, find: impl Fn(&str) -> Option<PathBuf>) -> Result<Self> {
        let there = |file: &str| {
            find(file)
                .filter(|p| p.is_file())
                .context("A picture or video of this post is gone, so nothing went out.")
        };
        Ok(Self {
            attached: draft
                .attached()
                .map(|(f, _)| there(f))
                .collect::<Result<_>>()?,
            cover: draft.extra.cover.as_deref().map(there).transpose()?,
        })
    }

    /// Each picture with its description.
    fn described<'a>(&'a self, draft: &'a Draft) -> impl Iterator<Item = (&'a Path, &'a str)> {
        let paths = self.attached.iter().map(PathBuf::as_path);
        paths.zip(draft.attached().map(|(_, alt)| alt))
    }
}

/// How to post to one platform. Everything here may wait for the network: Davandi calls it from
/// a background thread.
///
/// An error from `post` means that nothing went out. When that isn't known, the error has to say
/// so, because the user decides from it whether to try again. [`crate::net::Reply::refused`]
/// already does. No error may hold any part of a login. A request that isn't marked with
/// [`crate::net::Ask::prepares`] counts as the one that makes it public.
pub trait Publisher: Sync {
    /// Tries what the user gave, and answers with a login only if the platform accepted it.
    fn connect(&self, net: &Net, given: &Given, now: DateTime<Utc>) -> Result<Connected>;

    /// The platform's own sign-in page, for one that works with a sign-in and not with a token.
    fn sign_in_url(
        &self,
        _client: &str,
        _redirect: &str,
        _state: &str,
        _challenge: &str,
    ) -> Result<String> {
        bail!("This platform is connected with a token.")
    }

    /// Whether the platform sends the user back to the bare address of this computer, and not to
    /// `/callback/` and its own id.
    fn comes_home(&self) -> bool {
        false
    }

    /// The client and secret of the user's own app that a login belongs to, for a platform that
    /// shows them only once. So the user can sign in again without them.
    fn own_app(&self, _login: &str) -> Option<(String, String)> {
        None
    }

    /// Called when `renew_at` has come. The new login is saved before anything else happens.
    fn renew(
        &self,
        _net: &Net,
        _login: &str,
        _account: &Account,
        _now: DateTime<Utc>,
    ) -> Result<Connected> {
        bail!("This login can't be renewed.")
    }

    fn post(&self, net: &Net, login: &str, draft: &Draft, files: &Files) -> Result<Sent>;

    /// `after` is the id of the post, or what the comment before this one answered with. Answers
    /// with what the next comment has to follow.
    fn comment(&self, net: &Net, login: &str, after: &str, text: &str) -> Result<String>;

    fn conversation(&self, _net: &Net, _login: &str, _post: &str) -> Result<Vec<Incoming>> {
        bail!("This platform does not provide a Davandi inbox.")
    }
    fn insights(&self, _net: &Net, _login: &str, _post: &str) -> Result<Metrics> {
        bail!("This platform does not provide Davandi insights.")
    }
    fn respond(
        &self,
        _net: &Net,
        _login: &str,
        _post: &str,
        _target: &str,
        _text: &str,
    ) -> Result<String> {
        bail!("This platform does not support replies here.")
    }
    fn like(&self, _net: &Net, _login: &str, _post: &str, _target: &str) -> Result<()> {
        bail!("This platform does not support likes here.")
    }

    /// Gives the access back, where the platform has a way for that.
    fn leave(&self, _net: &Net, _login: &str) -> Result<()> {
        Ok(())
    }
}

/// A token as it was pasted: one unbroken line of letters, digits and signs.
fn pasted<'a>(name: &str, given: &Given<'a>) -> Result<&'a str> {
    let Given::Token(token) = given else {
        bail!("{name} is connected with a token.");
    };
    let token = token.trim();
    if token.len() < 20 || token.len() > 4000 || !token.bytes().all(|b| b.is_ascii_graphic()) {
        bail!("That doesn't look like a whole {name} token. Copy it again with the copy button.");
    }
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn each_platform_stands_for_itself() {
        let ids: HashSet<_> = ALL.iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), ALL.len(), "two platforms share an id");
        for p in ALL {
            assert!(p.id.bytes().all(|b| b.is_ascii_lowercase()), "{}", p.id);
            assert!(!p.formats.is_empty(), "{} has no format", p.id);
            for f in p.formats {
                assert_eq!((f.platform, f.platform_name), (p.id, p.name));
                assert!(f.comments <= 3, "the editor has three");
            }
            assert_eq!(p.publisher.is_some(), !p.hosts.is_empty(), "{}", p.id);
        }
    }
}
