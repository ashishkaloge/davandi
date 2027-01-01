use super::{Answer, Asked, Case, Rig, now};
use chrono::Duration;
use davandi_history::db::{Draft, Extra};
use davandi_posting::net::SignedOut;
use davandi_posting::platforms::{self, Given};
use serde_json::{Value, json};
use std::cell::Cell;

const TOKEN: &str = "/oauth2.googleapis.com/token";
const CHANNELS: &str = "/www.googleapis.com/youtube/v3/channels";
const VIDEOS: &str = "/www.googleapis.com/upload/youtube/v3/videos";
const COVERS: &str = "/www.googleapis.com/upload/youtube/v3/thumbnails/set";
const CLIENT: &str = "1-a.apps.googleusercontent.com";
const SEE: &str = "https://www.googleapis.com/auth/youtube.readonly";
const UPLOAD: &str = "https://www.googleapis.com/auth/youtube.upload";

pub fn case() -> Case {
    Case {
        id: "youtube",
        given: Given::SignIn {
            client: CLIENT,
            secret: "SECRET-CLIENT",
            code: "SECRET-CODE",
            verifier: "SECRET-VERIFIER",
            redirect: "http://127.0.0.1:4747",
        },
        answer,
        // The file itself. The other PUT only asks how far it came.
        publishes: |a| a.is("PUT", VIDEOS) && a.header("content-range").is_none(),
        words: |a| {
            let words = &a.json()["snippet"]["description"];
            words.as_str().map(Into::into)
        },
        name: "Asha builds",
        url: "https://www.youtube.com/watch?v=vid-1",
        draft: Draft {
            format: "video".into(),
            title: "  A tour ".into(),
            media: Some("tour.mp4".into()),
            extra: Extra {
                visibility: "unlisted".into(),
                made_for_kids: Some(false),
                ..Default::default()
            },
            ..super::text_post("youtube")
        },
    }
}

fn signed_in(scope: &str) -> Value {
    json!({ "access_token": "SECRET-access", "refresh_token": "SECRET-refresh", "scope": scope, "expires_in": 3599 })
}

fn video(visibility: &str) -> Answer {
    let body = json!({ "id": "vid-1", "status": { "privacyStatus": visibility } });
    Answer::json(200, body)
}

fn answer(a: &Asked) -> Answer {
    if a.is("POST", TOKEN) {
        assert_eq!(a.field("client_id").unwrap(), CLIENT);
        assert_eq!(a.field("client_secret").unwrap(), "SECRET-CLIENT");
        if a.field("grant_type").unwrap() == "refresh_token" {
            assert_eq!(a.field("refresh_token").unwrap(), "SECRET-refresh");
            return Answer::json(200, json!({ "access_token": "SECRET-access" }));
        }
        assert_eq!(a.field("code").unwrap(), "SECRET-CODE");
        assert_eq!(a.field("code_verifier").unwrap(), "SECRET-VERIFIER");
        assert_eq!(a.field("redirect_uri").unwrap(), "http://127.0.0.1:4747");
        return Answer::json(200, signed_in(&format!("{SEE} {UPLOAD}")));
    }
    if a.is("POST", "/oauth2.googleapis.com/revoke") {
        assert_eq!(a.field("token").unwrap(), "SECRET-refresh");
        return Answer::json(200, json!({}));
    }
    assert_eq!(a.header("authorization"), Some("Bearer SECRET-access"));
    if a.is("GET", CHANNELS) {
        assert_eq!(a.field("mine").unwrap(), "true");
        let mine = json!({ "id": "UC-asha", "snippet": { "title": "Asha builds" } });
        return Answer::json(200, json!({ "items": [mine] }));
    }
    if a.is("POST", VIDEOS) {
        assert_eq!(a.field("uploadType").unwrap(), "resumable");
        assert_eq!(a.field("part").unwrap(), "snippet,status");
        assert_eq!(a.header("x-upload-content-type"), Some("video/mp4"));
        assert_eq!(a.header("x-upload-content-length"), Some("31"));
        let body = a.json();
        assert_eq!(body["snippet"]["title"], "A tour");
        let status = json!({ "privacyStatus": "unlisted", "selfDeclaredMadeForKids": false });
        assert_eq!(body["status"], status);
        let to = "https://www.googleapis.com/upload/youtube/v3/videos?uploadType=resumable&upload_id=SECRET-place";
        return Answer::text(200, "").with("location", to);
    }
    if a.is("PUT", VIDEOS) {
        assert_eq!(a.field("upload_id").unwrap(), "SECRET-place");
        assert_eq!(a.header("content-type"), Some("video/mp4"));
        assert_eq!(a.body, b"This plays the part of tour.mp4");
        return video("unlisted");
    }
    if a.is("POST", COVERS) {
        assert_eq!(a.field("videoId").unwrap(), "vid-1");
        assert_eq!(a.header("content-type"), Some("image/png"));
        assert_eq!(a.body, b"This plays the part of cover.png");
        return Answer::json(200, json!({}));
    }
    panic!("YouTube has no {} {}", a.method, a.path);
}

