//! LinkedIn, with a token that the user makes in LinkedIn's own token generator for their own
//! app. It lasts 60 days, and LinkedIn renews tokens only for partners, so then a new one is due.

use super::{Account, Connected, Files, Given, Incoming, Metrics, Platform, Publisher, pasted};
use crate::Sent;
use crate::formats::{Format, Media, POST};
use crate::net::{Ask, Net, Reply, encode};
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Duration, Utc};
use davandi_history::db::Draft;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

pub const PLATFORM: Platform = Platform {
    id: "linkedin",
    name: "LinkedIn",
    formats: &[Format {
        platform: "linkedin",
        platform_name: "LinkedIn",
        text: 3_000,
        comments: 3,
        comment: 1_250,
        media: Media::Picture,
        pictures: 4,
        ..POST
    }],
    hosts: &["api.linkedin.com", "www.linkedin.com"],
    publisher: Some(&LinkedIn),
};

/// LinkedIn dates its interface and retires each version after about a year.
const VERSION: &str = "202611";
const LASTS_DAYS: i64 = 60;

struct LinkedIn;

#[derive(Serialize, Deserialize)]
struct Login {
    token: String,
    /// Older logins stored a member URN in 'person'. An organization is a separate author.
    #[serde(alias = "person")]
    actor: String,
}

impl Publisher for LinkedIn {
    fn connect(&self, net: &Net, given: &Given, now: DateTime<Utc>) -> Result<Connected> {
        if let Given::Page {
            token,
            organization,
        } = given
        {
            return connect_page(net, token, organization, now);
        }
        let token = pasted("LinkedIn", given)?;
        let me = net
            .get("https://api.linkedin.com/v2/userinfo")
            .bearer(token)
            .send()?;
        if me.status == 403 {
            bail!(
                "This token can't tell whose account it is. Make a new one with openid, profile and w_member_social ticked."
            );
        }
        let id = me.text("sub").ok_or_else(|| no(&me))?;
        Ok(Connected {
            login: serde_json::to_string(&Login {
                token: token.into(),
                actor: format!("urn:li:person:{id}"),
            })?,
            account: Account {
                key: id,
                name: me.text("name").unwrap_or_else(|| "your account".into()),
                ends_at: Some(now + Duration::days(LASTS_DAYS)),
                renew_at: None,
                renew_idle: false,
            },
        })
    }

    fn post(&self, net: &Net, login: &str, d: &Draft, files: &Files) -> Result<Sent> {
        let login: Login = serde_json::from_str(login)?;
        let mut body = json!({
            "author": login.actor,
            "commentary": plain(&d.text),
            "visibility": "PUBLIC",
            "distribution": {
                "feedDistribution": "MAIN_FEED",
                "targetEntities": [],
                "thirdPartyDistributionChannels": [],
            },
            "lifecycleState": "PUBLISHED",
            "isReshareDisabledByAuthor": false,
        });
        let mut images = Vec::new();
        for (file, alt) in files.described(d) {
            let mut image = json!({ "id": upload(net, &login, file)? });
            if !alt.is_empty() {
                image["altText"] = alt.into();
            }
            images.push(image);
        }
        match images.len() {
            0 => {}
            1 => body["content"] = json!({ "media": images[0] }),
            _ => body["content"] = json!({ "multiImage": { "images": images } }),
        }
        let made = signed(net.post("https://api.linkedin.com/rest/posts"), &login)
            .json(body)
            .send()?;
        if !made.ok() {
            return Err(no(&made));
        }
        let id = made
            .restli_id
            .context("LinkedIn took the post but didn't say which one it is. Look there.")?;
        Ok(Sent {
            url: Some(format!("https://www.linkedin.com/feed/update/{id}/")),
            id,
            note: None,
        })
    }

