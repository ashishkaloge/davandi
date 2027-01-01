//! Videos on YouTube, through a small Google app of the user's own. The sign-in that reads the
//! channel's numbers is a different one. It can't upload, and this module never sees it.
//!
//! - The sign-in lasts until it is taken back. Each upload asks for a fresh access token.
//! - The file goes up in one piece, and the video exists once the last byte has arrived.
//! - There are no comments, because they need a permission that can also delete videos.
//!
//! <https://developers.google.com/youtube/v3/guides/using_resumable_upload_protocol> and
//! <https://developers.google.com/identity/protocols/oauth2/native-app>

use super::{Account, Connected, Files, Given, Platform, Publisher};
use crate::Sent;
use crate::formats::{Count, Format, Media, POST, content_type};
use crate::net::{Held, Net, Reply, SignedOut, encode};
use anyhow::{Context, Result, anyhow, bail, ensure};
use chrono::{DateTime, Duration, Utc};
use davandi_history::db::Draft;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;

const VIDEO: Format = Format {
    platform: "youtube",
    platform_name: "YouTube",
    format: "video",
    name: "Video",
    count: Count::Bytes,
    title: Some(100),
    text: 5_000,
    needs_text: false,
    media: Media::NeedsVideo,
    audience: true,
    cover: true,
    check: |d| {
        let angles = [&d.title, &d.text].iter().any(|t| t.contains(['<', '>']));
        angles.then_some("Take < and > out: YouTube allows neither in a title or a description.")
    },
    ..POST
};

pub const PLATFORM: Platform = Platform {
    id: "youtube",
    name: "YouTube",
    formats: &[
        VIDEO,
        // The same upload. YouTube tells a Short by its shape and length, and takes a cover for
        // one only after working through it.
        Format {
            format: "short",
            name: "Short",
            cover: false,
            ..VIDEO
        },
    ],
    // Google's upload address is on the first or the last one.
    hosts: &[
        "www.googleapis.com",
        "oauth2.googleapis.com",
        "youtube.googleapis.com",
    ],
    publisher: Some(&YouTube),
};

/// To upload, and to see which channel it is. Neither can change or delete a video.
const SCOPES: [&str; 2] = [
    "https://www.googleapis.com/auth/youtube.upload",
    "https://www.googleapis.com/auth/youtube.readonly",
];
const NO_CHANNEL: &str = "There is no YouTube channel on this Google account. Your Google app works only for the account that made it, so make a new one with the account that has the channel.";
const API_OFF: &str =
    "The YouTube Data API is off in your Google project. Turn it on there and try again.";

#[derive(Serialize, Deserialize)]
struct Login {
    client: String,
    secret: String,
    refresh: String,
}

struct YouTube;

impl Publisher for YouTube {
    /// The only form of address that Google documents for an app on a computer.
    fn comes_home(&self) -> bool {
        true
    }

    fn own_app(&self, login: &str) -> Option<(String, String)> {
        let login: Login = serde_json::from_str(login).ok()?;
        Some((login.client, login.secret))
    }

    fn sign_in_url(
        &self,
        client: &str,
        redirect: &str,
        state: &str,
        challenge: &str,
    ) -> Result<String> {
        ensure!(
            client.ends_with(".apps.googleusercontent.com"),
            "That isn't the file for a Google desktop app. Its name starts with client_secret."
        );
        let q = [
            ("client_id", client),
            ("redirect_uri", redirect),
            ("response_type", "code"),
            ("scope", &SCOPES.join(" ")),
            ("state", state),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ]
        .map(|(k, v)| format!("{k}={}", encode(v)));
        let page = "https://accounts.google.com/o/oauth2/v2/auth";
        Ok(format!("{page}?{}", q.join("&")))
    }

