use super::{Answer, Asked, Case, Rig};
use davandi_history::db::Picture;
use davandi_posting::platforms::Given;
use serde_json::json;

const RECORD: &str = "/bsky.social/xrpc/com.atproto.repo.createRecord";
const PASSWORD: &str = "SECR-ET00-abcd-1234";

pub fn case() -> Case {
    Case {
        id: "bluesky",
        given: Given::Password {
            user: "@asha.bsky.social",
            password: PASSWORD,
        },
        answer,
        publishes: |a| a.is("POST", RECORD),
        words: |a| a.json()["record"]["text"].as_str().map(Into::into),
        name: "@asha.bsky.social",
        url: "https://bsky.app/profile/did:plc:asha/post/r0",
        draft: super::text_post("bluesky"),
    }
}

fn answer(a: &Asked) -> Answer {
    if a.is("POST", "/bsky.social/xrpc/com.atproto.server.createSession") {
        assert_eq!(a.json()["password"], PASSWORD);
        let who = a.json()["identifier"].as_str().unwrap().to_owned();
        assert!(
            ["asha.bsky.social", "did:plc:asha"].contains(&&*who),
            "{who}"
        );
        return Answer::json(
            200,
            json!({ "did": "did:plc:asha", "handle": "asha.bsky.social", "accessJwt": "SECRET-jwt" }),
        );
    }
    assert_eq!(a.header("authorization"), Some("Bearer SECRET-jwt"));
    if a.is("POST", RECORD) {
        let r = &a.json()["record"];
        assert!(r["createdAt"].as_str().unwrap().ends_with('Z'));
        // Each reply names the first post and the one right before it.
        let n = match r["reply"]["parent"]["uri"].as_str() {
            None => 0,
            Some(uri) => {
                assert!(r["reply"]["root"]["uri"].as_str().unwrap().ends_with("/r0"));
                uri.rsplit("/r").next().unwrap().parse::<u32>().unwrap() + 1
            }
        };
        let uri = format!("at://did:plc:asha/app.bsky.feed.post/r{n}");
        return Answer::json(200, json!({ "uri": uri, "cid": "c" }));
    }
    panic!("Bluesky has no {} {}", a.method, a.path);
}

const BLOB: &str = "/bsky.social/xrpc/com.atproto.repo.uploadBlob";

fn with_pictures() -> Case {
    let mut case = case();
    case.draft.media = Some("one.png".into());
    case.draft.extra.alt = "A drum".into();
    case.draft.extra.more_pictures = vec![Picture {
        media: "two.jpg".into(),
        alt: String::new(),
    }];
    case
}

/// With two real pictures of 1200 by 630, and a remark in each that nobody may see.
fn rig(answer: impl Fn(&Asked) -> Answer + Send + 'static) -> Rig {
    let rig = Rig::new(with_pictures(), answer);
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\x04\xb0\0\0\x02\x76\x08\x02\0\0\0sums\
        \0\0\0\x05tEXtPLACEsums\0\0\0\x07IDATone.pngsums\0\0\0\0IENDsums";
    let jpg = b"\xff\xd8\xff\xfe\0\x07PLACE\xff\xc0\0\x0b\x08\x02\x76\x04\xb0\x01\x01\x11\0\
        \xff\xda\0\x08\x01\x01\0\0\x3f\0two.jpg\xff\xd9";
    for (file, bytes) in rig.files.attached.iter().zip([&png[..], jpg]) {
        std::fs::write(file, bytes).unwrap();
    }
    rig
}

