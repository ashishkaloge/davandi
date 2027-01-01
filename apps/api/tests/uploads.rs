//! A video from the dashboard to a stand-in for YouTube, through the sign-in that can upload.
//! Nothing here can reach a real account.
//! Stand-in services and isolated credentials are available only in debug builds.
#![cfg(debug_assertions)]

mod common;
#[path = "../../../libs/posting/tests/platforms/stand_in.rs"]
#[allow(dead_code)]
mod stand_in;

use common::{Davandi, mcp};
use serde_json::{Value, json};
use stand_in::{Answer, Asked, StandIn};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration as Wait;

const CLIENT: &str = "1.apps.googleusercontent.com";
const VIDEOS: &str = "/www.googleapis.com/upload/youtube/v3/videos";
const FILM: &[u8] = b"\0\0\0\x18ftypisom a whole film";

fn google(a: &Asked, both: bool) -> Answer {
    if a.is("POST", "/oauth2.googleapis.com/token") {
        assert_eq!(a.field("client_id").as_deref(), Some(CLIENT));
        assert_eq!(a.field("client_secret").as_deref(), Some("SECRET-client"));
        let see = "https://www.googleapis.com/auth/youtube.readonly";
        let scope = match both {
            true => format!("{see} https://www.googleapis.com/auth/youtube.upload"),
            false => see.into(),
        };
        return Answer::json(
            200,
            json!({ "access_token": "SECRET-a", "refresh_token": "SECRET-r", "scope": scope }),
        );
    }
    assert_eq!(a.header("authorization"), Some("Bearer SECRET-a"));
    if a.is("GET", "/www.googleapis.com/youtube/v3/channels") {
        let mine = json!({ "id": "UC1", "snippet": { "title": "Asha builds" } });
        return Answer::json(200, json!({ "items": [mine] }));
    }
    if a.is("POST", VIDEOS) {
        assert_eq!(a.json()["status"]["privacyStatus"], "unlisted");
        return Answer::text(200, "").with(
            "location",
            "https://www.googleapis.com/upload/youtube/v3/videos?upload_id=1",
        );
    }
    assert!(a.is("PUT", VIDEOS), "{} {}", a.method, a.path);
    assert_eq!(a.body, FILM);
    let made = json!({ "id": "vid-1", "status": { "privacyStatus": "unlisted" } });
    Answer::json(200, made)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .proxy(None)
        .build()
        .new_agent()
}

