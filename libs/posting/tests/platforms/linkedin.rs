use super::{Answer, Asked, Case};
use davandi_history::db::{Draft, Picture};
use davandi_posting::platforms::{Files, Given};
use serde_json::json;

const POSTS: &str = "/api.linkedin.com/rest/posts";
const COMMENTS: &str = "/api.linkedin.com/v2/socialActions/urn%3Ali%3Ashare%3A7/comments";

pub fn case() -> Case {
    Case {
        id: "linkedin",
        given: Given::Token("AQX-SECRET-1-abcdefghijkl"),
        answer,
        publishes: |a| a.is("POST", POSTS) || a.is("POST", COMMENTS),
        words: |a| {
            let b = a.json();
            let text = b["commentary"].as_str().or(b["message"]["text"].as_str());
            text.map(Into::into)
        },
        name: "Asha Rao",
        url: "https://www.linkedin.com/feed/update/urn:li:share:7/",
        draft: Draft {
            media: Some("picture.png".into()),
            ..super::text_post("linkedin")
        },
    }
}

fn answer(a: &Asked) -> Answer {
    assert_eq!(
        a.header("authorization"),
        Some("Bearer AQX-SECRET-1-abcdefghijkl")
    );
    if a.is("GET", "/api.linkedin.com/v2/userinfo") {
        return Answer::json(200, json!({ "sub": "abc", "name": "Asha Rao" }));
    }
    if a.is("PUT", "/www.linkedin.com/dms-uploads/1") {
        assert_eq!(a.body, b"This plays the part of picture.png");
        return Answer::text(201, "");
    }
    assert_eq!(a.header("x-restli-protocol-version"), Some("2.0.0"));
    if a.is("POST", COMMENTS) {
        assert_eq!(a.json()["actor"], "urn:li:person:abc");
        return Answer::json(201, json!({ "id": "9" }));
    }
    assert!(a.header("linkedin-version").is_some());
    if a.is("POST", "/api.linkedin.com/rest/images") {
        let to = "https://www.linkedin.com/dms-uploads/1";
        return Answer::json(
            200,
            json!({ "value": { "uploadUrl": to, "image": "urn:li:image:3" } }),
        );
    }
    if a.is("POST", POSTS) {
        assert_eq!(a.json()["author"], "urn:li:person:abc");
        assert_eq!(a.json()["content"]["media"]["id"], "urn:li:image:3");
        return Answer::text(201, "").with("x-restli-id", "urn:li:share:7");
    }
    panic!("LinkedIn has no {} {}", a.method, a.path);
}

#[test]
fn several_pictures_go_out_together_with_their_descriptions() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let mut case = case();
    case.draft.extra.alt = "The first sketch".into();
    case.draft.extra.more_pictures = vec![Picture {
        media: "second.jpg".into(),
        alt: String::new(),
    }];
    let made = AtomicUsize::new(0);
    let rig = super::Rig::new(case, move |a| {
        if a.is("POST", "/api.linkedin.com/rest/images") {
            let n = made.fetch_add(1, Ordering::Relaxed) + 1;
            let to = format!("https://www.linkedin.com/dms-uploads/{n}");
            let image = format!("urn:li:image:{n}");
            return Answer::json(200, json!({ "value": { "uploadUrl": to, "image": image } }));
        }
        if a.method == "PUT" {
            let first = a.path.ends_with("/1");
            let name = if first { "picture.png" } else { "second.jpg" };
            assert!(a.body.ends_with(name.as_bytes()));
            return Answer::text(201, "");
        }
        if a.is("POST", POSTS) {
            let images = json!([
                { "id": "urn:li:image:1", "altText": "The first sketch" },
                { "id": "urn:li:image:2" },
            ]);
            assert_eq!(
                a.json()["content"],
                json!({ "multiImage": { "images": images } })
            );
            return Answer::text(201, "").with("x-restli-id", "urn:li:share:7");
        }
        answer(a)
    });
    let login = rig.connect().unwrap().login;
    rig.post(&login).unwrap();
    assert_eq!(rig.public(), 1);
}

const PAGE: &str = "urn:li:organization:71";
const ROOT: &str = "urn:li:comment:(urn:li:activity:8,13)";
const CHILD: &str = "urn:li:comment:(urn:li:activity:8,14)";
const POST: &str = "urn:li:share:7";

