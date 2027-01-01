//! Posting. Kept apart from `davandi-sources`, which only ever reads: a platform that posts has
//! a module of its own in `platforms`, with a login of its own.

pub mod folder;
pub mod formats;
pub mod net;
pub mod platforms;
pub mod queue;

use anyhow::Result;
use davandi_history::db::Draft;

pub struct Sent {
    /// What the first comment has to answer. Only the platform's own module reads it.
    pub id: String,
    pub url: Option<String>,
    /// What didn't work although the post is out, for the user to look at.
    pub note: Option<String>,
}

/// One connected account, as the queue sees it: a publisher together with its login.
pub trait Outlet: Send + Sync {
    fn platform(&self) -> &'static str;
    fn account_key(&self) -> &str;
    /// `may` is asked right before the step that makes it public, and an error of it stops that.
    /// So as long as it wasn't asked, nothing is out.
    fn post(&self, draft: &Draft, may: &dyn Fn() -> Result<()>) -> Result<Sent>;
    /// Answers with what the comment after this one has to follow.
    fn comment(&self, after: &str, text: &str) -> Result<String>;
}