#[test]
fn pictures_belong_to_the_post_and_not_to_its_comments() {
    let format = davandi_posting::formats::find("bluesky", "post").unwrap();
    assert!(format.problems(&with_pictures().draft).is_empty());
    let blob = |kind: &str| json!({ "$type": "blob", "mimeType": kind, "size": 5 });
    let size = json!({ "width": 1200, "height": 630 });
    let rig = rig(move |a| {
        if a.is("POST", BLOB) {
            assert_eq!(a.header("authorization"), Some("Bearer SECRET-jwt"));
            let kind = a.header("content-type").unwrap();
            let name = if kind == "image/png" {
                "one.png"
            } else {
                "two.jpg"
            };
            let has = |what: &[u8]| a.body.windows(what.len()).any(|w| w == what);
            assert!(has(name.as_bytes()) && !has(b"PLACE"));
            return Answer::json(200, json!({ "blob": blob(kind) }));
        }
        if a.is("POST", RECORD) {
            let record = &a.json()["record"];
            let first = record["reply"].is_null();
            let embed = json!({ "$type": "app.bsky.embed.images", "images": [
                { "alt": "A drum", "image": blob("image/png"), "aspectRatio": size },
                { "alt": "", "image": blob("image/jpeg"), "aspectRatio": size },
            ]});
            assert_eq!(record["embed"], if first { embed } else { json!(null) });
        }
        answer(a)
    });
    let login = rig.connect().unwrap().login;
    let sent = rig.post(&login).unwrap();
    let p = rig.publisher();
    p.comment(&rig.net(), &login, &sent.id, "More").unwrap();
    assert_eq!(rig.public(), 2);
}

#[test]
fn a_picture_that_does_not_arrive_keeps_the_post_back() {
    let rig = rig(|a| {
        if a.is("POST", BLOB) && a.header("content-type") == Some("image/jpeg") {
            return Answer::json(
                400,
                json!({ "error": "BlobTooLarge", "message": "Too large" }),
            );
        }
        if a.is("POST", BLOB) {
            return Answer::json(200, json!({ "blob": { "$type": "blob" } }));
        }
        answer(a)
    });
    let login = rig.connect().unwrap().login;
    let said = format!("{:#}", rig.post(&login).err().unwrap());
    assert!(said.starts_with("A picture didn't arrive: "), "{said}");
    assert_eq!(rig.public(), 0);

    // Whatever can't be cleaned stays here.
    let rig = Rig::new(with_pictures(), answer);
    let said = rig.post(&rig.connect().unwrap().login).err().unwrap();
    assert!(said.to_string().contains("is broken"), "{said}");
    assert_eq!(rig.public(), 0);
}

const THREAD: &str = "/bsky.social/xrpc/app.bsky.feed.getPostThread";
const ROOT: &str = "at://did:plc:asha/app.bsky.feed.post/r0";
const OTHER: &str = "at://did:plc:other/app.bsky.feed.post/r4";

fn thread() -> serde_json::Value {
    let root = json!({"uri": ROOT, "cid": "c"});
    json!({"thread": {
        "post": {
            "uri": ROOT, "cid": "c", "author": {"did": "did:plc:asha"},
            "likeCount": 0, "repostCount": 3, "replyCount": 4, "viewCount": 10,
            "threadgate":{"record":{"hiddenReplies":["at://did:plc:hidden/app.bsky.feed.post/r1"]}}
        },
        "replies": [
            {"$type":"app.bsky.feed.defs#blockedPost"},
            {"$type":"app.bsky.feed.defs#notFoundPost"},
            {"post": {"author": {"viewer": {"muted": true}}}},
            {"post": {
                "uri": OTHER, "cid": "first", "author":{"did":"did:plc:other","handle":"reader.test"},
                "record": {"text":"Hello","createdAt":"2026-12-27T10:20:00Z",
                    "reply":{"root":root, "parent":root}}
            },"replies":[{"post":{
                "uri": "at://did:plc:asha/app.bsky.feed.post/r5", "cid":"answer",
                "author":{"did":"did:plc:asha","handle":"owner.test"},
                "record":{"text":"Hi","reply":{"root":root,"parent":{"uri":OTHER, "cid":"first"}}}
            }}]},
            {"post":{"uri":"at://did:plc:hidden/app.bsky.feed.post/r1"}}
        ]
    }})
}