fn page(id: &'static str) -> Given<'static> {
    Given::Page {
        token: "AQX-SECRET-1-abcdefghijkl",
        organization: id,
    }
}

#[test]
fn a_page_needs_a_verified_admin_for_that_exact_page() {
    let rig = super::Rig::new(case(), |a| {
        assert!(a.is("GET", "/api.linkedin.com/rest/organizationAcls"));
        assert_eq!(a.field("q").as_deref(), Some("roleAssignee"));
        Answer::json(
            200,
            json!({"elements":[
                {"role":"ADMINISTRATOR","organization":PAGE,"state":"REQUESTED"},
                {"role":"ANALYST","organization":PAGE,"state":"APPROVED"},
                {"role":"ADMINISTRATOR","organization":"urn:li:organization:72","state":"APPROVED"}
            ]}),
        )
    });
    for id in ["", "71?a", "071", "71"] {
        assert!(
            rig.publisher()
                .connect(&rig.net(), &page(id), super::now())
                .is_err()
        );
    }
    assert_eq!(rig.server.asked().len(), 1);
}

#[test]
fn page_is_actor_for_posting_conversation_and_engagement() {
    let comments = |urn: &str| {
        format!(
            "/api.linkedin.com/rest/socialActions/{}/comments",
            davandi_posting::net::encode(urn)
        )
    };
    let rig = super::Rig::new(case(), move |a| {
        assert_eq!(
            a.header("authorization"),
            Some("Bearer AQX-SECRET-1-abcdefghijkl")
        );
        assert!(a.header("linkedin-version").is_some());
        if a.is("GET", "/api.linkedin.com/rest/organizationAcls") {
            return Answer::json(
                200,
                json!({"elements":[{"role":"ADMINISTRATOR","organizationTarget":PAGE,"state":"APPROVED"}]}),
            );
        }
        if a.is("GET", "/api.linkedin.com/rest/organizations/71") {
            return Answer::json(200, json!({"localizedName":"Studio","id":71}));
        }
        if a.is("POST", POSTS) {
            assert_eq!(a.json()["author"], PAGE);
            return Answer::text(201, "").with("x-restli-id", POST);
        }
        if a.is("GET", &comments(POST)) {
            return Answer::json(
                200,
                json!({"elements":[{
                    "actor":"urn:li:person:other","message":{"text":"Can I try it?"},"commentUrn":ROOT,"created":{"time":1700000000000_i64}
                }]}),
            );
        }
        if a.is("GET", &comments(ROOT)) {
            return Answer::json(
                200,
                json!({"elements":[{
                    "actor":PAGE,"message":{"text":"Yes!"},"commentUrn":CHILD,"parentComment": ROOT
                }]}),
            );
        }
        if a.is("POST", &comments(ROOT)) {
            let body = a.json();
            assert_eq!(body["actor"], PAGE);
            assert_eq!(body["parentComment"], ROOT);
            assert_eq!(body["object"], POST);
            return Answer::json(201, json!({"commentUrn":CHILD}));
        }
        if a.is("POST", "/api.linkedin.com/rest/reactions") {
            assert_eq!(a.field("actor").as_deref(), Some(PAGE));
            assert_eq!(a.json(), json!({"root":ROOT,"reactionType":"LIKE"}));
            return Answer::text(201, "");
        }
        if a.is(
            "GET",
            "/api.linkedin.com/rest/organizationalEntityShareStatistics",
        ) {
            assert_eq!(a.field("organizationalEntity").as_deref(), Some(PAGE));
            assert_eq!(a.field("shares").unwrap(), format!("List({POST})"));
            return Answer::json(
                200,
                json!({"elements":[{"share":POST,"organizationalEntity":PAGE,"totalShareStatistics":{"impressionCount":20,"likeCount":7,"commentCount":2,"shareCount":4}}]}),
            );
        }
        panic!("Unexpected LinkedIn request")
    });
    let net = rig.net();
    let p = rig.publisher();
    let c = p.connect(&net, &page("71"), super::now()).unwrap();
    assert_eq!(c.account.key, PAGE);
    assert_eq!(c.account.name, "Studio · Page");
    let sent = p
        .post(
            &net,
            &c.login,
            &super::text_post("linkedin"),
            &Files::default(),
        )
        .unwrap();
    let rows = p.conversation(&net, &c.login, &sent.id).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].author, "LinkedIn member");
    assert!(!rows[0].own);
    assert!(rows[0].at.is_some());
    assert!(rows[1].own);
    assert_eq!(rows[1].parent.as_deref(), Some(ROOT));
    assert_eq!(
        p.respond(&net, &c.login, POST, ROOT, "Yes!").unwrap(),
        CHILD
    );
    p.like(&net, &c.login, POST, ROOT).unwrap();
    let m = p.insights(&net, &c.login, POST).unwrap();
    assert_eq!(
        (m.impressions, m.likes, m.shares, m.replies, m.views),
        (Some(20), Some(7), Some(4), Some(2), None)
    );
}

#[test]
fn member_analytics_use_the_approved_personal_login_and_report_unavailable_counts() {
    let rig = super::Rig::new(case(), |a| {
        assert!(a.is("GET", "/api.linkedin.com/rest/memberCreatorPostAnalytics"));
        assert_eq!(a.field("entity").unwrap(), format!("(share:{POST})"));
        assert_eq!(a.field("aggregation").as_deref(), Some("TOTAL"));
        let count = match a.field("queryType").as_deref() {
            Some("IMPRESSION") => 12,
            Some("REACTION") => 3,
            Some("COMMENT") => 0,
            Some("RESHARE") => return Answer::json(200, json!({"elements":[]})),
            _ => panic!("unexpected metric"),
        };
        Answer::json(
            200,
            json!({"elements":[{"targetEntity":{"share":POST},"count":count}]}),
        )
    });
    let login =
        json!({"person":"urn:li:person:legacy", "token":"AQX-SECRET-1-abcdefghijkl"}).to_string();
    let m = rig.publisher().insights(&rig.net(), &login, POST).unwrap();
    assert_eq!(
        (m.impressions, m.likes, m.shares, m.replies),
        (Some(12), Some(3), None, Some(0))
    );
}
