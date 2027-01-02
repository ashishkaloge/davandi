//! Real MCP stdio, a private temporary database and synthetic destinations only.
#![cfg(debug_assertions)]

mod common;
use common::{data, mcp, mcp_with_args, sandbox};
use davandi_history::db::{Db, Status, Yes};
use serde_json::{Value, json};

#[cfg(target_os = "macos")]
#[test]
fn mcp_reads_only_assigned_keychain_problems_and_sees_recovery() {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use sha2::{Digest, Sha256};
    let dir = sandbox();
    let db = Db::open(&dir.join("davandi.db")).unwrap();
    db.set_meta(
        "post_threads_account",
        Some(r#"{"key":"one","name":"First"}"#),
    )
    .unwrap();
    db.set_meta(
        "post_threads_others",
        Some(r#"[{"key":"two","name":"Second"},{"key":"third","name":"Outside"}]"#),
    )
    .unwrap();
    db.set_meta(
        "agent_accounts",
        Some(r#"{"writer":{"threads":["one","two"]},"other":{"threads":"third"}}"#),
    )
    .unwrap();
    let ids = ["post_threads_two/two", "post_threads_third/third"]
        .map(|s| URL_SAFE_NO_PAD.encode(Sha256::digest(s)));
    db.set_meta("keychain_blocked_ids", Some(&json!(ids).to_string()))
        .unwrap();
    let read = || {
        let answer = mcp_with_args(
            &dir,
            &["--agent", "writer"],
            &[("check_account_health", json!({}))],
        );
        data(&answer[1])["data"]["accounts"].clone()
    };
    let rows = read();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["ready"], true);
    assert_eq!(rows[1]["ready"], false);
    assert_eq!(rows[1]["keychain_blocked"], true);
    assert!(rows[1]["problem"].as_str().unwrap().contains("macOS"));
    for private in ["Outside", "third", &ids[0], &ids[1]] {
        assert!(!rows.to_string().contains(private));
    }
    db.set_meta("keychain_blocked_ids", None).unwrap();
    assert_eq!(read()[1]["ready"], true);
}

#[test]
fn agent_reuses_only_assigned_content_and_plans_without_implied_approval() {
    let dir = sandbox();
    let db = Db::open(&dir.join("davandi.db")).unwrap();
    for (key, value) in [
        ("post_linkedin_account", json!({"key":"a","name":"Studio"})),
        (
            "post_linkedin_others",
            json!([{"key":"b","name":"Team"},{"key":"c","name":"Outside"}]),
        ),
        (
            "agent_accounts",
            json!({"writer":{"linkedin":["a","b"]},"other":{"linkedin":"c"}}),
        ),
        ("posting_times_a", json!([{"day":1,"at":"10:00"}])),
        ("posting_times_b", json!([{"day":1,"at":"10:00"}])),
    ] {
        db.set_meta(key, Some(&value.to_string())).unwrap();
    }
    db.set_meta("brand_b", Some("Asha Studio")).unwrap();
    db.set_meta("brand_c", Some("Someone else")).unwrap();
    let call = |profile: &str, tool: &str, args: Value| {
        mcp_with_args(&dir, &["--agent", profile], &[(tool, args)])[1].clone()
    };
    let ask = |tool: &str, args: Value| data(&call("writer", tool, args))["data"].clone();
    let rejected = |tool: &str, args: Value| {
        let r = call("writer", tool, args);
        assert!(
            r["result"]["isError"] == true || !r["error"].is_null(),
            "{r}"
        );
    };

    let rules = ask("get_posting_rules", json!({}));
    assert_eq!(rules["brands"], json!({"b":"Asha Studio"}));
    let health = ask("check_account_health", json!({}));
    assert_eq!(health["accounts"].as_array().unwrap().len(), 2);
    let item = json!({"platform":"linkedin","account":"a","name":"Signoff","text":"Studio notes"});
    assert_eq!(ask("save_snippet", item.clone()), item);
    rejected("save_snippet", item.clone());
    assert_eq!(ask("list_snippets", json!({})), json!([item]));
    assert_eq!(
        data(&call("other", "list_snippets", json!({})))["data"],
        json!([])
    );

    let content = json!({"platform":"linkedin","format":"post","account":"a","text":"An earlier publication","comments":["See the drawings"]});
    ask("save_posts", json!({"posts":[{"versions":[content]}]}));
    let original = db.posts(1).unwrap().pop().unwrap();
    let id = original.versions[0].id;
    let then = (chrono::Utc::now() - chrono::Duration::days(1)).to_rfc3339();
    db.set_approved(
        id,
        Some(Yes {
            place: "Davandi",
            at: &then,
            words: None,
            account: "a",
        }),
    )
    .unwrap();
    db.set_sent(id, None, &then).unwrap();
    db.set_status(id, Status::Sent, Some(&then), None).unwrap();
    let original = db.post_of(id).unwrap().unwrap();
    assert_eq!(
        ask("list_posts", json!({"query":"DRAWINGS"}))[0]["id"],
        original.id
    );
    assert_eq!(
        data(&call("other", "list_posts", json!({"query":"drawings"})))["data"],
        json!([])
    );

    let request = |keys: Value, copies: u32| json!({"version_id":id,"revision":original.revision,"accounts":keys,"copies":copies});
    for bad in [
        request(json!(["a", "c"]), 1),
        request(json!(["a", "a"]), 1),
        request(json!(["a"]), 13),
        json!({"version_id":id,"revision":original.revision+1}),
    ] {
        rejected("reuse_post", bad);
    }
    assert_eq!(db.posts(20).unwrap().len(), 1);
    let made = ask("reuse_post", request(json!(["a", "b"]), 2));
    assert_eq!(made.as_array().unwrap().len(), 4);
    for post in made.as_array().unwrap() {
        let v = &post["versions"][0];
        assert_ne!(v["id"], id);
        assert_eq!(v["status"], "draft");
        assert_eq!(v["approved"], false);
        for field in ["sent_at", "url", "approved_in", "approved_at", "due_at"] {
            assert!(v[field].is_null());
        }
        assert_eq!(v["comments"], content["comments"]);
    }
    assert_eq!(
        db.post_of(id).unwrap().unwrap().versions[0].status,
        Status::Sent
    );
    let checks = ask(
        "check_duplicates",
        json!({"platform":"linkedin","account":"a","text":content["text"]}),
    );
    assert_eq!(checks["matches"][0]["similarity"], "same");

    let selection =
        json!({"version_ids":[made[0]["versions"][0]["id"],made[2]["versions"][0]["id"]]});
    let preview = ask("suggest_schedule", selection);
    assert_eq!(preview["plans"].as_array().unwrap().len(), 2);
    let mut changed = preview.clone();
    changed["plans"][1]["account"] = json!("a");
    rejected(
        "schedule_posts",
        json!({"reviewed_plan":changed,"user_approval":"yes"}),
    );
    assert_eq!(
        db.posts(10)
            .unwrap()
            .iter()
            .filter(|p| p.versions[0].status == Status::Draft)
            .count(),
        4
    );

    let result = ask("schedule_posts", json!({"reviewed_plan":preview}));
    assert_eq!(result["posts"].as_array().unwrap().len(), 2);
    for post in result["posts"].as_array().unwrap() {
        assert_eq!(post["versions"][0]["status"], "waiting");
    }
    rejected(
        "schedule_posts",
        json!({"reviewed_plan":preview,"user_approval":"yes"}),
    );
    assert!(ask("get_performance_report", json!({}))["accounts"].is_array());
}

#[test]
fn media_can_be_reused_without_uploading_again_or_crossing_grants() {
    let dir = sandbox();
    let db = Db::open(&dir.join("davandi.db")).unwrap();
    db.set_meta(
        "post_linkedin_account",
        Some(r#"{"key":"a","name":"Studio"}"#),
    )
    .unwrap();
    db.set_meta(
        "post_linkedin_others",
        Some(r#"[{"key":"b","name":"Team"}]"#),
    )
    .unwrap();
    db.set_meta(
        "agent_accounts",
        Some(r#"{"writer":{"linkedin":"a"},"other":{"linkedin":"b"}}"#),
    )
    .unwrap();
    let files = dir.join("posts/media");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("test.jpg"), b"\xff\xd8\xffexample").unwrap();
    let save = |profile: &str, attachment: Value| {
        let mut version = json!({"platform":"linkedin","format":"post","text":"A studio print"});
        version
            .as_object_mut()
            .unwrap()
            .extend(attachment.as_object().unwrap().clone());
        let input = json!({"posts":[{"versions":[version]}]});
        let replies = mcp_with_args(&dir, &["--agent", profile], &[("save_posts", input)]);
        data(&replies[1])["data"]["posts"][0].clone()
    };
    let original = save("writer", json!({"media":"test.jpg"}));
    let source = json!({"media_version_id":original["versions"][0]["version_id"]});
    assert!(save("other", source.clone())["not_saved"].is_string());
    assert!(save("writer", source)["post_id"].is_number());
    let posts = db.posts(10).unwrap();
    assert_eq!(posts.len(), 2);
    let attachment = |i: usize| posts[i].versions[0].draft.media.as_deref().unwrap();
    assert_eq!(attachment(0), attachment(1));
    assert_eq!(std::fs::read_dir(dir.join("media")).unwrap().count(), 1);
}

#[test]
fn an_agents_new_words_keep_the_account_and_the_pictures() {
    let dir = sandbox();
    let db = Db::open(&dir.join("davandi.db")).unwrap();
    for (key, value) in [
        ("post_threads_account", json!({"key":"a","name":"Studio"})),
        ("post_threads_others", json!([{"key":"b","name":"Team"}])),
    ] {
        db.set_meta(key, Some(&value.to_string())).unwrap();
    }
    let files = dir.join("posts/media");
    std::fs::create_dir_all(&files).unwrap();
    for name in ["one.jpg", "two.jpg", "three.jpg"] {
        let bytes = [b"\xff\xd8\xff", name.as_bytes()].concat();
        std::fs::write(files.join(name), bytes).unwrap();
    }
    std::fs::write(files.join("big.jpg"), {
        let mut bytes = b"\xff\xd8\xff".to_vec();
        bytes.resize(2_000_001, 0);
        bytes
    })
    .unwrap();
    let save = |post: Value, version: Value| {
        let mut post = post;
        post["versions"] = json!([version]);
        let calls = [("save_posts", json!({ "posts": [post] }))];
        data(&mcp(&dir, &calls)[1])["data"]["posts"][0].clone()
    };
    let version = |more: Value| {
        let mut v = json!({ "platform": "bluesky", "format": "post", "text": "A print" });
        v.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        v
    };
    let first = save(
        json!({}),
        version(json!({
            "media": "one.jpg", "alt": "A blue print",
            "more_pictures": [{ "media": "two.jpg", "alt": "Its back" }]
        })),
    );
    let id = first["post_id"].as_i64().unwrap();
    let edit = |id: i64, more: Value| {
        let revision = db.post(id).unwrap().unwrap().revision;
        let saved = save(
            json!({ "post_id": id, "revision": revision }),
            version(more),
        );
        assert!(saved["not_saved"].is_null(), "{saved}");
        db.post(id).unwrap().unwrap().versions[0].draft.clone()
    };
    let before = db.post(id).unwrap().unwrap().versions[0].draft.clone();
    assert_eq!(before.extra.alt, "A blue print");
    assert_eq!(before.extra.more_pictures[0].alt, "Its back");

    let after = edit(id, json!({ "text": "Better words" }));
    assert_eq!(after.text, "Better words");
    assert_eq!((&after.media, &after.extra), (&before.media, &before.extra));

    // Another first picture shows something else. The second one is still what it was.
    let after = edit(id, json!({ "media": "three.jpg" }));
    assert_ne!(after.media, before.media);
    assert_eq!(after.extra.alt, "");
    assert_eq!(after.extra.more_pictures, before.extra.more_pictures);
    assert!(
        edit(id, json!({ "more_pictures": [] }))
            .extra
            .more_pictures
            .is_empty()
    );

    // The same for a picture that the platform fetches, and for the account.
    let at = "https://example.com/print.jpg";
    let first = save(
        json!({}),
        version(json!({ "platform": "threads", "account": "b", "image_url": at, "alt": "Blue" })),
    );
    let id = first["post_id"].as_i64().unwrap();
    let after = edit(id, json!({ "platform": "threads", "text": "Better words" }));
    assert_eq!(after.text, "Better words");
    assert_eq!(after.account, "b");
    assert_eq!((&*after.image_url, &*after.extra.alt), (at, "Blue"));
    let after = edit(id, json!({ "platform": "threads", "image_url": "" }));
    assert_eq!((&*after.image_url, &*after.extra.alt), ("", ""));

    let refused = save(json!({}), version(json!({ "media": "big.jpg" })));
    assert_eq!(
        refused["not_saved"],
        "This picture is 2.1 MB and Bluesky takes 2 MB."
    );
}