#[test]
fn asks_only_to_upload_and_to_see_the_channel() {
    let p = platforms::find("youtube").unwrap().publisher.unwrap();
    let url = |client: &str| p.sign_in_url(client, "http://127.0.0.1:4747", "st", "ch");
    let page = url(CLIENT).unwrap();
    assert!(page.starts_with("https://accounts.google.com/o/oauth2/v2/auth?client_id=1-a."));
    let both = "&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.upload%20https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.readonly&";
    assert!(page.contains(both), "{page}");
    assert!(page.contains("&redirect_uri=http%3A%2F%2F127.0.0.1%3A4747&"));
    let said = url("a-client-of-x").unwrap_err().to_string();
    assert!(said.contains("client_secret"), "{said}");
}

/// Asking again never sends the file again.
#[test]
fn a_broken_upload_is_looked_up_and_never_repeated() {
    let ends = [
        (video("unlisted"), ""),
        (Answer::text(308, ""), "nothing is on YouTube"),
        (Answer::HangUp, "before you try again"),
        (Answer::text(404, ""), "before you try again"),
    ];
    for (end, said) in ends {
        for broken in [Answer::HangUp, Answer::text(503, ""), Answer::text(308, "")] {
            let end = end.clone();
            let rig = Rig::new(case(), move |a| {
                if !a.is("PUT", VIDEOS) {
                    return answer(a);
                }
                let Some(range) = a.header("content-range") else {
                    return broken.clone();
                };
                assert_eq!(range, "bytes */31");
                assert_eq!(a.header("content-length"), Some("0"));
                assert!(a.body.is_empty());
                end.clone()
            });
            let login = rig.connect().unwrap().login;
            match rig.post(&login) {
                Ok(sent) => assert_eq!((&*sent.id, said), ("vid-1", "")),
                Err(e) => {
                    let e = e.to_string();
                    assert!(!said.is_empty() && e.contains(said), "{said}: {e}");
                }
            }
            assert_eq!(rig.public(), 1);
        }
    }
}

#[test]
fn a_video_that_is_out_says_what_is_missing() {
    let with_cover = || {
        let mut case = case();
        case.draft.extra.cover = Some("cover.png".into());
        case
    };
    let rig = Rig::new(with_cover(), answer);
    let sent = rig.post(&rig.connect().unwrap().login).unwrap();
    assert_eq!(sent.note, None);
    assert_eq!(rig.server.asked().pop().unwrap().method, "POST");

    for refused in [Answer::text(403, "SECRET"), Answer::HangUp] {
        let rig = Rig::new(with_cover(), move |a| match a {
            a if a.is("PUT", VIDEOS) => video("private"),
            a if a.is("POST", COVERS) => refused.clone(),
            a => answer(a),
        });
        let sent = rig.post(&rig.connect().unwrap().login).unwrap();
        assert_eq!(sent.url.as_deref(), Some(rig.case.url));
        let note = sent.note.unwrap();
        assert!(note.contains("made the video private, not unlisted"));
        assert!(note.contains("without its thumbnail") && !note.contains("SECRET"));
    }
}