    /// Keep the original member endpoint for tokens with Share on LinkedIn only.
    fn comment(&self, net: &Net, login: &str, post: &str, text: &str) -> Result<String> {
        let login: Login = serde_json::from_str(login)?;
        let at = encode(post);
        let request = if login.is_page() {
            signed(net.post(&comments(post)), &login)
        } else {
            net.post(&format!(
                "https://api.linkedin.com/v2/socialActions/{at}/comments"
            ))
            .bearer(&login.token)
            .header("x-restli-protocol-version", "2.0.0")
        };
        let made = request
            .json(json!({ "actor": login.actor, "object": post, "message": { "text": text } }))
            .send()?;
        check(
            &made,
            "LinkedIn doesn't let this token comment. Add the comment there yourself.",
        )?;
        Ok(post.into())
    }

    fn conversation(&self, net: &Net, login: &str, post: &str) -> Result<Vec<Incoming>> {
        let login: Login = serde_json::from_str(login)?;
        let mut rows = read_comments(net, &login, post, None)?;
        // Nested replies are separate resources. Bound the work for busy posts.
        let roots: Vec<_> = rows
            .iter()
            .filter(|c| c.parent.is_none())
            .take(5)
            .map(|c| c.id.clone())
            .collect();
        for root in roots {
            for child in read_comments(net, &login, &root, Some(&root))? {
                if !rows.iter().any(|c| c.id == child.id) {
                    rows.push(child);
                }
            }
        }
        Ok(rows)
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
        ensure!(
            target.starts_with("urn:li:comment:"),
            "Select a LinkedIn comment."
        );
        let made = signed(net.post(&comments(target)), &login)
            .json(json!({"actor":login.actor,"object":post,"message":{"text":text},"parentComment":target}))
            .send()?;
        check(
            &made,
            "LinkedIn requires write access to comments for this account.",
        )?;
        made.text("commentUrn").or(made.restli_id).or_else(||made.body["id"].as_str().map(str::to_owned))
            .context("LinkedIn accepted the reply without a receipt. Check LinkedIn before taking any further action.")
    }

    fn like(&self, net: &Net, login: &str, _post: &str, target: &str) -> Result<()> {
        let login: Login = serde_json::from_str(login)?;
        ensure!(
            target.starts_with("urn:li:comment:"),
            "Select a LinkedIn comment."
        );
        let made = signed(net.post("https://api.linkedin.com/rest/reactions"), &login)
            .query("actor", &login.actor)
            .json(json!({"root":target, "reactionType":"LIKE"}))
            .send()?;
        check(
            &made,
            "LinkedIn requires permission to react as this account.",
        )
    }

    fn insights(&self, net: &Net, login: &str, post: &str) -> Result<Metrics> {
        let login: Login = serde_json::from_str(login)?;
        ensure!(
            post.starts_with("urn:li:share:") || post.starts_with("urn:li:ugcPost:"),
            "LinkedIn needs a share or post reference."
        );
        if login.is_page() {
            page_insights(net, &login, post)
        } else {
            member_insights(net, &login, post)
        }
    }
}

impl Login {
    fn is_page(&self) -> bool {
        self.actor.starts_with("urn:li:organization:")
    }
}

const REST: &str = "https://api.linkedin.com/rest";

