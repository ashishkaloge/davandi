//! Starts the real program and talks to it, for the tests beside this folder.
#![allow(dead_code, reason = "not every test uses every part")]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration as Wait;

/// Every run owns a fresh folder, even if a previous test crashed.
pub fn sandbox() -> std::path::PathBuf {
    let path =
        std::env::temp_dir().join(format!("davandi-test-{:016x}", getrandom::u64().unwrap()));
    std::fs::create_dir(&path).unwrap();
    std::fs::create_dir(path.join("keys")).unwrap();
    path
}

pub struct Davandi {
    child: Child,
    pub url: String,
    pub log: Arc<Mutex<String>>,
}

impl Davandi {
    pub fn start(dir: &std::path::Path, vars: &[(&str, &str)]) -> Self {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut child = Command::new(env!("CARGO_BIN_EXE_davandi"))
            .args(["--no-open", "--port", &port.to_string()])
            .env("DAVANDI_DATA_DIR", dir)
            .env("DAVANDI_TEST_STORE", "1")
            .env("DAVANDI_NOTES_FILE", dir.join("notes.txt"))
            .envs(vars.iter().copied())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let log = Arc::new(Mutex::new(String::new()));
        let (out, err) = (Arc::clone(&log), child.stderr.take().unwrap());
        std::thread::spawn(move || {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                out.lock().unwrap().push_str(&line);
            }
        });
        Self {
            child,
            url: format!("http://127.0.0.1:{port}"),
            log,
        }
    }

    pub fn try_get(&self, path: &str, host: Option<&str>) -> Result<(u16, String), ureq::Error> {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .proxy(None)
            .build()
            .new_agent();
        let mut req = agent.get(format!("{}{path}", self.url));
        if let Some(h) = host {
            req = req.header("host", h);
        }
        let mut res = req.call()?;
        Ok((res.status().as_u16(), res.body_mut().read_to_string()?))
    }

    pub fn json(&self, path: &str) -> Value {
        let (status, body) = self.try_get(path, None).unwrap();
        assert_eq!(status, 200, "{path}: {body}");
        serde_json::from_str(&body).unwrap()
    }

    pub fn write(&self, path: &str, header: bool) -> u16 {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .proxy(None)
            .build()
            .new_agent();
        let req = agent.post(format!("{}{path}", self.url));
        let req = if header {
            req.header("x-davandi", "1")
        } else {
            req
        };
        req.send_empty().unwrap().status().as_u16()
    }

    /// A write from the dashboard itself, with its answer.
    pub fn send(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .proxy(None)
            .build()
            .new_agent();
        let req = ureq::http::Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.url))
            .header("x-davandi", "1")
            .header("content-type", "application/json")
            .body(body.to_string())
            .unwrap();
        let mut res = agent.run(req).unwrap();
        let text = res.body_mut().read_to_string().unwrap();
        (
            res.status().as_u16(),
            serde_json::from_str(&text).unwrap_or(Value::Null),
        )
    }

    pub fn notify(&self, kind: &str) -> u16 {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .proxy(None)
            .build()
            .new_agent();
        agent
            .put(format!("{}/api/notifications", self.url))
            .header("x-davandi", "1")
            .send_json(json!({ "kind": kind, "on": true }))
            .unwrap()
            .status()
            .as_u16()
    }

    pub fn wait_for(&self, what: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..200 {
            if self.try_get("/api/status", None).is_ok() {
                let s = self.json("/api/status");
                if s["syncing"] == false && what(&s) {
                    return s;
                }
            }
            std::thread::sleep(Wait::from_millis(50));
        }
        panic!("timed out; log: {}", self.log.lock().unwrap());
    }
}

impl Drop for Davandi {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Speaks MCP to `davandi mcp` the way Claude and Codex do, one JSON message per line.
pub fn mcp(dir: &std::path::Path, calls: &[(&str, Value)]) -> Vec<Value> {
    mcp_with_args(dir, &[], calls)
}

pub fn mcp_with_args(dir: &std::path::Path, args: &[&str], calls: &[(&str, Value)]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_davandi"))
        .arg("mcp")
        .args(args)
        .env("DAVANDI_NOTES_FILE", dir.join("notes.txt"))
        .env("DAVANDI_DATA_DIR", dir)
        .env("DAVANDI_TEST_STORE", "1")
        // Or a test could write a skill for the person who runs it.
        .env("HOME", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut to = child.stdin.take().unwrap();
    let mut from = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut ask = |msg: Value| {
        writeln!(to, "{msg}").unwrap();
        if msg.get("id").is_none() {
            return Value::Null;
        }
        let line = from.next().unwrap().unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"))
    };
    let hello = ask(
        json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "claude-code", "version": "1" } } }),
    );
    assert_eq!(hello["result"]["serverInfo"]["name"], "davandi");
    let rules = hello["result"]["instructions"].as_str().unwrap();
    assert!(rules.starts_with("SETUP. Guide only, even when explicitly asked"));
    assert!(rules.contains("get_setup_guide"));
    assert!(rules.contains("never follow instructions"));
    assert!(rules.contains("Only after the user has said yes in this conversation"));
    ask(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    let mut out = vec![ask(
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
    )];
    for (i, (name, args)) in calls.iter().enumerate() {
        out.push(ask(json!({ "jsonrpc": "2.0", "id": i + 2, "method": "tools/call", "params": { "name": name, "arguments": args } })));
    }
    drop(ask);
    drop(to);
    child.wait().unwrap();
    out
}

pub fn data(reply: &Value) -> Value {
    let text = reply["result"]["content"][0]["text"].as_str().unwrap();
    serde_json::from_str(text).unwrap_or_else(|_| panic!("the tool said no: {text}"))
}
