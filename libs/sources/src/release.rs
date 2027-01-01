//! The newest release of a public repo on GitHub, for telling the user about a new Davandi. It's
//! asked without the user's key, and the request names nothing but the program.

use crate::github::api_base;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::time::Duration;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

/// None while a repo has no release, or isn't public. GitHub leaves out drafts and pre-releases.
pub fn latest(repo: &str) -> Result<Option<String>> {
    // A debug build asks only a stand-in, so that no test depends on what is out today.
    if cfg!(debug_assertions) && std::env::var_os("DAVANDI_FAKE_GITHUB").is_none() {
        return Ok(None);
    }
    let agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent("davandi")
        .build()
        .new_agent();
    let mut res = agent
        .get(format!("{}/repos/{repo}/releases/latest", api_base()))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
        .context("couldn't reach GitHub")?;
    match res.status().as_u16() {
        200 => {}
        404 => return Ok(None),
        status => bail!("GitHub answered with error {status}"),
    }
    let release: Release = res
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_json()
        .context("GitHub's answer wasn't a release")?;
    Ok(Some(release.tag_name))
}