fn connect_page(
    net: &Net,
    token: &str,
    organization: &str,
    now: DateTime<Utc>,
) -> Result<Connected> {
    let id = organization.trim();
    ensure!(
        id.parse::<u64>()
            .is_ok_and(|n| n > 0 && n.to_string() == id),
        "Enter the numeric LinkedIn Page ID."
    );
    let given = Given::Token(token);
    let actor = format!("urn:li:organization:{id}");
    let login = Login {
        token: pasted("LinkedIn", &given)?.into(),
        actor: actor.clone(),
    };
    // roleAssignee without a person parameter is always the token holder.
    let access = signed(
        net.get(&format!(
            "{REST}/organizationAcls?q=roleAssignee&role=ADMINISTRATOR&state=APPROVED&count=100"
        )),
        &login,
    )
    .send()?;
    check(
        &access,
        "LinkedIn needs rw_organization_admin access to verify this Page.",
    )?;
    let admin = elements(&access)?.iter().any(|r| {
        r["role"] == "ADMINISTRATOR"
            && r["state"] == "APPROVED"
            && r.get("organization")
                .or_else(|| r.get("organizationTarget"))
                .and_then(Value::as_str)
                == Some(&actor)
    });
    ensure!(
        admin,
        "LinkedIn didn't confirm you as an administrator of this Page. Check its ID and your access."
    );
    let page = signed(net.get(&format!("{REST}/organizations/{id}")), &login).send()?;
    check(&page, "LinkedIn didn't allow access to this Page.")?;
    ensure!(
        page.body["id"]
            .as_u64()
            .is_some_and(|n| n.to_string() == id)
            || page.body["id"] == id,
        "LinkedIn returned a different Page."
    );
    let name = page
        .text("localizedName")
        .context("LinkedIn didn't return the name of this Page.")?;
    Ok(Connected {
        login: serde_json::to_string(&login)?,
        account: Account {
            key: actor,
            name: format!("{name} · Page"),
            ends_at: Some(now + Duration::days(LASTS_DAYS)),
            renew_at: None,
            renew_idle: false,
        },
    })
}

fn check(reply: &Reply, denied: &str) -> Result<()> {
    ensure!(reply.status != 403, "{denied}");
    if !reply.ok() {
        return Err(no(reply));
    }
    Ok(())
}

fn elements(reply: &Reply) -> Result<&[Value]> {
    reply.body["elements"]
        .as_array()
        .map(Vec::as_slice)
        .context("LinkedIn didn't return a list.")
}

fn comments(target: &str) -> String {
    format!("{REST}/socialActions/{}/comments", encode(target))
}

fn read_comments(
    net: &Net,
    login: &Login,
    target: &str,
    parent: Option<&str>,
) -> Result<Vec<Incoming>> {
    let page = signed(net.get(&comments(target)), login)
        .query("count", "25")
        .send()?;
    check(
        &page,
        "LinkedIn requires approval to read comments for this account.",
    )?;
    elements(&page)?
        .iter()
        .map(|row| {
            let actor = row["actor"]
                .as_str()
                .context("LinkedIn didn't identify the author of a comment.")?;
            let own = actor == login.actor;
            let name = if own {
                "You"
            } else if actor.starts_with("urn:li:organization:") {
                "LinkedIn Page"
            } else {
                "LinkedIn member"
            };
            Ok(Incoming {
                id: row["commentUrn"]
                    .as_str()
                    .filter(|id| id.starts_with("urn:li:comment:"))
                    .context("LinkedIn didn't identify a comment.")?
                    .into(),
                parent: row["parentComment"].as_str().or(parent).map(str::to_owned),
                author: name.into(),
                text: row["message"]["text"].as_str().unwrap_or("").into(),
                at: row["created"]["time"]
                    .as_i64()
                    .and_then(DateTime::from_timestamp_millis)
                    .map(|t| t.to_rfc3339()),
                own,
            })
        })
        .collect()
}

fn page_insights(net: &Net, login: &Login, post: &str) -> Result<Metrics> {
    let field = if post.starts_with("urn:li:share:") {
        "share"
    } else {
        "ugcPost"
    };
    let url = format!(
        "{REST}/organizationalEntityShareStatistics?q=organizationalEntity&organizationalEntity={}&{field}s=List({})",
        encode(&login.actor),
        encode(post)
    );
    let data = signed(net.get(&url), login).send()?;
    check(
        &data,
        "LinkedIn requires rw_organization_admin for Page analytics.",
    )?;
    let rows = elements(&data)?;
    // LinkedIn omits a requested post with no impressions or actions.
    if rows.is_empty() {
        return Ok(Metrics {
            impressions: Some(0),
            likes: Some(0),
            shares: Some(0),
            replies: Some(0),
            ..Default::default()
        });
    }
    let row = rows
        .iter()
        .find(|r| r[field] == post && r["organizationalEntity"] == login.actor)
        .context("LinkedIn didn't return statistics for this Page and post.")?;
    let counts = &row["totalShareStatistics"];
    Ok(Metrics {
        impressions: counts["impressionCount"].as_u64(),
        likes: counts["likeCount"].as_u64(),
        replies: counts["commentCount"].as_u64(),
        shares: counts["shareCount"].as_u64(),
        ..Default::default()
    })
}

