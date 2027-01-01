use super::{Answer, Asked, Case};
use davandi_posting::platforms::Given;
use serde_json::json;

const API: &str = "/graph.threads.com";

pub fn case() -> Case {
    Case {
        id: "threads",
        given: Given::Token("THQW-SECRET-1-abcdefghijkl"),
        answer,
        publishes: |a| a.is("POST", "/graph.threads.com/v1.0/42/threads_publish"),
        words: |a| a.field("text"),
        name: "@asha",
        url: "https://www.threads.com/@asha/post/1",
        draft: super::text_post("threads"),
    }
}

fn answer(a: &Asked) -> Answer {
    let token = a.field("access_token").unwrap();
    assert!(token.starts_with("THQW-SECRET-"), "{token}");
    let get = |p: &str| a.is("GET", &format!("{API}{p}"));
    let post = |p: &str| a.is("POST", &format!("{API}{p}"));
    // A moment after the post, Threads doesn't know it yet.
    thread_local!(static ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
    if get("/v1.0/me") {
        Answer::json(200, json!({ "id": "42", "username": "asha" }))
    } else if get("/v1.0/debug_token") {
        let scopes = ["threads_basic", "threads_content_publish"];
        Answer::json(
            200,
            json!({ "data": { "scopes": scopes, "expires_at": 1803549600 } }),
        )
    } else if get("/refresh_access_token") {
        assert_eq!(a.field("grant_type").unwrap(), "th_refresh_token");
        let new = json!({ "access_token": "THQW-SECRET-2-abcdefghijkl", "expires_in": 5184000 });
        Answer::json(200, new)
    } else if post("/v1.0/42/threads") {
        assert_eq!(a.field("media_type").unwrap(), "TEXT");
        let answers = a.field("reply_to_id");
        assert_ne!(
            answers.as_deref(),
            Some("made"),
            "a comment follows what is out"
        );
        Answer::json(200, json!({ "id": "made" }))
    } else if get("/v1.0/made") {
        let n = ASKED.replace(ASKED.get() + 1);
        let state = if n.is_multiple_of(2) {
            "IN_PROGRESS"
        } else {
            "FINISHED"
        };
        Answer::json(200, json!({ "status": state }))
    } else if post("/v1.0/42/threads_publish") {
        assert_eq!(a.field("creation_id").unwrap(), "made");
        Answer::json(200, json!({ "id": "out" }))
    } else if get("/v1.0/out") {
        Answer::json(
            200,
            json!({ "permalink": "https://www.threads.com/@asha/post/1" }),
        )
    } else {
        panic!("Threads has no {} {}", a.method, a.path)
    }
}

#[test]
fn a_connection_lost_while_waiting_says_that_nothing_went_out() {
    let rig = super::Rig::new(case(), |a| {
        let waits = a.is("GET", &format!("{API}/v1.0/made"));
        if waits { Answer::HangUp } else { answer(a) }
    });
    let sent = rig.post(&rig.connect().unwrap().login);
    let e = sent.err().unwrap().to_string();
    assert!(e.ends_with("Nothing went out."), "{e}");
    assert_eq!(rig.public(), 0);
}

#[test]
fn topic_and_image_go_only_to_the_post_container() {
    use davandi_posting::formats::{check_address, check_topic};
    assert!(check_topic(&"a".repeat(50)).is_ok());
    for invalid in ["Topic.", "A&B", &"a".repeat(51), " \n"] {
        assert!(check_topic(invalid).is_err());
    }
    for invalid in [
        "http://example.com/pic",
        "https://localhost/file",
        "https://127.0.0.1/photo",
        "https://[::1]/photo",
        "https://a.local/photo",
        "https://example.com/file?signature=redacted",
        "https://name@example.com/picture",
        "https://example.com/image#section",
    ] {
        assert!(check_address(invalid).is_err(), "{invalid}");
    }
    let mut case = case();
    case.draft.image_url = "https://cdn.example.org/post.jpg".into();
    case.draft.topic = "Outdoor walks".into();
    case.draft.extra.alt = "A path through trees".into();
    let rig = super::Rig::new(case, |a| {
        if a.is("POST", "/graph.threads.com/v1.0/42/threads") {
            assert_eq!(a.field("media_type").as_deref(), Some("IMAGE"));
            assert_eq!(a.field("topic_tag").as_deref(), Some("Outdoor walks"));
            assert_eq!(
                a.field("image_url").as_deref(),
                Some("https://cdn.example.org/post.jpg")
            );
            assert_eq!(a.field("alt_text").as_deref(), Some("A path through trees"));
            return Answer::json(200, json!({"id":"made"}));
        }
        assert!(a.field("topic_tag").is_none() && a.field("image_url").is_none());
        answer(a)
    });
    let login = rig.connect().unwrap().login;
    assert_eq!(rig.post(&login).unwrap().id, "out");
    assert_eq!(rig.public(), 1);
}

#[test]
fn conversation_with_nested_reply_insights_and_a_single_response() {
    let rig = super::Rig::new(case(), |a| {
        if a.is("GET", "/graph.threads.com/v1.0/15/conversation") {
            if a.field("after").is_some() {
                assert_eq!(a.field("after").as_deref(), Some("second+page"));
                return Answer::json(
                    200,
                    json!({"data":[
                        {"id":"19","text":"Another question","is_reply_owned_by_me":false,
                         "root_post":{"id":"15"},"replied_to":{"id":"15"}}
                    ]}),
                );
            }
            return Answer::json(
                200,
                json!({"data":[
                {"id":"16","username":"question","text":"Hello","timestamp":"2026-09-01T12:30:00+0000",
                 "is_reply_owned_by_me":false,"root_post":{"id":"15"},"replied_to":{"id":"15"}},
                {"id":"17","username":"author","text":"Hi","is_reply_owned_by_me":true,
                 "root_post":{"id":"15"},"replied_to":{"id":"16"}},
                {"id":"18","hide_status":"HIDDEN"}
            ],"paging":{"next":"https://example.org/never-follow", "cursors":{"after":"second+page"}}}),
            );
        }
        if a.is("GET", "/graph.threads.com/v1.0/15/insights") {
            assert_eq!(
                a.field("metric").as_deref(),
                Some("views,likes,replies,shares")
            );
            return Answer::json(
                200,
                json!({"data":[
                    {"name":"views","values":[{"value":52}]},
                    {"name":"replies","values":[{"value":2}]},
                    {"name":"likes","values":[{"value":0}]}
                ]}),
            );
        }
        if a.is("POST", "/graph.threads.com/v1.0/42/threads") {
            assert_eq!(a.field("reply_to_id").as_deref(), Some("19"));
            assert_eq!(a.field("text").as_deref(), Some("Thank you"));
        }
        answer(a)
    });
    let login = rig.connect().unwrap().login;
    let net = rig.net();
    let p = rig.publisher();
    let messages = p.conversation(&net, &login, "15").unwrap();
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[0].at.as_deref(), Some("2026-09-01T12:30:00+00:00"));
    assert!(!messages[0].own && messages[1].own);
    assert_eq!(messages[1].parent.as_deref(), Some("16"));
    assert_eq!(messages[2].author, "Threads user");
    let metrics = p.insights(&net, &login, "15").unwrap();
    assert_eq!(
        (
            metrics.views,
            metrics.likes,
            metrics.replies,
            metrics.shares,
            metrics.impressions
        ),
        (Some(52), Some(0), Some(2), None, None)
    );
    assert!(
        p.respond(&net, &login, "15", "19", &"🚀".repeat(126))
            .is_err()
    );
    assert!(p.respond(&net, &login, "15", "15", "Thank you").is_err());
    assert_eq!(
        p.respond(&net, &login, "15", "19", "Thank you").unwrap(),
        "out"
    );
    assert_eq!(rig.public(), 1);
}

#[test]
fn permissions_and_wrong_conversation_never_become_an_empty_inbox() {
    let rig = super::Rig::new(case(), |a| {
        if a.is("GET", "/graph.threads.com/v1.0/15/conversation") {
            return Answer::json(
                200,
                json!({"data":[{"id":"77","is_reply_owned_by_me":false,"root_post":{"id":"88"}}]}),
            );
        }
        if a.path.contains("/insights") || a.path.contains("/conversation") {
            return Answer::json(403, json!({"error":{"code":10,"message":"SECRET"}}));
        }
        answer(a)
    });
    let login = rig.connect().unwrap().login;
    let net = rig.net();
    let p = rig.publisher();
    assert!(p.conversation(&net, &login, "15").is_err());
    let denied = p.conversation(&net, &login, "16").unwrap_err().to_string();
    assert!(denied.contains("threads_read_replies") && !denied.contains("SECRET"));
    assert!(
        p.insights(&net, &login, "16")
            .unwrap_err()
            .to_string()
            .contains("threads_manage_insights")
    );
    assert!(p.conversation(&net, &login, "18?fields=id").is_err());
    assert_eq!(rig.public(), 0);
}
