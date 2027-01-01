use super::{Answer, Asked, Case};
use davandi_posting::platforms::Given;
use serde_json::json;

const POSTS: &str = "/api.x.com/2/tweets";
const CLIENT: &str = "dGhpcy1pcy1hLWNsaWVudA";

pub fn case() -> Case {
    Case {
        id: "x",
        given: Given::SignIn {
            client: CLIENT,
            secret: "",
            code: "SECRET-CODE",
            verifier: "SECRET-VERIFIER",
            redirect: "http://127.0.0.1:4747/callback/x",
        },
        answer,
        publishes: |a| a.is("POST", POSTS),
        words: |a| a.json()["text"].as_str().map(Into::into),
        name: "@asha",
        url: "https://x.com/i/web/status/100",
        draft: super::text_post("x"),
    }
}

fn answer(a: &Asked) -> Answer {
    if a.is("POST", "/api.x.com/2/oauth2/token") {
        assert_eq!(a.field("client_id").unwrap(), CLIENT);
        assert!(
            a.header("authorization").is_none(),
            "a Native App has no secret"
        );
        let n = match a.field("grant_type").unwrap().as_str() {
            "authorization_code" => {
                assert_eq!(a.field("code_verifier").unwrap(), "SECRET-VERIFIER");
                assert_eq!(
                    a.field("redirect_uri").unwrap(),
                    "http://127.0.0.1:4747/callback/x"
                );
                1
            }
            _ => {
                assert_eq!(a.field("refresh_token").unwrap(), "SECRET-1-refresh");
                2
            }
        };
        return Answer::json(
            200,
            json!({ "access_token": format!("SECRET-{n}-access"), "refresh_token": format!("SECRET-{n}-refresh"), "expires_in": 7200 }),
        );
    }
    assert!(
        a.header("authorization")
            .unwrap()
            .starts_with("Bearer SECRET-")
    );
    if a.is("GET", "/api.x.com/2/users/me") {
        return Answer::json(200, json!({ "data": { "id": "1", "username": "asha" } }));
    }
    if a.is("POST", POSTS) {
        // Each comment follows the one before, as one thread.
        let after = a.json()["reply"]["in_reply_to_tweet_id"]
            .as_str()
            .map(|s| s.parse::<u32>().unwrap());
        let id = after.map_or(100, |n| n + 1).to_string();
        return Answer::json(201, json!({ "data": { "id": id, "text": "" } }));
    }
    panic!("X has no {} {}", a.method, a.path);
}

#[test]
fn single_read_per_check_and_only_direct_recent_replies() {
    let rig = super::Rig::new(case(), |a| {
        if a.is("GET", "/api.x.com/2/tweets/100") {
            assert_eq!(a.header("authorization"), Some("Bearer SECRET-1-access"));
            assert_eq!(a.field("tweet.fields").as_deref(), Some("public_metrics"));
            return Answer::json(
                200,
                json!({"data":{"id":"100","public_metrics":{
                    "impression_count":15,"like_count":0,"retweet_count":2,"quote_count":3
                }}}),
            );
        }
        if a.is("GET", "/api.x.com/2/tweets/search/recent") {
            assert_eq!(a.header("authorization"), Some("Bearer SECRET-1-access"));
            assert_eq!(
                a.field("query").as_deref(),
                Some("in_reply_to_tweet_id:100")
            );
            assert_eq!(a.field("max_results").as_deref(), Some("10"));
            assert_eq!(a.field("expansions").as_deref(), Some("author_id"));
            assert!(
                a.field("tweet.fields")
                    .unwrap()
                    .contains("referenced_tweets")
            );
            return Answer::json(
                200,
                json!({
                    "data":[
                        {"id":"103","text":"Hello","author_id":"2","in_reply_to_user_id":"1",
                         "created_at":"2026-12-27T11:00:00Z","note_tweet":{"text":"Hello there"},
                         "referenced_tweets":[{"type":"replied_to","id":"100"}]},
                        {"id":"102","text":"A follow-up","author_id":"1","in_reply_to_user_id":"1",
                         "referenced_tweets":[{"type":"replied_to","id":"100"}]}
                    ],
                    "includes":{"users":[{"id":"2","username":"reader"}]},
                    "meta":{"result_count":2,"next_token":"never-use"}
                }),
            );
        }
        answer(a)
    });
    let login = rig.connect().unwrap().login;
    let p = rig.publisher();
    let net = rig.net();
    let before = rig.server.asked().len();
    let metrics = p.insights(&net, &login, "100").unwrap();
    assert_eq!(metrics.impressions, Some(15));
    assert_eq!(metrics.likes, Some(0));
    assert_eq!(metrics.replies, None);
    assert_eq!(metrics.views, None);
    assert_eq!(metrics.shares, Some(2));
    let messages = p.conversation(&net, &login, "100").unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].author, "@reader");
    assert_eq!(messages[0].text, "Hello there");
    assert_eq!(messages[0].at.as_deref(), Some("2026-12-27T11:00:00Z"));
    assert_eq!(messages[1].author, "X user");
    assert!(!messages[0].own && messages[1].own);
    assert!(p.respond(&net, &login, "100", "103", "Hi").is_err());
    assert!(p.like(&net, &login, "100", "103").is_err());
    assert!(p.conversation(&net, &login, "100 OR from:me").is_err());
    assert!(
        p.insights(&net, &login, "100?expansions=author_id")
            .is_err()
    );
    assert_eq!(rig.server.asked().len(), before + 2);
    assert_eq!(rig.public(), 0);
}

#[test]
fn wrong_receipts_and_denied_reads_are_distinct_from_an_empty_inbox() {
    let rig = super::Rig::new(case(), |a| {
        if a.is("GET", "/api.x.com/2/tweets/100") {
            return Answer::json(
                200,
                json!({"data":{"id":"999","public_metrics":{"like_count":11}}}),
            );
        }
        if a.is("GET", "/api.x.com/2/tweets/search/recent") {
            match a.field("query").as_deref() {
                Some("in_reply_to_tweet_id:100") => {
                    return Answer::json(
                        200,
                        json!({"data":[
                            {"id":"102","text":"Different post","author_id":"1",
                            "referenced_tweets":[{"type":"quoted","id":"100"},{"type":"replied_to","id":"101"}]}
                        ]}),
                    );
                }
                Some("in_reply_to_tweet_id:101") => {
                    return Answer::json(200, json!({"meta":{"result_count":0}}));
                }
                Some("in_reply_to_tweet_id:102") => {
                    return Answer::json(402, json!({"detail":"SECRET"}));
                }
                _ => {
                    return Answer::json(
                        200,
                        json!({"data":[],"meta":{"result_count":0},"errors":[{"detail":"SECRET"}]}),
                    );
                }
            }
        }
        answer(a)
    });
    let login = rig.connect().unwrap().login;
    let p = rig.publisher();
    let net = rig.net();
    assert!(p.insights(&net, &login, "100").is_err());
    assert!(p.conversation(&net, &login, "100").is_err());
    assert!(p.conversation(&net, &login, "101").unwrap().is_empty());
    let err = p.conversation(&net, &login, "102").unwrap_err().to_string();
    assert!(err.contains("credits") && !err.contains("SECRET"));
    assert!(p.conversation(&net, &login, "103").is_err());
    assert_eq!(rig.public(), 0);
}
