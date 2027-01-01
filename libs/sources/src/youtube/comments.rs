use super::{List, YouTube, encode};
use crate::{COMMENT_LIMIT, Comment};
use anyhow::{Result, ensure};
use serde::Deserialize;

#[derive(Deserialize)]
struct Item<T> {
    id: String,
    snippet: T,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    channel_id: String,
    video_id: String,
    top_level_comment: Item<VideoComment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VideoComment {
    author_display_name: String,
    text_display: String,
    published_at: String,
}

impl YouTube {
    /// One page of published top-level comments. Replies and moderation stay on YouTube.
    pub fn comments(&self, channel: &str, video: &str) -> Result<Vec<Comment>> {
        #[derive(Deserialize)]
        struct Id {
            id: String,
        }
        let access = self
            .access()
            .map_err(|_| anyhow::anyhow!("Check your YouTube sign-in."))?;
        // After a fresh sign-in the previous channel's report may still be on screen.
        let mine: List<Id> = self.data(&access, "channels", &[("part", "id"), ("mine", "true")])?;
        ensure!(
            mine.items.iter().any(|c| c.id == channel),
            "YouTube channel changed. Refresh first."
        );
        let page: List<Item<Thread>> = self.data(
            &access,
            "commentThreads",
            &[
                ("part", "snippet"),
                ("videoId", video),
                ("order", "time"),
                ("textFormat", "plainText"),
                ("maxResults", &COMMENT_LIMIT.to_string()),
            ],
        )?;
        page.items
            .into_iter()
            .take(COMMENT_LIMIT)
            .map(|item| {
                let thread = item.snippet;
                ensure!(
                    thread.channel_id == channel && thread.video_id == video,
                    "YouTube returned a comment outside this video."
                );
                let top = thread.top_level_comment;
                Ok(Comment {
                    author: top.snippet.author_display_name,
                    text: top.snippet.text_display,
                    at: top.snippet.published_at,
                    url: format!(
                        "https://www.youtube.com/watch?v={}&lc={}",
                        encode(video),
                        encode(&top.id)
                    ),
                    context: None,
                })
            })
            .collect()
    }
}