/// It ends after an hour, and a large video takes longer than that on a slow line.
#[test]
fn a_long_upload_outlives_the_access_it_began_with() {
    let mut case = case();
    case.draft.extra.cover = Some("cover.png".into());
    let given = Cell::new(0);
    let rig = Rig::new(case, move |a| {
        if a.field("grant_type").as_deref() == Some("refresh_token") {
            let new = given.replace(given.get() + 1) > 0;
            let access = if new { "SECRET-new" } else { "SECRET-access" };
            return Answer::json(200, json!({ "access_token": access }));
        }
        let new = a.header("authorization") == Some("Bearer SECRET-new");
        let asks = a.header("content-range").is_some();
        match (a.is("PUT", VIDEOS), a.is("POST", COVERS)) {
            (true, _) if !asks => Answer::HangUp,
            (true, _) if new => video("unlisted"),
            (_, true) if new => Answer::json(200, json!({})),
            (true, _) | (_, true) => Answer::text(401, ""),
            _ => answer(a),
        }
    });
    let sent = rig.post(&rig.connect().unwrap().login).unwrap();
    assert_eq!((&*sent.id, sent.note), ("vid-1", None));
    assert_eq!(rig.public(), 1);
}

#[test]
fn says_what_to_do_about_what_google_refuses() {
    let reason = |r: &str| json!({ "error": { "errors": [{ "reason": r }], "message": "No." } });
    let says = |path: &'static str, status: u16, body: Value| {
        let rig = Rig::new(case(), move |a| {
            let first = a.field("grant_type").is_none_or(|g| g != "refresh_token");
            match a.path.starts_with(path) && first {
                true => Answer::json(status, body.clone()),
                false => answer(a),
            }
        });
        rig.connect().err().unwrap().to_string()
    };
    assert!(says(TOKEN, 200, signed_in(SEE)).contains("tick both"));
    assert!(says(TOKEN, 400, json!({ "error": "invalid_grant" })).contains("start it again"));
    assert!(says(TOKEN, 401, json!({ "error": "invalid_client" })).contains("Make a new app"));
    let none = "no YouTube channel";
    assert!(says(CHANNELS, 200, json!({})).contains(none));
    assert!(says(CHANNELS, 401, reason("youtubeSignupRequired")).contains(none));
    assert!(says(CHANNELS, 403, reason("accessNotConfigured")).contains("API is off"));

    let rig = Rig::new(case(), move |a| match a.is("POST", VIDEOS) {
        true => Answer::json(400, reason("uploadLimitExceeded")),
        false => answer(a),
    });
    let said = rig.post(&rig.connect().unwrap().login).err().unwrap();
    assert!(said.to_string().contains("Nothing went out"), "{said}");
    assert_eq!(rig.public(), 0);
}

#[test]
fn a_sign_in_lasts_unless_google_says_when_it_ends() {
    let rig = Rig::new(case(), answer);
    let c = rig.connect().unwrap();
    assert_eq!((c.account.ends_at, c.account.renew_at), (None, None));
    let app = (CLIENT.to_string(), "SECRET-CLIENT".to_string());
    assert_eq!(rig.publisher().own_app(&c.login), Some(app));
    rig.publisher().leave(&rig.net(), &c.login).unwrap();

    let rig = Rig::new(case(), |a| match a.field("grant_type").as_deref() {
        Some("authorization_code") => {
            let mut testing = signed_in(&format!("{SEE} {UPLOAD}"));
            testing["refresh_token_expires_in"] = 604_799.into();
            Answer::json(200, testing)
        }
        Some(_) => Answer::json(400, json!({ "error": "invalid_grant" })),
        None => answer(a),
    });
    let c = rig.connect().unwrap();
    assert_eq!(c.account.ends_at, Some(now() + Duration::seconds(604_799)));
    assert!(rig.post(&c.login).err().unwrap().is::<SignedOut>());
}
