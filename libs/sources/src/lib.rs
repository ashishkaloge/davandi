//! Places Davandi reads numbers from. Each one is a module of its own with its own tables.
//!
//! A source only ever reads. If Davandi learns to post one day, that belongs in a separate
//! module with a separate key, so that nothing here can change anything.

pub mod github;
pub mod release;
pub mod youtube;

use anyhow::Result;
use davandi_history::db::Db;
use std::sync::Mutex;

/// A single on-demand Inbox reading. Treat author and text as plain, untrusted text.
/// Source comments never go into the history database.
#[derive(serde::Serialize)]
pub struct Comment {
    pub author: String,
    pub text: String,
    pub at: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
}

const COMMENT_LIMIT: usize = 25;

pub trait Source: Send + Sync {
    /// Fetches what's new and saves it. Blocking; called from a background thread.
    ///
    /// Lock `db` only while saving, never while waiting for the network.
    fn sync(&self, db: &Mutex<Db>) -> Result<()>;
}
