use super::{Answer, Asked, Case, Rig};
use davandi_posting::{Sent, formats, net::SignedOut, platforms::Given};
use serde_json::{Value, json};
use std::cell::Cell;

const ASSIGNED: &str = "/graph.facebook.com/v27.0/me/assigned_instagram_accounts";
const PAGES: &str = "/graph.facebook.com/v27.0/me/accounts";
const ABOUT: &str = "/graph.facebook.com/v27.0/debug_token";
const MEDIA: &str = "/graph.facebook.com/v27.0/42/media";
const UPLOAD: &str = "/rupload.facebook.com/ig-api-upload/v27.0/made";
const MADE: &str = "/graph.facebook.com/v27.0/made";
const PUBLISH: &str = "/graph.facebook.com/v27.0/42/media_publish";
const OUT: &str = "/graph.facebook.com/v27.0/out";
const COMMENTS: &str = "/graph.facebook.com/v27.0/out/comments";
const TOKEN: &str = "EAAB-SECRET-of-the-user";
const PAGE_TOKEN: &str = "EAAB-SECRET-of-the-page";

pub fn case() -> Case {
    let mut draft = super::text_post("instagram");
    draft.image_url = "https://cdn.example.org/post.jpg".into();
    draft.extra.alt = "A path through trees".into();
    let (user, password) = (" @Asha.Makes ", TOKEN);
    Case {
        id: "instagram",
        given: Given::Password { user, password },
        answer,
        publishes: |a| a.is("POST", PUBLISH) || a.is("POST", COMMENTS),
        words: |a| a.field("caption").or(a.field("message")),
        name: "@asha.makes",
        url: "https://www.instagram.com/p/one/",
        draft,
    }
}

fn reel() -> Case {
    let mut case = case();
    case.draft.format = "reel".into();
    case.draft.media = Some("clip.mp4".into());
    case.draft.image_url.clear();
    case
}

fn answer(a: &Asked) -> Answer {
    // The first look at a container comes too early.
    thread_local!(static LOOKS: Cell<u32> = const { Cell::new(0) });
    if a.is("POST", UPLOAD) {
        let auth = format!("OAuth {TOKEN}");
        let sent = ["authorization", "offset", "file_size"].map(|h| a.header(h));
        assert_eq!(sent, [Some(&*auth), Some("0"), Some("31")]);
        assert_eq!(a.body, b"This plays the part of clip.mp4");
        return Answer::json(200, json!({ "success": true }));
    }
    let field = |name: &str| a.field(name).unwrap_or_default();
    let token = field("access_token");
    assert!([TOKEN, PAGE_TOKEN].contains(&&*token), "{token}");
    assert!(a.method == "GET" || !a.path.contains("SECRET"));
    let path = a.path.split('?').next().unwrap();
    let mine = json!({ "id": "42", "username": "asha.makes" });
    let body = match (&*a.method, path, &*field("fields")) {
        ("GET", ASSIGNED, "id,username") => {
            json!({ "data": [{ "id": "7", "username": "another" }, mine] })
        }
        ("GET", PAGES, "name,access_token,instagram_business_account{id,username}") => {
            json!({ "data": [
                { "name": "A Page alone", "access_token": "EAAB-SECRET-of-another-page" },
                { "name": "Asha", "access_token": PAGE_TOKEN, "instagram_business_account": mine },
            ] })
        }
        ("GET", ABOUT, _) => {
            assert_eq!(field("input_token"), token);
            json!({ "data": { "scopes": ["instagram_content_publish"], "expires_at": 0 } })
        }
        ("POST", MEDIA, _) if field("media_type") == "REELS" => {
            assert_eq!(field("upload_type"), "resumable");
            assert_eq!(field("share_to_feed"), "true");
            json!({ "id": "made", "uri": "https://rupload.facebook.com/ig-api-upload/v27.0/made" })
        }
        ("POST", MEDIA, _) => {
            assert_eq!(field("image_url"), "https://cdn.example.org/post.jpg");
            assert_eq!(field("alt_text"), "A path through trees");
            json!({ "id": "made" })
        }
        ("GET", MADE, "status_code,status") => {
            let early = LOOKS.replace(LOOKS.get() + 1) == 0;
            json!({ "status_code": if early { "IN_PROGRESS" } else { "FINISHED" } })
        }
        ("POST", PUBLISH, _) => {
            assert_eq!(field("creation_id"), "made");
            json!({ "id": "out" })
        }
        ("GET", OUT, "permalink") => json!({ "permalink": "https://www.instagram.com/p/one/" }),
        ("POST", COMMENTS, _) => json!({ "id": "said" }),
        _ => panic!("Instagram has no {} {}", a.method, a.path),
    };
    Answer::json(200, body)
}

