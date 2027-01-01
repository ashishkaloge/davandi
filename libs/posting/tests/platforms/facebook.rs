use super::{Answer, Asked, Case, Rig};
use davandi_posting::net::SignedOut;
use davandi_posting::platforms::{Connected, Given};
use davandi_posting::{Sent, formats};
use serde_json::{Value, json};

const USER: &str = "EAAB-SECRET-USER-abcdefghijkl";
const PAGE: &str = "EAAB-SECRET-71-abcdefghijkl";
const POSTS: &str = "pages_manage_posts pages_read_engagement";
const LINK: &str = "https://www.facebook.com/asha/posts/pfbid1";
const UPLOAD: &str = "/rupload.facebook.com/video-upload/v27.0/900";
/// Facebook answers with these fields only if it is asked for them.
const COVERED: &str = "id,name,tasks,access_token";
/// How the looks at a reel ask, before its finish and after it.
const BEFORE: &str = "?fields=status&";
const AFTER: &str = "?fields=status,permalink_url&";

pub fn case() -> Case {
    Case {
        id: "facebook",
        given: Given::Token(USER),
        answer,
        publishes: |a| {
            let what = a.field("upload_phase").unwrap_or(a.path.clone());
            what == "finish" || what.ends_with("/feed") || what.ends_with("/comments")
        },
        words: |a| a.field("message").or(a.field("description")),
        name: "Asha",
        url: LINK,
        draft: super::text_post("facebook"),
    }
}

fn page(id: &str, name: &str) -> Value {
    let token = format!("EAAB-SECRET-{id}-abcdefghijkl");
    json!({ "id": id, "name": name, "tasks": ["CREATE_CONTENT"], "access_token": token })
}

fn about(scopes: &str, ends: u32) -> Value {
    let scopes: Vec<_> = scopes.split(' ').collect();
    json!({ "data": { "scopes": scopes, "expires_at": ends } })
}

fn refusal(code: i32, detail: u32) -> Answer {
    let e = json!({ "message": "No.", "code": code, "error_subcode": detail });
    Answer::json(400, json!({ "error": e }))
}

/// A part of the form that carries a picture.
fn part(a: &Asked, name: &str) -> Option<String> {
    let body = String::from_utf8_lossy(&a.body);
    let (_, rest) = body.split_once(&format!("name=\"{name}\""))?;
    let value = rest.split("\r\n\r\n").nth(1)?;
    Some(value.split("\r\n--").next()?.into())
}

