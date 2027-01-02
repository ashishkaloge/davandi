//! From an agent's draft to a post that is out, through the real program and a stand-in for the
//! platform. Nothing here can reach a real account.
//! Stand-in services and isolated credentials are available only in debug builds.
#![cfg(debug_assertions)]

mod common;
#[path = "../../../libs/posting/tests/platforms/stand_in.rs"]
#[allow(dead_code)]
mod stand_in;

use chrono::{Duration, SecondsFormat, Utc};
use common::{Davandi, data, mcp};
use serde_json::{Value, json};
use stand_in::{Answer, Asked, StandIn};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration as Wait;

fn soon(seconds: i64) -> String {
    (Utc::now() + Duration::seconds(seconds)).to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn only(app: &Davandi, post: i64) -> Value {
    let all = app.json("/api/posts");
    let post = all.as_array().unwrap().iter().find(|p| p["id"] == post);
    post.unwrap()["versions"][0].clone()
}

fn wait_for(app: &Davandi, post: i64, status: &str) -> Value {
    for _ in 0..300 {
        let v = only(app, post);
        if v["status"] == status {
            return v;
        }
        std::thread::sleep(Wait::from_millis(100));
    }
    panic!("never became {status}: {}", only(app, post));
}

const LINKEDIN: &str = "AQX-SECRET-abcdefghijklmnop";

fn linkedin(a: &Asked) -> Answer {
    if a.header("authorization") != Some(&format!("Bearer {LINKEDIN}")) {
        return Answer::json(401, json!({}));
    }
    match a.path.as_str() {
        "/api.linkedin.com/v2/userinfo" => {
            Answer::json(200, json!({ "sub": "abc", "name": "Asha Rao" }))
        }
        "/api.linkedin.com/rest/posts" => {
            Answer::text(201, "").with("x-restli-id", "urn:li:share:7")
        }
        p if p.ends_with("/comments") => Answer::json(201, json!({})),
        _ => Answer::json(404, json!({})),
    }
}

fn start(dir: &std::path::Path, social: &StandIn) -> Davandi {
    let app = Davandi::start(dir, &[("DAVANDI_FAKE_SOCIAL", &social.url)]);
    app.wait_for(|_| true);
    app
}

/// Every file in the posts folder, as its path and what it says.
fn files(dir: &std::path::Path) -> Vec<(String, Value)> {
    let root = dir.join("posts");
    let mut dirs = vec![root.clone()];
    let mut out = Vec::new();
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|e| e == "json") {
                let text = std::fs::read_to_string(&p).unwrap();
                let name = p.strip_prefix(&root).unwrap().display().to_string();
                out.push((name, serde_json::from_str(&text).unwrap()));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[test]
fn agents_write_the_user_says_yes_davandi_sends() {
    let dir = common::sandbox();
    let social = StandIn::start(linkedin);
    let app = start(&dir, &social);
    let token = json!({ "token": LINKEDIN });
    assert_eq!(app.send("PUT", "/api/accounts/linkedin", token).0, 200);
    let call = |tool: &str, with: Value| mcp(&dir, &[(tool, with)])[1].clone();
    let ask = |tool: &str, with: Value| data(&call(tool, with))["data"].clone();
    let words = || -> Vec<Value> {
        let said = social.asked();
        let posts = said.iter().filter(|a| a.method == "POST");
        posts
            .map(|a| match a.json() {
                b if b["commentary"].is_string() => b["commentary"].clone(),
                b => b["message"]["text"].clone(),
            })
            .collect()
    };

    // The rules are in the connection itself.
    let rules = ask("get_posting_rules", json!({}));
    assert!(rules["rules"].as_array().unwrap().len() > 5);
    assert_eq!(rules["daily_limit_for_agents"], 5);
    // A limit changes over the real connection, and back.
    for daily in [8, 5] {
        let yes = json!({ "daily_limit": daily, "user_approval": "Yes, do it" });
        let said = ask("change_posting_settings", yes);
        assert_eq!(said["daily_limit_for_agents"], daily);
    }
    assert_eq!(rules["davandi_is_running"], true);
    assert!(
        rules["how_the_user_approves"]
            .as_str()
            .unwrap()
            .contains("Either is enough")
    );

    // Claude writes, with a time that is soon over if nobody says yes.
    let written = json!({ "posts": [{ "versions": [
        { "platform": "linkedin", "format": "post", "text": "Hello from Claude", "comments": ["The link", "", "Thanks"], "at": soon(4000) },
        { "platform": "youtube", "format": "short", "title": "No video yet", "visibility": "private", "made_for_kids": false, "at": soon(4000) },
    ] }, { "versions": [{ "platform": "linkedin", "format": "poem", "text": "x" }] }] });
    let saved = ask("save_posts", written);
    let one = &saved["posts"][0];
    let (post, v) = (one["post_id"].as_i64().unwrap(), &one["versions"]);
    assert_eq!(v[0]["status"], "waiting");
    assert_eq!(v[1]["status"], "draft");
    assert_eq!(app.json("/api/status")["waiting"], 1);
    assert_eq!(v[1]["still_needs"][0], "Add a video.");
    assert_eq!(v[1]["not_planned"], "Add a video.");
    let choices = (&v[1]["visibility"], &v[1]["made_for_kids"]);
    assert_eq!(choices, (&json!("private"), &json!(false)));
    assert!(
        saved["posts"][1]["not_saved"]
            .as_str()
            .unwrap()
            .contains("poem")
    );
    let linkedin = v[0]["version_id"].as_i64().unwrap();
    let on_disk = files(&dir);
    assert_eq!(on_disk.len(), 2);
    assert!(
        on_disk[0].0.starts_with("linkedin/2") && on_disk[0].0.ends_with("-hello-from-claude.json")
    );
    assert_eq!(on_disk[1].0, "youtube/drafts/hello-from-claude.json");

    // Without the user's words nothing moves. With them it goes out, and the place is kept.
    let go = |revision: &Value, yes: Value| {
        let mut with = json!({ "posts": [{ "post_id": post, "version_id": linkedin, "revision": revision, "at": "now" }] });
        if yes.is_string() {
            with["user_approval"] = yes;
        }
        ask("schedule_posts", with)
    };
    let r = go(&one["revision"], Value::Null);
    assert_eq!(r["posts"][0]["versions"][0]["status"], "waiting");
    let seen = r["posts"][0]["revision"].clone();
    assert!(
        r["tell_the_user"][0]
            .as_str()
            .unwrap()
            .contains("1 waiting")
    );
    let r = go(&json!(1), json!("yes"));
    assert!(
        r["posts"][0]["not_scheduled"]
            .as_str()
            .unwrap()
            .contains("changed meanwhile"),
        "a yes to an older text: {r}"
    );
    std::thread::sleep(Wait::from_secs(6));
    assert!(words().is_empty());
    let r = go(&seen, json!("yes, post it"));
    assert_eq!(r["posts"][0]["versions"][0]["approved_in"], "Claude");
    let sent = wait_for(&app, post, "sent");
    assert_eq!(sent["approved_in"], "Claude");
    assert_eq!(sent["approved_words"], "yes, post it");
    assert_eq!(
        sent["url"],
        "https://www.linkedin.com/feed/update/urn:li:share:7/"
    );
    assert_eq!(words(), ["Hello from Claude", "The link", "Thanks"]);
    let (_, file) = files(&dir)
        .into_iter()
        .find(|(name, _)| name.starts_with("linkedin/2"))
        .unwrap();
    assert_eq!(file["status"]["link"], sent["url"]);
    assert_eq!(file["status"]["approved_in"], "Claude");
    assert_eq!(file["status"]["approved_words"], "yes, post it");
    // What is out can't be changed or sent again by anyone.
    let revision = app.json("/api/posts")[0]["revision"].clone();
    let again = json!({ "posts": [{ "post_id": post, "version_id": linkedin, "revision": revision, "at": "now" }], "user_approval": "yes" });
    assert!(ask("schedule_posts", again)["posts"][0]["not_scheduled"].is_string());

    // A month in one call, approved with one press in Davandi.
    let month: Vec<_> = (1..=30)
        .map(|d| json!({ "versions": [{ "platform": "linkedin", "format": "post", "text": format!("Day {d}"), "at": soon(d * 86_400) }] }))
        .collect();
    let saved = ask("save_posts", json!({ "posts": month }));
    let month = saved["posts"].as_array().unwrap();
    assert!(
        month
            .iter()
            .all(|p| p["versions"][0]["status"] == "waiting")
    );
    let key = app.json("/api/posting")["accounts"]["linkedin"]["key"].clone();
    let seen: Vec<_> = month
        .iter()
        .map(|p| json!({ "version": p["versions"][0]["version_id"], "revision": p["revision"], "account": key }))
        .collect();
    let (code, all) = app.send("POST", "/api/approve", json!(seen));
    assert_eq!(code, 200, "{all}");
    let planned = |place: &str| {
        let all = app.json("/api/posts");
        let all = all
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["versions"][0].clone());
        all.filter(|v| v["status"] == "scheduled" && v["approved_in"] == place)
            .count()
    };
    assert_eq!(planned("Davandi"), 30);
    // And a month approved in the chat, in one call as well.
    let plan: Vec<_> = app
        .json("/api/posts")
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["versions"][0]["status"] == "scheduled")
        .map(|p| json!({ "post_id": p["id"], "revision": p["revision"] }))
        .collect();
    let r = ask(
        "schedule_posts",
        json!({ "posts": plan, "user_approval": "all good, go" }),
    );
    assert!(
        r["tell_the_user"][0]
            .as_str()
            .unwrap()
            .contains("30 approved")
    );
    assert_eq!(planned("Claude"), 30);

    // Whoever changes a file that was approved takes the yes back.
    let (name, mut file) = files(&dir)
        .into_iter()
        .find(|(_, f)| f["text"] == "Day 7")
        .unwrap();
    file["text"] = json!("Day seven");
    file["status"]["approved_in"] = json!("Davandi");
    std::fs::write(dir.join("posts").join(name), file.to_string()).unwrap();
    let id = month[6]["post_id"].as_i64().unwrap();
    let v = wait_for(&app, id, "waiting");
    assert_eq!(
        (&v["text"], &v["approved_in"]),
        (&json!("Day seven"), &Value::Null)
    );

    // A platform that isn't connected never reads as posted.
    let threads =
        json!({ "versions": [{ "platform": "threads", "format": "post", "text": "Hi" }] });
    let (_, p) = app.send("POST", "/api/posts", threads);
    let v = p["versions"][0]["id"].as_i64().unwrap();
    let path = format!("/api/versions/{v}/schedule");
    let plan = json!({ "at": soon(2), "revision": p["revision"], "account": "not-connected" });
    assert_eq!(app.send("PUT", &path, plan).0, 400);
    assert_eq!(only(&app, p["id"].as_i64().unwrap())["status"], "draft");

    // The user can keep every yes to Davandi itself. That holds for agents at once.
    let only_here = json!({ "only_here": true, "daily_limit": null });
    let (_, rules) = app.send("PUT", "/api/posting", only_here);
    assert_eq!(
        (&rules["only_here"], &rules["daily_limit"]),
        (&json!(true), &Value::Null)
    );
    assert_eq!(planned("Claude"), 0);
    let rules = ask("get_posting_rules", json!({}));
    assert!(
        rules["how_the_user_approves"]
            .as_str()
            .unwrap()
            .contains("isn't enough")
    );
    drop(app);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn pictures_and_videos_are_checked_kept_and_played_in_pieces() {
    let dir = common::sandbox();
    let app = Davandi::start(&dir, &[]);
    app.wait_for(|_| true);
    let agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .new_agent();
    let add = |bytes: &[u8]| {
        let mut r = agent
            .post(format!("{}/api/media", app.url))
            .header("x-davandi", "1")
            .send(bytes)
            .unwrap();
        let text = r.body_mut().read_to_string().unwrap();
        (
            r.status().as_u16(),
            serde_json::from_str::<Value>(&text).unwrap(),
        )
    };
    assert_eq!(add(b"<svg onload=alert(1)></svg>").0, 400);
    assert_eq!(add(b"").0, 400);
    // Refused at its first bytes or at its last, the reason always arrives.
    let mut huge = vec![0; 9 << 20];
    let (code, why) = add(&huge);
    assert_eq!(
        (code, &why["error"]),
        (
            400,
            &json!("Use a JPEG or PNG picture, or an MP4 or MOV video.")
        )
    );
    huge[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
    let (code, why) = add(&huge);
    assert_eq!(
        (code, &why["error"]),
        (400, &json!("That picture is over 8 MB."))
    );
    assert_eq!(
        std::fs::read_dir(dir.join("media")).unwrap().count(),
        0,
        "nothing is left of a refused file"
    );

    let mut video = b"\0\0\0\x18ftypmp42".to_vec();
    video.resize(100, 7);
    let (code, kept) = add(&video);
    assert_eq!(code, 200, "{kept}");
    let file = kept["file"].as_str().unwrap();
    let mut piece = agent
        .get(format!("{}/api/media/{file}", app.url))
        .header("range", "bytes=90-")
        .call()
        .unwrap();
    assert_eq!(piece.status(), 206);
    assert_eq!(piece.headers()["content-range"], "bytes 90-99/100");
    assert_eq!(piece.headers()["content-type"], "video/mp4");
    assert_eq!(piece.body_mut().read_to_vec().unwrap(), [7; 10]);
    assert_eq!(
        app.try_get("/api/media/..%2Fdavandi.db", None).unwrap().0,
        404
    );

    let with = |media: &str| json!({ "versions": [{ "platform": "youtube", "format": "short", "media": media }] });
    assert_eq!(app.send("POST", "/api/posts", with(file)).0, 200);
    assert_eq!(app.send("POST", "/api/posts", with("gone.mp4")).0, 400);
    drop(app);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Its post stays in the folder until someone changes it, and Davandi looks every few seconds.
#[test]
fn a_file_that_its_platform_refuses_is_copied_only_once() {
    use std::os::unix::fs::MetadataExt;
    let dir = common::sandbox();
    for folder in ["posts/media", "posts/bluesky/drafts"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    let mut picture = b"\xff\xd8\xff".to_vec();
    picture.resize(2_000_001, 0);
    let place = dir.join("posts/media/print.jpg");
    std::fs::write(&place, picture).unwrap();
    let file = std::fs::File::options().write(true).open(place).unwrap();
    let hour = Wait::from_secs(3600);
    file.set_modified(std::time::SystemTime::now() - hour)
        .unwrap();
    let post = json!({ "text": "A print", "media": "print.jpg" }).to_string();
    std::fs::write(dir.join("posts/bluesky/drafts/print.json"), post).unwrap();
    let app = Davandi::start(&dir, &[]);
    app.wait_for(|_| true);
    let look = || {
        let rules = json!({ "only_here": false, "daily_limit": 5 });
        let (_, said) = app.send("PUT", "/api/posting", rules);
        let problem = said["files"]["problems"][0]["problem"].as_str().unwrap();
        assert!(problem.contains("Bluesky takes 2 MB"), "{problem}");
        let mut stored = std::fs::read_dir(dir.join("media")).unwrap();
        stored.next().unwrap().unwrap().metadata().unwrap().ino()
    };
    assert_eq!(look(), look());
    drop(app);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn accounts_are_tried_first_kept_apart_and_never_shown() {
    let dir = common::sandbox();
    let ended = std::sync::Arc::new(AtomicBool::new(false));
    let over = std::sync::Arc::clone(&ended);
    let social = StandIn::start(move |a| match a.path.as_str() {
        "/api.x.com/2/oauth2/token" => {
            let good = a.field("code").as_deref() == Some("SECRET-code")
                && a.field("code_verifier").is_some_and(|v| v.len() == 43);
            let login = json!({ "access_token": "SECRET-x", "refresh_token": "SECRET-r", "expires_in": 7200 });
            Answer::json(if good { 200 } else { 400 }, login)
        }
        // An app without credits can still be connected.
        p if p.starts_with("/api.x.com/") => Answer::json(402, json!({})),
        _ if over.load(Ordering::Relaxed) => Answer::json(401, json!({})),
        _ => linkedin(a),
    });
    let app = start(&dir, &social);
    let accounts = || app.json("/api/posting")["accounts"].clone();
    let put = |id: &str, token: &str| {
        app.send(
            "PUT",
            &format!("/api/accounts/{id}"),
            json!({ "token": token }),
        )
    };

    // Nothing is saved unless the platform took it.
    let (code, said) = put("linkedin", "AQX-wrong-abcdefghijklmnop");
    assert_eq!(code, 400);
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("doesn't accept this token")
    );
    assert_eq!(put("linkedin", "x").0, 400);
    assert_eq!(put("github", LINKEDIN).0, 400);
    assert_eq!(put("..%2Fgithub", LINKEDIN).0, 400);
    assert_eq!(accounts(), json!({}));
    assert_eq!(put("linkedin", &format!(" {LINKEDIN}\n")).0, 200);
    assert_eq!(accounts()["linkedin"]["name"], "Asha Rao");

    // X sends the user back with a code. Only for the sign-in that was started here, and once.
    let client = json!({ "client": "dGhpcy1pcy1hLWNsaWVudA" });
    let ask = |c: Value| app.send("POST", "/api/accounts/x/sign-in", c);
    assert_eq!(ask(json!({ "client": "no" })).0, 400);
    let (code, to) = ask(client);
    assert_eq!(code, 200, "{to}");
    let to = to["url"].as_str().unwrap();
    assert!(to.starts_with("https://x.com/i/oauth2/authorize?"));
    assert!(to.contains("127.0.0.1%3A") && to.contains("%2Fcallback%2Fx&"));
    let state = to
        .split("&state=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap();
    let back = |state: &str| {
        let agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .proxy(None)
            .build()
            .new_agent();
        let url = format!("{}/callback/x?state={state}&code=SECRET-code", app.url);
        let to = agent.get(url).call().unwrap();
        to.headers()["location"].to_str().unwrap().to_owned()
    };
    assert_eq!(back("guess"), "/x?sign-in=expired");
    assert_eq!(back(state), format!("{}/x?sign-in=done", app.url));
    assert_eq!(back(state), "/x?sign-in=expired");
    assert_eq!(accounts()["x"]["name"], "your account");

    // Each login has a place of its own, and shows nowhere else.
    let keys = std::fs::read_dir(dir.join("keys")).unwrap();
    let mut keys: Vec<_> = keys
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    keys.sort();
    assert_eq!(keys, ["post_linkedin", "post_x"]);
    let shown = app.json("/api/posting").to_string() + &app.json("/api/status").to_string();
    let rules = mcp(&dir, &[("get_posting_rules", json!({}))])[1].to_string();
    let db = String::from_utf8_lossy(&std::fs::read(dir.join("davandi.db")).unwrap()).into_owned();
    for text in [shown, rules, db, app.log.lock().unwrap().clone()] {
        assert!(!text.contains("SECRET"), "{text}");
    }

    // A login that has ended is said once, and nothing more goes there.
    ended.store(true, Ordering::Relaxed);
    let hello =
        json!({ "versions": [{ "platform": "linkedin", "format": "post", "text": "Hello" }] });
    let (_, p) = app.send("POST", "/api/posts", hello);
    let v = p["versions"][0]["id"].as_i64().unwrap();
    let path = format!("/api/versions/{v}/schedule");
    let plan = json!({ "at": soon(2), "revision": p["revision"], "account": accounts()["linkedin"]["key"] });
    assert_eq!(app.send("PUT", &path, plan).0, 200);
    let failed = wait_for(&app, p["id"].as_i64().unwrap(), "failed");
    assert!(
        failed["problem"]
            .as_str()
            .unwrap()
            .contains("Connect it again")
    );
    assert!(accounts()["linkedin"]["problem"].is_string());
    assert_eq!(app.json("/api/posting")["connected"], json!([]));

    // X has no credits, which even its revoking can't change. The login goes all the same.
    for id in ["linkedin", "x"] {
        let gone = app.send("DELETE", &format!("/api/accounts/{id}"), Value::Null);
        assert_eq!(gone.0, 200, "{}", gone.1);
    }
    assert_eq!(accounts(), json!({}));
    assert_eq!(std::fs::read_dir(dir.join("keys")).unwrap().count(), 0);
    drop(app);
    std::fs::remove_dir_all(&dir).unwrap();
}
