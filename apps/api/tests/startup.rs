//! Check the actual CLI and MCP transport using temporary, isolated data.
#![cfg(debug_assertions)]
mod common;

use common::{Davandi, data, mcp, mcp_with_args, sandbox};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

#[test]
fn discovery_leaves_an_unconfigured_installation_alone() {
    let dir = sandbox();
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port().to_string();
    drop(socket);
    let answers = mcp_with_args(
        &dir,
        &["--start-on-use", &port],
        &[("get_posting_rules", json!({}))],
    );
    assert!(answers[0]["result"]["tools"].is_array());
    assert!(
        answers[1]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("set up its data")
    );
    assert!(!dir.join("davandi.db").exists());
}

/// Otherwise the one that still runs would send posts that it can't read whole.
#[test]
fn an_agent_never_updates_the_data_under_a_davandi_from_before() {
    let dir = sandbox();
    let file = dir.join("davandi.db");
    // Data of an earlier version, as small as it can be.
    std::fs::write(&file, b"").unwrap();
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port().to_string();
    let status =
        json!({ "program": env!("CARGO_BIN_EXE_davandi"), "data_file": &file }).to_string();
    let running = std::thread::spawn(move || {
        let (mut call, _) = socket.accept().unwrap();
        let _ = call.read(&mut [0; 4096]).unwrap();
        let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close";
        write!(
            call,
            "{head}\r\ncontent-length: {}\r\n\r\n{status}",
            status.len()
        )
        .unwrap();
    });
    let first = mcp_with_args(
        &dir,
        &["--start-on-use", &port],
        &[("get_posting_rules", json!({}))],
    );
    running.join().unwrap();
    let calls = [
        ("get_posting_rules", json!({})),
        ("save_posts", json!({ "posts": [] })),
        ("get_overview", json!({})),
        ("get_performance_report", json!({})),
        ("read_inbox", json!({ "version_id": 1 })),
    ];
    let alone = mcp_with_args(&dir, &["--agent", "studio"], &calls);
    for reply in first[1..].iter().chain(&alone[1..]) {
        assert!(reply.to_string().contains("Davandi was updated"), "{reply}");
    }
    assert_eq!(std::fs::metadata(&file).unwrap().len(), 0);
}

#[test]
fn setup_guides_are_local_and_cannot_operate_accounts() {
    let dir = sandbox();
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port().to_string();
    let guide = "get_setup_guide";
    // Each guide has to name what the user is looking for on the platform's own page.
    let known = [
        ("linkedin", "w_member_social"),
        ("linkedin_page", "w_organization_social"),
        ("threads", "threads_content_publish"),
        ("bluesky", "app-passwords"),
        ("instagram", "instagram_content_publish"),
        ("facebook", "pages_manage_posts"),
        ("x", "Native App"),
        ("github", "Administration"),
        ("youtube", "Connect a channel"),
    ];
    let mut asked = vec![(guide, json!({}))];
    asked.extend(known.map(|(platform, _)| (guide, json!({ "platform": platform }))));
    let refused = asked.len() + 1;
    asked.extend([
        (guide, json!({"platform":"threads", "token":"synthetic"})),
        (guide, json!({"platform":"linkedin", "action":"create"})),
        (guide, json!({"platform":"synthetic"})),
        (guide, json!({"synthetic":"value"})),
        ("create_business_account", json!({})),
        ("connect_account", json!({})),
    ]);
    let replies = mcp_with_args(&dir, &["--start-on-use", &port], &asked);
    let tools = replies[0]["result"]["tools"].as_array().unwrap();
    let setup = tools.iter().find(|t| t["name"] == guide).unwrap();
    assert_eq!(setup["annotations"]["readOnlyHint"], true);
    assert_eq!(setup["annotations"]["openWorldHint"], false);
    assert_eq!(setup["inputSchema"]["additionalProperties"], false);
    for reply in &replies[1..refused] {
        let info = data(reply);
        assert!(info["policy"].as_str().unwrap().contains("Never create"));
        assert!(info["screenshots"].as_str().unwrap().contains("Hide"));
        assert!(
            info["finish"]
                .as_str()
                .unwrap()
                .contains("Never send a test post")
        );
    }
    for (reply, (platform, word)) in replies[2..].iter().zip(known) {
        let steps = data(reply)["steps"].to_string();
        assert!(steps.contains(word), "{platform}: {steps}");
    }
    for reply in &replies[refused..] {
        assert!(reply["error"].is_object() || reply["result"]["isError"] == true);
        assert!(!reply.to_string().contains("synthetic"));
    }
    assert!(!dir.join("davandi.db").exists());
}