fn answer(a: &Asked) -> Answer {
    // The first look after the finish comes too early.
    thread_local!(static LOOKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
    let path = a.path.split('?').next().unwrap();
    let path = path.trim_start_matches("/graph.facebook.com/v27.0/");
    let holds = |token: &str| a.everything().contains(token);
    assert_eq!(holds(USER), ["me/accounts", "debug_token"].contains(&path));
    assert_eq!(holds(PAGE), path != "me/accounts");
    assert!(a.method == "GET" || !a.path.contains("SECRET"));
    let has = |name: &str, value: &str| a.field(name).as_deref() == Some(value);
    let body = match (&*a.method, path) {
        ("GET", "me/accounts") if has("fields", COVERED) => json!({ "data": [page("71", "Asha")] }),
        ("GET", "debug_token") if has("input_token", PAGE) => about(POSTS, 0),
        ("POST", "71/feed") => json!({ "id": "71_5" }),
        ("GET", "71_5") if has("fields", "permalink_url") => json!({ "permalink_url": LINK }),
        ("POST", "71_5/comments") => json!({ "id": "5_6" }),
        ("POST", "71/photos") => {
            assert_eq!(part(a, "published").unwrap(), "false");
            // Its number says what arrived, so that a mix-up shows in the post.
            let file = part(a, "source").unwrap();
            let alt = part(a, "alt_text_custom").unwrap_or("untold".into());
            json!({ "id": format!("{} {alt}", file.rsplit(' ').next().unwrap()) })
        }
        ("POST", "71/video_reels") if has("upload_phase", "start") => {
            json!({ "video_id": "900", "upload_url": format!("https:/{UPLOAD}") })
        }
        ("POST", UPLOAD) => {
            assert_eq!(a.header("authorization").unwrap(), format!("OAuth {PAGE}"));
            assert_eq!(a.header("offset"), Some("0"));
            assert_eq!(a.header("file_size"), Some("31"));
            assert_eq!(a.body, b"This plays the part of clip.mp4");
            json!({ "success": true })
        }
        ("POST", "71/video_reels") if has("video_state", "PUBLISHED") => {
            json!({ "success": has("video_id", "900") })
        }
        ("GET", "900") if a.path.contains(BEFORE) || a.path.contains(AFTER) => {
            let early = a.path.contains(BEFORE) || LOOKS.replace(1) == 0;
            let phase = json!({ "status": if early { "in_progress" } else { "complete" } });
            json!({ "status": { "video_status": "processing", "publishing_phase": phase } })
        }
        _ => panic!("Facebook has no {} {}", a.method, a.path),
    };
    Answer::json(200, body)
}

/// Facebook as always, but with this answer to every request that holds `at`.
fn but(case: Case, at: &'static str, other: Answer) -> Rig {
    Rig::new(case, move |a| match a.everything().contains(at) {
        true => other.clone(),
        false => answer(a),
    })
}

/// Connects and posts what the editor lets through.
fn post(rig: &Rig) -> anyhow::Result<Sent> {
    let d = &rig.case.draft;
    let problems = formats::find("facebook", &d.format).unwrap().problems(d);
    assert!(problems.is_empty(), "{problems:?}");
    rig.post(&rig.connect()?.login)
}

fn connect(typed: &'static str, pages: Value, about: Value) -> Result<Connected, String> {
    let given = Given::Page {
        token: USER,
        organization: typed,
    };
    let case = Case { given, ..case() };
    let rig = Rig::new(case, move |a| match a.path.contains("/me/") {
        true => Answer::json(200, json!({ "data": pages })),
        false => Answer::json(200, about.clone()),
    });
    rig.connect().map_err(|e| e.to_string())
}

#[test]
fn connects_the_one_page_that_was_meant_and_forgets_the_users_token() {
    let pages = || json!([page("71", "Asha"), page("72", "Café"), page("73", "Asha")]);
    for (typed, id) in [("  CAFÉ ", "72"), (" 73 ", "73")] {
        let c = connect(typed, pages(), about(POSTS, 0)).ok().unwrap();
        assert_eq!((&*c.account.key, c.account.ends_at), (id, None));
        assert!(c.login.contains(&format!("SECRET-{id}-")) && !c.login.contains(USER));
    }
    let refused = |typed, pages| connect(typed, pages, about(POSTS, 0)).err().unwrap();
    // Two share a name, so only their numbers tell them apart.
    for typed in ["", " ", "Asha", "Caf", "7"] {
        let said = refused(typed, pages());
        assert!(said.ends_with("Asha (71), Café (72), Asha (73)."), "{said}");
    }
    let long = "नमस्ते".repeat(20);
    for (name, more) in [("Asha", " and 4 more."), (&long, " and 13 more.")] {
        let many: Vec<_> = (10..24).map(|n| page(&n.to_string(), name)).collect();
        let said = refused("", many.into());
        assert!(said.len() < 400 && said.ends_with(more), "{said}");
    }
}

#[test]
fn says_what_a_token_lacks_before_it_is_saved() {
    let with = |field: &str, value: Value| {
        let mut page = page("71", "Asha");
        page[field] = value;
        json!([page])
    };
    let (one, fine) = (|| json!([page("71", "Asha")]), || about(POSTS, 0));
    for (pages, about, said) in [
        (json!([]), fine(), "covers no Page"),
        (with("tasks", json!(["ANALYZE"])), fine(), "aren't allowed"),
        (with("access_token", json!(null)), fine(), "tick the Page"),
        (one(), about(POSTS, 1_803_549_600), "Extend Access Token"),
        (one(), about("email", 1_803_549), "with pages_manage_posts"),
        (
            one(),
            about("pages_manage_posts", 0),
            "with pages_read_engagement",
        ),
    ] {
        let e = connect("", pages, about).err().unwrap();
        assert!(e.contains(said) && !e.contains("SECRET"), "{said}: {e}");
    }
    // Who manages a Page may post, and what Facebook leaves out is no reason to refuse it.
    let newer = json!(["PROFILE_PLUS_CREATE_CONTENT"]);
    for tasks in [json!(["MANAGE"]), newer, json!(null)] {
        assert!(connect("", with("tasks", tasks), json!({})).is_ok());
    }
}

/// The request that made this public.
fn feed(case: Case) -> Asked {
    let rig = Rig::new(case, answer);
    post(&rig).unwrap();
    let asked = rig.server.asked();
    asked.into_iter().find(rig.case.publishes).unwrap()
}

#[test]
fn a_link_becomes_a_card_unless_it_leads_to_facebook() {
    for (text, link) in [
        ("http://afacebook.com, http://b.dev", "http://afacebook.com"),
        ("https://m.Facebook.com/asha and https://b.dev", ""),
        ("http://facebook.com?id=71", ""),
    ] {
        let mut case = case();
        case.draft.text = text.into();
        let feed = feed(case);
        assert_eq!(feed.field("link").unwrap_or_default(), link);
        assert_eq!(feed.field("message").unwrap(), text);
    }
}

fn pictures() -> Case {
    let mut case = case();
    let more = json!([{ "media": "two.jpg", "alt": "A & B" }, { "media": "three.png" }]);
    case.draft.extra.more_pictures = serde_json::from_value(more).unwrap();
    case.draft.extra.alt = "A drum".into();
    case.draft.media = Some("one.png".into());
    case.draft.text = "From https://a.dev".into();
    case
}

#[test]
fn pictures_go_up_hidden_and_then_out_together_in_order() {
    let feed = feed(pictures());
    let shown = [0, 1, 2].map(|n| feed.field(&format!("attached_media[{n}]")).unwrap());
    let ids = ["one.png A drum", "two.jpg A & B", "three.png untold"];
    assert_eq!(shown, ids.map(|id| json!({ "media_fbid": id }).to_string()));
    assert_eq!(feed.field("link"), None);
}

fn reel(text: &str) -> Case {
    let mut case = case();
    case.draft.format = "reel".into();
    case.draft.media = Some("clip.mp4".into());
    case.draft.text = text.into();
    case
}

#[test]
fn a_reel_goes_up_is_finished_once_and_followed_until_it_is_out() {
    let rig = Rig::new(reel("Hi & bye"), answer);
    let sent = post(&rig).unwrap();
    assert_eq!((&*sent.id, sent.note), ("900", None));
    let asked = rig.server.asked();
    assert_eq!(asked.iter().find_map(rig.case.words).unwrap(), "Hi & bye");
    // Two to connect, then the start, the file, a look, the finish and two more looks.
    let order: String = asked.iter().map(|a| &a.method[..1]).collect();
    assert_eq!((&*order, rig.public()), ("GGPPGPGG", 1));
}

/// Nothing can be out before the public step, and after it only Facebook knows.
#[test]
fn says_what_a_step_that_goes_wrong_means_for_the_post() {
    let (gone, over) = (Err("othing went out."), Err("Connect it again."));
    let unsure = Err("Look there whether it went out");
    let (busy, out) = (Ok("still working on this"), Ok("https://www.facebook.com/"));
    let no = || Answer::json(200, json!({ "success": false }));
    let short = Answer::json(200, json!({ "permalink_url": "/asha/posts/1" }));
    let status = |s: Value| Answer::json(200, json!({ "status": s }));
    let video = |state: &str| status(json!({ "video_status": state }));
    let why = json!({ "error": { "message": "Too dark. ".repeat(50) } });
    let dark = |phase: &str| status(json!({ phase: why }));
    // Facebook could read the video, and still didn't publish it.
    let kept = status(json!({ "video_status": "ready", "publishing_phase": why }));
    let limit = Answer::json(500, json!({ "error": { "code": 4 } }));
    for (step, other, means, said) in [
        ("two.jpg", Answer::HangUp, gone, "broke off"),
        ("two.jpg", refusal(1, 99), gone, "The picture didn't arrive"),
        ("/feed", refusal(190, 460), over, ""),
        ("/feed", refusal(190, 459), gone, "confirm your account"),
        ("/feed", refusal(200, 1_404_078), gone, "confirm who"),
        ("/feed", refusal(283, 0), gone, "with pages_manage_posts"),
        ("/feed", refusal(1, 1_366_046), gone, "use the picture"),
        ("/feed", refusal(1_609_008, 0), gone, "use the link"),
        ("/feed", refusal(100, 0), gone, "refused it: No."),
        ("/feed", limit, gone, "slow down"),
        ("/feed", Answer::text(302, ""), gone, "error 302"),
        ("/feed", refusal(-1, 0), unsure, ""),
        ("=permalink_url", Answer::HangUp, out, "71_5"),
        ("=permalink_url", short, out, "71_5"),
        ("=start", Answer::HangUp, gone, "broke off"),
        ("rupload", refusal(1, 99), gone, "The video didn't arrive"),
        ("rupload", no(), gone, ""),
        (BEFORE, video("expired"), gone, "no reason"),
        (BEFORE, dark("uploading_phase"), gone, "Too dark."),
        ("=finish", Answer::HangUp, unsure, ""),
        ("=finish", no(), unsure, ""),
        (AFTER, dark("processing_phase"), gone, "Too dark."),
        (AFTER, kept, gone, "Too dark."),
        (AFTER, video("processing"), busy, ""),
        (AFTER, Answer::HangUp, busy, ""),
        (AFTER, refusal(4, 0), busy, ""),
        (AFTER, video("ready"), out, "reel/900"),
    ] {
        let of_reel = !["two.jpg", "/feed", "=permalink_url"].contains(&step);
        let rig = but(if of_reel { reel("") } else { pictures() }, step, other);
        let ended = post(&rig).map(|s| s.note.or(s.url).unwrap());
        let dead = ended.as_ref().is_err_and(|e| e.is::<SignedOut>());
        let right = (dead, ended.is_ok()) == (means == over, means.is_ok());
        let (Ok(text) | Err(text)) = ended.map_err(|e| e.to_string());
        let (Ok(means) | Err(means)) = means;
        assert!(right && text.contains(means), "{step}: {text}");
        assert!(text.contains(said) && text.len() < 400, "{step}: {text}");
        assert!(!text.contains("SECRET"), "{step}: {text}");
        // The public request is made once, if it comes that far.
        let public = ["/feed", "=permalink_url", "=finish", AFTER].contains(&step);
        assert_eq!(rig.public(), usize::from(public), "{step}");
    }
}

/// A comment follows a post that is out, so it never says that nothing went out.
#[test]
fn a_refused_comment_says_nothing_about_the_post() {
    for (code, said) in [(283, "engagement"), (368, "blocked"), (2, "Look there")] {
        let rig = but(case(), "/comments", refusal(code, 0));
        let login = rig.connect().unwrap().login;
        let e = rig.publisher().comment(&rig.net(), &login, "71_5", "Hi");
        let e = e.unwrap_err().to_string();
        assert!(e.contains(said) && !e.contains("othing went out"), "{e}");
        assert_eq!(rig.public(), 1);
    }
}