fn member_insights(net: &Net, login: &Login, post: &str) -> Result<Metrics> {
    let field = if post.starts_with("urn:li:share:") {
        "share"
    } else {
        "ugc"
    };
    let url = format!(
        "{REST}/memberCreatorPostAnalytics?q=entity&entity=({field}:{})&aggregation=TOTAL",
        encode(post)
    );
    let count = |kind: &str| -> Result<Option<u64>> {
        let data = signed(net.get(&url), login)
            .query("queryType", kind)
            .send()?;
        check(
            &data,
            "LinkedIn requires r_member_postAnalytics for personal post statistics.",
        )?;
        Ok(elements(&data)?
            .iter()
            .find(|r| r["targetEntity"][field] == post || r["targetEntity"] == post)
            .and_then(|r| r["count"].as_u64()))
    };
    Ok(Metrics {
        impressions: count("IMPRESSION")?,
        likes: count("REACTION")?,
        replies: count("COMMENT")?,
        shares: count("RESHARE")?,
        ..Default::default()
    })
}

fn signed<'a>(ask: Ask<'a>, login: &Login) -> Ask<'a> {
    ask.bearer(&login.token)
        .header("linkedin-version", VERSION)
        .header("x-restli-protocol-version", "2.0.0")
}

fn upload(net: &Net, login: &Login, file: &Path) -> Result<String> {
    let place = signed(
        net.post("https://api.linkedin.com/rest/images?action=initializeUpload"),
        login,
    )
    .json(json!({ "initializeUploadRequest": { "owner": login.actor } }))
    .prepares()
    .send()?;
    let (url, image) = (
        &place.body["value"]["uploadUrl"],
        &place.body["value"]["image"],
    );
    let (true, Some(url), Some(image)) = (place.ok(), url.as_str(), image.as_str()) else {
        return Err(no(&place));
    };
    let put = net.put(url).bearer(&login.token).file(file);
    let put = put.prepares().send()?;
    if !put.ok() {
        return Err(no(&put).context("A picture didn't arrive"));
    }
    Ok(image.into())
}

fn no(reply: &Reply) -> anyhow::Error {
    if reply.status == 426 || reply.body["code"] == "NONEXISTENT_VERSION" {
        return anyhow::anyhow!(
            "LinkedIn retired the way this version of Davandi posts. Update Davandi."
        );
    }
    if reply.status == 403 {
        return anyhow::anyhow!(
            "Check your LinkedIn app permissions and reconnect with w_organization_social for a Page or w_member_social for a profile."
        );
    }
    reply.refused(None)
}

/// LinkedIn reads some signs as its own markup and can cut the post off at them, so they are
/// marked as plain. A # that starts a word stays, because that makes a hashtag.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut before = ' ';
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let tag = c == '#'
            && !before.is_alphanumeric()
            && chars.peek().is_some_and(|n| n.is_alphanumeric());
        if "|{}@[]()<>#\\*_~".contains(c) && !tag {
            out.push('\\');
        }
        out.push(c);
        before = c;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn marks_linkedins_own_signs_as_plain() {
        assert_eq!(
            plain("Davandi (v1) is #free, C# too: a_b @me \\"),
            r"Davandi \(v1\) is #free, C\# too: a\_b \@me \\"
        );
    }
}