    fn connect(&self, net: &Net, given: &Given, now: DateTime<Utc>) -> Result<Connected> {
        let Given::SignIn {
            client,
            secret,
            code,
            verifier,
            redirect,
        } = given
        else {
            bail!("YouTube is connected with a sign-in.");
        };
        let fields = vec![
            ("grant_type", "authorization_code"),
            ("code", *code),
            ("code_verifier", *verifier),
            ("redirect_uri", *redirect),
        ];
        let r = token(net, client, secret, fields).map_err(|e| match e.is::<SignedOut>() {
            true => anyhow!("Google didn't accept the sign-in. Please start it again."),
            false => e,
        })?;
        let access = access(&r)?;
        let allowed = r.text("scope").unwrap_or_default();
        let allowed: Vec<_> = allowed.split(' ').collect();
        ensure!(
            SCOPES.iter().all(|s| allowed.contains(s)),
            "Davandi needs both boxes ticked on Google's page. Please try again and tick both."
        );
        let refresh = r
            .text("refresh_token")
            .context("Google didn't send a lasting sign-in. Please try again.")?;
        let mine = net
            .get("https://www.googleapis.com/youtube/v3/channels")
            .query("part", "snippet")
            .query("mine", "true")
            .bearer(&access)
            .send()?;
        if !mine.ok() {
            return Err(no(&mine));
        }
        let channel = &mine.body["items"][0];
        let id = channel["id"].as_str().context(NO_CHANNEL)?;
        let name = channel["snippet"]["title"].as_str().context(NO_CHANNEL)?;
        // Only an app that is still in testing has a sign-in that ends.
        let lasts = r.body["refresh_token_expires_in"].as_i64();
        Ok(Connected {
            account: Account {
                key: id.into(),
                name: name.into(),
                ends_at: lasts.map(|s| now + Duration::seconds(s)),
                renew_at: None,
                renew_idle: false,
            },
            login: serde_json::to_string(&Login {
                client: client.to_string(),
                secret: secret.to_string(),
                refresh,
            })?,
        })
    }

    fn post(&self, net: &Net, login: &str, d: &Draft, files: &Files) -> Result<Sent> {
        let login: Login = serde_json::from_str(login)?;
        let video = files.attached.first().context("Add a video.")?;
        let size = video
            .metadata()
            .context("The video isn't there any more.")?
            .len()
            .to_string();
        let kids = d.extra.made_for_kids;
        let kids = kids.context("Say whether the video is made for children.")?;
        let access = entry(net, &login)?;
        let wanted = &*d.extra.visibility;
        let started = net
            .post("https://www.googleapis.com/upload/youtube/v3/videos")
            .query("uploadType", "resumable")
            .query("part", "snippet,status")
            .bearer(&access)
            .header("x-upload-content-length", &*size)
            .header(
                "x-upload-content-type",
                content_type(&video.to_string_lossy()),
            )
            .json(json!({
                "snippet": { "title": d.title.trim(), "description": d.text },
                "status": {
                    // Left out, it would mean public.
                    "privacyStatus": wanted,
                    "selfDeclaredMadeForKids": kids,
                },
            }))
            .prepares()
            .send()?;
        let to = started.location.as_deref().filter(|_| started.ok());
        let to = to.ok_or_else(|| no(&started))?;
        // The one step that makes something public.
        let made = match net.put(to).bearer(&access).typed_file(video).send() {
            Ok(r) if r.status < 500 && r.status != 308 => r,
            Err(e) if e.is::<Held>() => return Err(e),
            _ => arrived(net, &login, to, &size)?,
        };
        if !made.ok() {
            return Err(no(&made));
        }
        let id = made
            .text("id")
            .context("YouTube took the video but didn't say which one it is. Look there.")?;
        let mut notes = Vec::new();
        let got = made.body["status"]["privacyStatus"].as_str();
        if let Some(got) = got.filter(|got| *got != wanted) {
            notes.push(format!(
                "YouTube made the video {got}, not {wanted}. You can change that in YouTube Studio."
            ));
        }
        if let Some(cover) = &files.cover {
            notes.extend(put_cover(net, &login, &id, cover));
        }
        Ok(Sent {
            url: Some(format!("https://www.youtube.com/watch?v={id}")),
            id,
            note: (!notes.is_empty()).then(|| notes.join(" ")),
        })
    }

    fn comment(&self, _: &Net, _: &str, _: &str, _: &str) -> Result<String> {
        bail!("Davandi can't add comments on YouTube.")
    }

