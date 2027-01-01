use super::{ApiUser, GitHub, Repo};
use crate::{COMMENT_LIMIT, Comment};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;

#[derive(Deserialize)]
struct IssueComment {
    id: u64,
    html_url: String,
    user: Option<ApiUser>,
    body: String,
    created_at: String,
}

impl GitHub {
    /// One page of issue and PR conversation comments. Inline code reviews
    /// belong to a different endpoint and are outside this Inbox.
    pub fn comments(&self, repo: &Repo, owner: &str) -> Result<Vec<Comment>> {
        let name = &repo.name;
        let valid = |part: &str| {
            !matches!(part, "" | "." | "..")
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        };
        ensure!(
            repo.visible
                && name.split_once('/').is_some_and(|(login, repo)| {
                    valid(login) && valid(repo) && login.eq_ignore_ascii_case(owner)
                }),
            "Choose a visible repository owned by this GitHub account."
        );
        let account = self
            .account()
            .map_err(|_| anyhow::anyhow!("Check your GitHub connection."))?;
        ensure!(
            account.login.eq_ignore_ascii_case(owner),
            "GitHub account changed. Refresh first."
        );
        let path = format!(
            "/repos/{name}/issues/comments?sort=created&direction=desc&per_page={COMMENT_LIMIT}"
        );
        let page: Vec<IssueComment> = self.get(&path).map_err(|_| {
            anyhow::anyhow!(
                "Could not read comments. Check GitHub access to this repository and its issues."
            )
        })?;
        page.into_iter()
            .take(COMMENT_LIMIT)
            .map(|item| item.show(name))
            .collect()
    }
}

impl IssueComment {
    fn show(self, repo: &str) -> Result<Comment> {
        // Do not pass arbitrary provider links through to the dashboard.
        let root = format!("https://github.com/{repo}/");
        let (kind, number) = self
            .html_url
            .strip_prefix(&root)
            .and_then(|s| s.strip_suffix(&format!("#issuecomment-{}", self.id)))
            .and_then(|s| s.split_once('/'))
            .context("GitHub returned a comment outside this repository.")?;
        let label = match kind {
            "issues" => "Issue",
            "pull" => "PR",
            _ => bail!("GitHub returned an unknown conversation."),
        };
        let number = number
            .parse::<u64>()
            .context("Invalid GitHub issue number.")?;
        Ok(Comment {
            author: self.user.map_or_else(|| "Deleted user".into(), |u| u.login),
            text: self.body,
            at: self.created_at,
            url: format!("{root}{kind}/{number}#issuecomment-{}", self.id),
            context: Some(format!("{label} #{number}")),
        })
    }
}