#[test]
fn threads_bind_metrics_replies_and_answer_to_the_published_record() {
    let rig = super::Rig::new(case(), |a| {
        if a.is("GET", THREAD) {
            assert_eq!(a.header("authorization"), Some("Bearer SECRET-jwt"));
            assert_eq!(a.field("uri").as_deref(), Some(ROOT));
            assert_eq!(a.field("parentHeight").as_deref(), Some("0"));
            assert!(matches!(a.field("depth").as_deref(), Some("0" | "3")));
            return Answer::json(200, thread());
        }
        if a.is("POST", RECORD) && a.json()["record"]["text"] == "Thanks" {
            assert_eq!(
                a.json()["record"]["reply"],
                json!({
                    "root":{"uri":ROOT,"cid":"c"}, "parent":{"uri":OTHER,"cid":"first"}
                })
            );
        }
        answer(a)
    });
    let login = rig.connect().unwrap().login;
    let receipt = rig.post(&login).unwrap().id;
    let p = rig.publisher();
    let net = rig.net();
    let metrics = p.insights(&net, &login, &receipt).unwrap();
    assert_eq!(
        (metrics.likes, metrics.replies, metrics.shares),
        (Some(0), Some(4), Some(3))
    );
    assert_eq!((metrics.views, metrics.impressions), (Some(10), None));
    let comments = p.conversation(&net, &login, &receipt).unwrap();
    assert_eq!(comments.len(), 2);
    assert_eq!(comments[0].author, "@reader.test");
    assert_eq!(comments[0].text, "Hello");
    assert!(comments[1].own && !comments[0].own);
    let who = comments[0].id.as_str();
    assert_eq!(comments[1].parent.as_deref(), Some(who));
    assert!(
        p.respond(&net, &login, &receipt, &comments[1].id, "Hi")
            .is_err()
    );
    assert!(
        p.respond(&net, &login, &receipt, who, &"x".repeat(301))
            .is_err()
    );
    assert_eq!(rig.public(), 1);
    p.respond(&net, &login, &receipt, who, "Thanks").unwrap();
    assert_eq!(rig.public(), 2);
}

#[test]
fn edits_invalidate_review_but_keep_the_same_target_and_disabled_replies_stay_unsent() {
    use davandi_posting::platforms::bluesky::{can_reply, stable_id};
    let rig = super::Rig::new(case(), |a| {
        if a.is("GET", THREAD) {
            return Answer::json(200, thread());
        }
        answer(a)
    });
    let login = rig.connect().unwrap().login;
    let receipt = rig.post(&login).unwrap().id;
    let first = rig
        .publisher()
        .conversation(&rig.net(), &login, &receipt)
        .unwrap();
    let edited = super::Rig::new(case(), |a| {
        if a.is("GET", THREAD) {
            let mut data = thread();
            let child = &mut data["thread"]["replies"][3];
            child["post"]["cid"] = json!("edited");
            child["post"]["viewer"] = json!({"replyDisabled":true});
            data["thread"]["post"]["viewCount"] = json!(null);
            return Answer::json(200, data);
        }
        answer(a)
    });
    let net = edited.net();
    let p = edited.publisher();
    assert_eq!(p.insights(&net, &login, &receipt).unwrap().views, None);
    let second = p.conversation(&net, &login, &receipt).unwrap();
    let (old, new) = (&first[0].id, &second[0].id);
    assert!(second[1].own);
    assert_eq!(second[1].parent.as_ref(), Some(new));
    assert_ne!(old, new);
    assert_eq!(stable_id(old), stable_id(new));
    assert_eq!(stable_id(old).as_deref(), Some(OTHER));
    assert!(can_reply(old) && !can_reply(new));
    assert!(p.respond(&net, &login, &receipt, new, "Hi").is_err());
    assert_eq!(edited.public(), 0);
}

#[test]
fn mismatched_account_post_and_conversation_and_denied_reads_fail_closed() {
    let good = super::Rig::new(case(), answer);
    let login = good.connect().unwrap().login;
    let receipt = good.post(&login).unwrap().id;
    let wrong = receipt.replace(ROOT, OTHER);
    assert!(
        good.publisher()
            .insights(&good.net(), &login, &wrong)
            .is_err()
    );
    let mut unrelated = thread();
    unrelated["thread"]["replies"][3]["post"]["record"]["reply"]["root"]["uri"] = json!(OTHER);
    let mut changed = thread();
    changed["thread"]["post"]["cid"] = json!("other");
    for response in [
        Answer::json(200, unrelated),
        Answer::json(200, changed),
        Answer::json(200, json!([])),
        Answer::json(403, json!({"message":"SECRET"})),
    ] {
        let rig = super::Rig::new(case(), move |a| {
            if a.is("GET", THREAD) {
                return response.clone();
            }
            answer(a)
        });
        let error = rig
            .publisher()
            .conversation(&rig.net(), &login, &receipt)
            .unwrap_err();
        assert!(!error.to_string().contains("SECRET"));
        assert_eq!(rig.public(), 0);
    }
}