    fn leave(&self, net: &Net, login: &str) -> Result<()> {
        let login: Login = serde_json::from_str(login)?;
        let r = net
            .post("https://oauth2.googleapis.com/revoke")
            .form(vec![("token", &login.refresh)])
            .send()?;
        // 400 means that it was already gone.
        ensure!(
            r.ok() || r.status == 400,
            "Google didn't take the access back."
        );
        Ok(())
    }
}

fn token<'a>(
    net: &Net,
    client: &'a str,
    secret: &'a str,
    mut fields: Vec<(&'a str, &'a str)>,
) -> Result<Reply> {
    fields.extend([("client_id", client), ("client_secret", secret)]);
    let r = net
        .post("https://oauth2.googleapis.com/token")
        .form(fields)
        .prepares()
        .send()?;
    match r.body["error"].as_str() {
        _ if r.ok() => Ok(r),
        Some("invalid_grant") => Err(r.signed_out()),
        Some("invalid_client" | "unauthorized_client" | "deleted_client") => {
            bail!("Google doesn't know your app any more. Make a new app and choose its file.")
        }
        said => Err(r.refused(said)),
    }
}

fn access(r: &Reply) -> Result<String> {
    r.text("access_token").ok_or_else(|| r.refused(None))
}

/// The access for the next step. It ends after an hour, and an upload can take longer.
fn entry(net: &Net, login: &Login) -> Result<String> {
    let fields = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", &*login.refresh),
    ];
    access(&token(net, &login.client, &login.secret, fields)?)
}

/// Whether the video is there, after a connection that broke off or an error of YouTube's own.
/// It only asks, so it can ask again.
fn arrived(net: &Net, login: &Login, to: &str, size: &str) -> Result<Reply> {
    for wait in [5, 15, 40, 60] {
        net.pause(wait);
        let Ok(access) = entry(net, login) else {
            continue;
        };
        let state = net
            .put(to)
            .bearer(&access)
            .header("content-range", format!("bytes */{size}"))
            .empty()
            .send();
        match state {
            Ok(r) if r.ok() => return Ok(r),
            Ok(r) if r.status == 308 => {
                bail!("The upload broke off part-way, so nothing is on YouTube. Try again.")
            }
            _ => {}
        }
    }
    bail!(
        "The connection broke off during the upload. Look on YouTube whether the video is there before you try again."
    )
}

/// The video is already out, so this only answers with what to say when it doesn't work.
fn put_cover(net: &Net, login: &Login, video: &str, cover: &Path) -> Option<String> {
    let r = entry(net, login).and_then(|access| {
        net.post("https://www.googleapis.com/upload/youtube/v3/thumbnails/set")
            .query("videoId", video)
            .query("uploadType", "media")
            .bearer(&access)
            .typed_file(cover)
            .send()
    });
    let why = match r {
        Ok(r) if r.ok() => return None,
        Ok(r) if r.status == 403 => " YouTube may want to check your phone number first.",
        _ => "",
    };
    Some(format!(
        "The video is out, but without its thumbnail. You can add it in YouTube Studio.{why}"
    ))
}

/// YouTube names its reason. What the user can do something about is said in plain words.
fn no(r: &Reply) -> anyhow::Error {
    let e = &r.body["error"];
    let said = e.to_string();
    let plain = [
        ("youtubeSignupRequired", NO_CHANNEL),
        (
            "authenticatedUserAccountSuspended",
            "YouTube has suspended this account. Look in YouTube Studio.",
        ),
        ("accessNotConfigured", API_OFF),
        ("SERVICE_DISABLED", API_OFF),
        (
            "uploadLimitExceeded",
            "This channel has reached YouTube's own limit for a day. Nothing went out. Try again tomorrow.",
        ),
        (
            "quotaExceeded",
            "Your Google app has used up its uploads for today. Nothing went out. Try again tomorrow.",
        ),
    ];
    match plain.iter().find(|(reason, _)| said.contains(reason)) {
        Some((_, what)) => anyhow!(*what),
        None => r.refused(e["message"].as_str()),
    }
}