#[test]
fn tools_reuse_only_the_selected_installation() {
    let dir = sandbox();
    let app = Davandi::start(&dir, &[]);
    app.wait_for(|_| true);
    let port = app.url.rsplit(':').next().unwrap();
    let args = ["--agent", "studio", "--start-on-use", port];
    let calls = [("get_posting_rules", json!({}))];
    let other = sandbox();
    let wrong = mcp_with_args(&other, &args, &calls);
    assert!(
        wrong[1]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("different Davandi")
    );
    assert!(!other.join("davandi.db").exists());
    let rules = mcp_with_args(&dir, &args, &calls);
    assert_eq!(data(&rules[1])["data"]["davandi_is_running"], true);
    assert!(
        data(&rules[1])["data"]["rules"][0]
            .as_str()
            .unwrap()
            .contains("Guide only")
    );
    let mut command = Command::new(env!("CARGO_BIN_EXE_davandi"));
    command
        .env("DAVANDI_DATA_DIR", &dir)
        .env("DAVANDI_TEST_STORE", "1");
    assert!(
        command
            .args(["--port", port, "start"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(app.json("/api/status")["version"].is_string());
}

#[test]
fn the_skill_is_offered_until_the_user_answers() {
    let dir = sandbox();
    let app = Davandi::start(&dir, &[]);
    app.wait_for(|_| true);
    let files = [".claude", ".agents"].map(|f| dir.join(f).join("skills/davandi/SKILL.md"));
    let rules = || ("get_posting_rules", json!({}));
    let answer = |wanted: bool| ("set_up_skill", json!({ "wanted": wanted }));
    let offer = |reply: &serde_json::Value| data(reply)["data"]["skill_offer"].clone();

    // Offering it, or an answer that isn't one, writes nothing.
    let asked = mcp(&dir, &[rules(), ("set_up_skill", json!({})), rules()]);
    assert!(offer(&asked[1]).as_str().unwrap().contains("set_up_skill"));
    assert!(asked[2]["error"].is_object() || asked[2]["result"]["isError"] == true);
    assert!(offer(&asked[3]).is_string());
    assert!(files.iter().all(|f| !f.exists()));

    // A no holds in the next conversation too.
    mcp(&dir, &[answer(false)]);
    assert!(offer(&mcp(&dir, &[rules()])[1]).is_null());
    assert!(files.iter().all(|f| !f.exists()));

    // A later yes gives it to both agents, and what the user then changes stays.
    let added = mcp(&dir, &[answer(true), rules()]);
    assert!(
        data(&added[1])["data"][0]
            .as_str()
            .unwrap()
            .contains("Claude")
    );
    assert!(offer(&added[2]).is_null());
    assert!(files.iter().all(|f| f.exists()));
    std::fs::write(&files[0], "mine").unwrap();
    mcp(&dir, &[answer(true)]);
    assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), "mine");
}

#[test]
fn a_second_dispatcher_cannot_claim_the_same_folder_on_another_port() {
    let dir = sandbox();
    let app = Davandi::start(&dir, &[]);
    app.wait_for(|_| true);
    let running = || {
        std::fs::File::options()
            .write(true)
            .open(dir.join("davandi.lock"))
            .unwrap()
            .try_lock()
    };
    assert!(matches!(running(), Err(std::fs::TryLockError::WouldBlock)));
    drop(app);
    assert!(running().is_ok());
}