/// As usual, except on these paths.
fn except(odd: Vec<(&'static str, Answer)>) -> impl Fn(&Asked) -> Answer + Send + 'static {
    move |a| {
        let path = a.path.split('?').next();
        let it = odd.iter().find(|(p, _)| path == Some(*p));
        it.map_or_else(|| answer(a), |(_, said)| said.clone())
    }
}

fn refusal(code: i64, subcode: u64) -> Answer {
    let error = json!({ "code": code, "error_subcode": subcode, "message": "In Meta's words" });
    Answer::json(400, json!({ "error": error }))
}

fn status(code: u16) -> Answer {
    Answer::json(code, json!({}))
}

/// A container that stands like this, such as `ERROR: the reason`.
fn state(status: &str) -> Answer {
    let code = status.split(':').next();
    Answer::json(200, json!({ "status_code": code, "status": status }))
}

fn comment(rig: &Rig, login: &str, after: &str) -> anyhow::Result<String> {
    let net = rig.net();
    rig.publisher().comment(&net, login, after, "First")
}

#[test]
fn a_reel_goes_up_from_this_computer_before_anything_is_public() {
    let rig = Rig::new(reel(), answer);
    let format = formats::find("instagram", "reel").unwrap();
    assert!(format.shown && format.problems(&rig.case.draft).is_empty());
    let sent = rig.post(&rig.connect().unwrap().login).unwrap();
    assert_eq!(sent.url.as_deref(), Some(rig.case.url));
    let asked = rig.server.asked();
    let at = |path: &str| asked.iter().position(|a| a.is("POST", path)).unwrap();
    assert!(at(MEDIA) < at(UPLOAD) && at(UPLOAD) < at(PUBLISH));
    let caption = asked[at(MEDIA)].field("caption");
    assert_eq!(caption, Some(rig.case.draft.text.clone()));
}

/// One odd answer, what the user reads then, and how often something became public.
#[test]
fn says_what_was_refused_and_publishes_only_what_is_ready() {
    let failed = |kind: &str| {
        let info = json!({ "type": kind, "message": "SECRET" });
        Answer::json(400, json!({ "debug_info": info }))
    };
    let elsewhere = json!({ "permalink": "https://example.org/SECRET" });
    let foreign = json!({ "id": "made", "uri": "https://example.org/SECRET" });
    let mut signed = case();
    signed.draft.image_url += "?key=SECRET";
    for (case, path, odd, said, public) in [
        // Meta often says this while it's still working, so only the status counts.
        (reel(), UPLOAD, failed("ProcessingFailedError"), "", 2),
        (reel(), UPLOAD, failed("AnyOther"), "didn't arrive, so", 0),
        (reel(), UPLOAD, status(503), "Nothing went out", 0),
        (reel(), UPLOAD, refusal(190, 0), "Connect it again", 0),
        (reel(), MEDIA, Answer::json(200, foreign), "stopped", 0),
        (reel(), MADE, state("ERROR: code 2207026"), "MP4 with", 0),
        (reel(), MADE, Answer::HangUp, "Nothing went out", 0),
        (case(), MADE, status(503), "Nothing went out", 0),
        (case(), MADE, status(401), "Connect it again", 0),
        (case(), MADE, state("ERROR: no idea"), "out: ERROR: no", 0),
        (signed, MEDIA, Answer::HangUp, "without a login, query", 0),
        (case(), MEDIA, refusal(9004, 2207052), "couldn't fetch", 0),
        (case(), MEDIA, refusal(-2, 2207003), "too slowly", 0),
        (case(), MEDIA, refusal(10, 0), "_content_publish", 0),
        (case(), PUBLISH, refusal(9, 2207042), "Nothing went out", 1),
        (case(), PUBLISH, refusal(25, 2207050), "didn't take this", 1),
        (case(), PUBLISH, status(401), "Connect it again", 1),
        // It's out by then, so a missing or an odd link is only left away.
        (case(), OUT, Answer::HangUp, "", 2),
        (case(), OUT, Answer::json(200, elsewhere), "", 2),
        (case(), COMMENTS, refusal(200, 0), "_manage_comments", 2),
        (case(), COMMENTS, Answer::HangUp, "Look there whether", 2),
    ] {
        let rig = Rig::new(case, except(vec![(path, odd)]));
        let login = rig.connect().unwrap().login;
        let end = rig.post(&login).and_then(|sent| {
            assert_eq!(sent.url.is_none(), path == OUT);
            comment(&rig, &login, &sent.id)
        });
        let e = end.err().unwrap_or_else(|| anyhow::anyhow!(""));
        // Beside the account the dashboard shows only the first words of a dead login.
        let (first, all) = (e.to_string(), format!("{e:#}"));
        assert!(first.contains(said) && !all.contains("SECRET"), "{all}");
        assert_eq!(e.is::<SignedOut>(), said == "Connect it again", "{all}");
        assert!(all.matches("othing went out").count() < 2, "{all}");
        assert_eq!((all.is_empty(), rig.public()), (said.is_empty(), public));
    }
}

/// The reel is up by then, so a line that breaks off for a moment is no reason to send it again.
#[test]
fn one_look_that_fails_does_not_throw_a_reel_away() {
    let looks = Cell::new(0);
    let rig = Rig::new(reel(), move |a| match a.is("GET", MADE) {
        true => match looks.replace(looks.get() + 1) {
            0 => Answer::HangUp,
            1 => status(503),
            2 => state("IN_PROGRESS"),
            3 => Answer::HangUp,
            _ => answer(a),
        },
        false => answer(a),
    });
    rig.post(&rig.connect().unwrap().login).unwrap();
    let asked = rig.server.asked();
    let sent = asked.iter().filter(|a| a.is("POST", UPLOAD)).count();
    assert_eq!((sent, rig.public()), (1, 1));
}

/// Right after it was made, Meta can say for a moment that there's no such container.
#[test]
fn a_container_that_is_not_known_yet_is_looked_at_again() {
    for (early, out) in [(3, true), (4, false)] {
        let looks = Cell::new(0);
        let rig = Rig::new(case(), move |a| {
            let unknown = a.is("GET", MADE) && looks.replace(looks.get() + 1) < early;
            if unknown { refusal(100, 33) } else { answer(a) }
        });
        let sent = rig.post(&rig.connect().unwrap().login);
        assert_eq!((sent.is_ok(), rig.public()), (out, usize::from(out)));
    }
}

/// The first public requests are answered like this, and the container stands so after them.
fn after(odd: Vec<Answer>, end: Answer) -> (Rig, String, anyhow::Result<Sent>) {
    let tries = Cell::new(0);
    let rig = Rig::new(case(), move |a| {
        if a.is("POST", PUBLISH) {
            let odd = odd.get(tries.replace(tries.get() + 1));
            return odd.cloned().unwrap_or_else(|| answer(a));
        }
        let look = a.is("GET", MADE) && tries.get() > 0;
        if look { end.clone() } else { answer(a) }
    });
    let login = rig.connect().unwrap().login;
    let sent = rig.post(&login);
    (rig, login, sent)
}

#[test]
fn what_was_not_ready_is_asked_three_times_at_most() {
    let not = || refusal(9007, 2207027);
    let lost = vec![not(), Answer::HangUp];
    for (odd, end, asked, said) in [
        (vec![not(); 2], "FINISHED", 3, "/p/one/"),
        (vec![not(); 9], "FINISHED", 3, "nothing went out"),
        (vec![not(); 9], "PUBLISHED", 1, "didn't say where"),
        (lost, "FINISHED", 2, "Look there before"),
    ] {
        let (rig, _, sent) = after(odd, state(end));
        let got = sent.map_or_else(|e| e.to_string(), |s| s.note.or(s.url).unwrap());
        assert!(got.contains(said), "{said}: {got}");
        assert_eq!(rig.public(), asked, "{said}");
    }
}

#[test]
fn a_lost_answer_is_looked_up_once_and_never_repeated() {
    // Possible spam, and problems of Meta's own in spite of the 400.
    let numbers = [(4, 2207051), (-1, 2207032), (-1, 2207001), (1, 99), (2, 0)];
    let unsure = numbers.map(|(code, subcode)| refusal(code, subcode));
    let none = [Answer::HangUp, status(503), Answer::text(200, "<html>")];
    for lost in none.into_iter().chain(unsure) {
        let (out, not) = (state("PUBLISHED"), state("FINISHED"));
        for (end, is_out) in [(out, true), (not, false), (Answer::HangUp, false)] {
            let (rig, login, sent) = after(vec![lost.clone(); 9], end);
            let asked = rig.server.asked();
            let last = &asked[asked.len() - 2..];
            assert!(last[0].is("POST", PUBLISH) && last[1].is("GET", MADE));
            assert_eq!((rig.public(), sent.is_ok()), (1, is_out));
            let Ok(sent) = &sent else {
                let e = sent.err().unwrap().to_string();
                assert!(e.contains("Look there before you try again"), "{e}");
                continue;
            };
            assert!(sent.url.is_none() && sent.note.as_ref().unwrap().contains("Look there"));
            // Nobody knows where a comment would go.
            let e = comment(&rig, &login, &sent.id).unwrap_err().to_string();
            assert!(e.contains("add the comment on Instagram"), "{e}");
            assert_eq!(rig.server.asked().len(), asked.len());
        }
    }
}

#[test]
fn through_a_page_only_the_pages_own_token_is_kept() {
    let empty = Answer::json(200, json!({ "data": [] }));
    for first in [refusal(100, 0), empty, status(503)] {
        let rig = Rig::new(case(), except(vec![(ASSIGNED, first)]));
        let c = rig.connect().unwrap();
        assert_eq!((&*c.account.key, &*c.account.name), ("42", "@asha.makes"));
        assert!(c.login.contains(PAGE_TOKEN) && !c.login.contains(TOKEN));
        rig.post(&c.login).unwrap();
        let asked = rig.server.asked();
        let mut later = asked.iter().filter(|a| !a.path.contains("/me/"));
        assert!(later.all(|a| a.field("access_token").unwrap() == PAGE_TOKEN));
    }
}

#[test]
fn says_what_a_token_does_not_cover() {
    let list = |rows: Value| Answer::json(200, json!({ "data": rows }));
    let both = |first: Answer, pages: Answer| vec![(ASSIGNED, first), (PAGES, pages)];
    let empty = || list(json!([]));
    let seven = (1..8).map(|n| json!({ "id": "1", "username": format!("a{n}") }));
    let alone = json!([{ "name": "A Page alone", "access_token": PAGE_TOKEN }]);
    let reads = json!({ "scopes": ["instagram_basic"] });
    let none = "covers no Instagram account";
    let others = "doesn't cover @Asha.Makes. It covers @a1, @a2, @a3, @a4, @a5.";
    for (odd, said, asked) in [
        (vec![(ASSIGNED, list(seven.collect()))], others, 1),
        (vec![(ASSIGNED, refusal(190, 0))], "Connect it again", 1),
        (vec![(ABOUT, list(reads))], "instagram_content_publish", 2),
        (both(empty(), list(alone)), none, 2),
        (both(refusal(100, 0), refusal(200, 0)), none, 2),
        (both(empty(), refusal(4, 0)), "slow down", 2),
        // The first list only didn't come, so nobody knows yet what the token covers.
        (both(refusal(4, 0), empty()), "slow down", 2),
        (both(status(503), refusal(200, 0)), "error 503", 2),
    ] {
        let rig = Rig::new(case(), except(odd));
        let e = rig.connect().err().unwrap().to_string();
        assert!(e.contains(said), "{said}: {e}");
        if said == none {
            assert!(
                e.contains("system user") && e.contains("linked Page"),
                "{e}"
            );
        }
        assert_eq!(rig.server.asked().len(), asked, "{said}");
    }
    // A token in the place of the name is never repeated in the answer.
    let swapped = "EAABSECRETpastedIntoTheWrongPlace";
    for (user, password, said) in [(swapped, TOKEN, "username"), ("asha", "EAAB", "whole")] {
        let mut case = case();
        case.given = Given::Password { user, password };
        let rig = Rig::new(case, answer);
        let e = rig.connect().err().unwrap().to_string();
        assert!(e.contains(said) && !e.contains("SECRET"), "{e}");
        assert!(rig.server.asked().is_empty());
    }
}

#[test]
fn an_end_is_shown_if_meta_names_one() {
    let end = 1_803_549_600;
    let data = json!({ "scopes": ["instagram_content_publish"], "expires_at": end });
    let (named, unread) = (Answer::json(200, json!({ "data": data })), refusal(100, 0));
    for (about, want) in [(named, Some(end)), (unread, None), (Answer::HangUp, None)] {
        let rig = Rig::new(case(), except(vec![(ABOUT, about)]));
        let account = rig.connect().unwrap().account;
        assert_eq!(account.ends_at.map(|t| t.timestamp()), want);
    }
}

/// A draft from an older version can hold one, and it must not go out as something else.
#[test]
fn a_story_never_goes_out() {
    let mut case = case();
    case.draft.format = "story".into();
    let why = "Davandi can't post stories. Make it a post or a reel.";
    let format = formats::find("instagram", "story").unwrap();
    assert!(!format.shown && format.problems(&case.draft).contains(&why.into()));
    let rig = Rig::new(case, answer);
    let e = rig.post(&rig.connect().unwrap().login).err().unwrap();
    assert_eq!((&*e.to_string(), rig.public()), (why, 0));
}