#[test]
fn a_video_goes_up_through_a_sign_in_of_its_own() {
    let dir = common::sandbox();
    let both = Arc::new(AtomicBool::new(false));
    let ticked = Arc::clone(&both);
    let social = StandIn::start(move |a| google(a, ticked.load(Ordering::Relaxed)));
    let app = Davandi::start(&dir, &[("DAVANDI_FAKE_SOCIAL", &social.url)]);
    app.wait_for(|_| true);
    let ask = |body: Value| app.send("POST", "/api/accounts/youtube/sign-in", body);
    let state = |said: &Value| -> String {
        let url = said["url"].as_str().unwrap();
        let from = url.split("&state=").nth(1).unwrap();
        from.split('&').next().unwrap().into()
    };
    // Google knows only the bare address of this computer.
    let back = |query: &str| {
        let res = agent().get(format!("{}/?{query}", app.url)).call().unwrap();
        res.headers()["location"].to_str().unwrap().to_owned()
    };
    let accounts = || app.json("/api/posting")["accounts"].clone();

    // Without Google's file, and with the wrong one, there's nothing to sign in with.
    let (code, said) = ask(json!({}));
    assert_eq!(code, 400);
    assert!(said["error"].as_str().unwrap().contains("Choose the app"));
    assert_eq!(ask(json!({ "client": "x", "secret": "y" })).0, 400);

    // One box left unticked is said in words, and nothing is connected.
    let app_file = json!({ "client": CLIENT, "secret": "SECRET-client" });
    let (code, said) = ask(app_file.clone());
    assert_eq!(code, 200, "{said}");
    let to = back(&format!("state={}&code=1", state(&said)));
    assert_eq!(to, format!("{}/youtube?sign-in=refused", app.url));
    let why = app.json("/api/status")["post_sign_in_problem"].clone();
    assert!(why.as_str().unwrap().contains("tick both"), "{why}");
    let (_, said) = ask(app_file.clone());
    let to = back(&format!("state={}&error=access_denied", state(&said)));
    assert!(to.ends_with("/youtube?sign-in=declined"), "{to}");
    assert_eq!(accounts(), json!({}));

    // The real thing. Reading the channel's numbers stays apart from it.
    both.store(true, Ordering::Relaxed);
    let (_, said) = ask(app_file);
    let once = format!("state={}&code=1", state(&said));
    assert_eq!(back(&once), format!("{}/youtube?sign-in=done", app.url));
    assert_eq!(back(&once), "/youtube?problem=expired");
    let mine = accounts()["youtube"].clone();
    assert_eq!(mine["name"], "Asha builds");
    let status = app.json("/api/status");
    assert_eq!(status["youtube"]["connected"], false);
    assert!(dir.join("keys/post_youtube").exists() && !dir.join("keys/youtube").exists());

    // The file is needed only once.
    let (code, said) = ask(json!({ "account": mine["key"] }));
    assert_eq!(code, 200, "{said}");
    assert_eq!(
        back(&format!("state={}&code=1", state(&said))),
        format!("{}/youtube?sign-in=done", app.url)
    );
    assert_eq!(app.json("/api/status")["post_sign_in_problem"], json!(null));

    // Nobody can plan it without saying who may see it and whether it's made for children.
    let mut res = agent()
        .post(format!("{}/api/media", app.url))
        .header("x-davandi", "1")
        .send(FILM)
        .unwrap();
    let file: Value = res.body_mut().read_json().unwrap();
    let mut film = json!({ "platform": "youtube", "format": "video", "title": "A tour", "media": file["file"], "account": mine["key"] });
    let (code, p) = app.send("POST", "/api/posts", json!({ "versions": [film] }));
    assert_eq!(code, 200, "{p}");
    let v = p["versions"][0]["id"].as_i64().unwrap();
    let plan = |p: &Value| {
        let now = json!({ "revision": p["revision"], "account": mine["key"] });
        app.send("PUT", &format!("/api/versions/{v}/schedule"), now)
    };
    let (code, said) = plan(&p);
    assert_eq!(code, 400, "{said}");
    assert_eq!(
        said["error"],
        "Choose who can see the video. Say whether the video is made for children."
    );
    film["visibility"] = "unlisted".into();
    film["made_for_kids"] = false.into();
    let change = json!({ "versions": [film], "revision": p["revision"] });
    let (code, p) = app.send("PUT", &format!("/api/posts/{}", p["id"]), change);
    assert_eq!(code, 200, "{p}");
    assert_eq!(plan(&p).0, 200);
    for _ in 0..200 {
        std::thread::sleep(Wait::from_millis(100));
        if app.json("/api/posts")[0]["versions"][0]["status"] == "sent" {
            break;
        }
    }
    let sent = app.json("/api/posts")[0]["versions"][0].clone();
    assert_eq!(sent["status"], "sent", "{sent}");
    assert_eq!(sent["url"], "https://www.youtube.com/watch?v=vid-1");
    let puts = social.asked().iter().filter(|a| a.method == "PUT").count();
    assert_eq!(puts, 1);

    // No part of the sign-in shows anywhere.
    let shown = app.json("/api/posting").to_string() + &app.json("/api/status").to_string();
    let rules = mcp(&dir, &[("get_posting_rules", json!({}))])[1].to_string();
    let db = String::from_utf8_lossy(&std::fs::read(dir.join("davandi.db")).unwrap()).into_owned();
    for text in [shown, rules, db, app.log.lock().unwrap().clone()] {
        assert!(!text.contains("SECRET"), "{text}");
    }
    drop(app);
    std::fs::remove_dir_all(&dir).unwrap();
}
