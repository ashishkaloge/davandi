//! Every platform that Davandi posts to passes the same checks, against a stand-in on this
//! computer. Nothing here can reach a real account. A platform brings one file, with how its real
//! counterpart answers. See `docs/adding-a-platform.md`.

mod bluesky;
mod facebook;
mod instagram;
mod linkedin;
mod stand_in;
mod threads;
mod x;
mod youtube;

use chrono::{DateTime, Utc};
use davandi_history::db::Draft;
use davandi_posting::net::{Held, Net, SignedOut};
use davandi_posting::platforms::{self, Connected, Files, Given};
use serde_json::json;
use stand_in::{Answer, Asked, StandIn};
use std::path::PathBuf;

/// What a platform's file tells the checks.
pub struct Case {
    pub id: &'static str,
    /// What the user gives. Every secret in it holds the word SECRET, so that a leak shows.
    pub given: Given<'static>,
    /// How the real platform answers when all is well.
    pub answer: fn(&Asked) -> Answer,
    /// Whether this request is the one that makes a post or a comment public.
    pub publishes: fn(&Asked) -> bool,
    /// The words that this public request, or one before it, carried.
    pub words: fn(&Asked) -> Option<String>,
    pub name: &'static str,
    pub url: &'static str,
    pub draft: Draft,
}

const CASES: &[fn() -> Case] = &[
    linkedin::case,
    threads::case,
    x::case,
    bluesky::case,
    youtube::case,
    instagram::case,
    facebook::case,
];

fn now() -> DateTime<Utc> {
    "2026-12-27T10:00:00Z".parse().unwrap()
}

fn text_post(platform: &str) -> Draft {
    Draft {
        platform: platform.into(),
        format: "post".into(),
        text: "Hello & welcome 🚀".into(),
        ..Default::default()
    }
}

/// A small file in the folder for temporary ones, with the draft's name for it at the end.
fn a_file(name: &str) -> PathBuf {
    // Several tests upload for the same platform concurrently. A shared path lets
    // another test truncate the file between opening it and reading its bytes.
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("davandi-{}-{id}-{name}", std::process::id()));
    std::fs::write(&path, format!("This plays the part of {name}")).unwrap();
    path
}

struct Rig {
    case: Case,
    server: StandIn,
    files: Files,
}

impl Drop for Rig {
    fn drop(&mut self) {
        for file in self.files.attached.iter().chain(&self.files.cover) {
            let _ = std::fs::remove_file(file);
        }
    }
}

impl Rig {
    fn new(case: Case, answer: impl Fn(&Asked) -> Answer + Send + 'static) -> Self {
        Self {
            files: Files::of(&case.draft, |name| Some(a_file(name))).unwrap(),
            server: StandIn::start(answer),
            case,
        }
    }
    fn platform(&self) -> &'static platforms::Platform {
        platforms::find(self.case.id).unwrap()
    }
    fn publisher(&self) -> &'static dyn platforms::Publisher {
        self.platform().publisher.unwrap()
    }
    fn net(&self) -> Net<'_> {
        Net::stand_in(self.platform(), &self.server.url)
    }
    fn connect(&self) -> anyhow::Result<Connected> {
        self.publisher()
            .connect(&self.net(), &self.case.given, now())
    }
    fn post(&self, login: &str) -> anyhow::Result<davandi_posting::Sent> {
        self.post_if(login, &|| Ok(()))
    }
    fn post_if(
        &self,
        login: &str,
        may: &dyn Fn() -> anyhow::Result<()>,
    ) -> anyhow::Result<davandi_posting::Sent> {
        let net = self.net().asking(may);
        self.publisher()
            .post(&net, login, &self.case.draft, &self.files)
    }
    /// How often something became public.
    fn public(&self) -> usize {
        self.server
            .asked()
            .iter()
            .filter(|a| (self.case.publishes)(a))
            .count()
    }
}

#[test]
fn a_post_whose_file_is_gone_never_goes_out_without_it() {
    let draft = linkedin::case().draft;
    for find in [
        |_: &str| None,
        |_: &str| Some(PathBuf::from("/nowhere/at/all")),
    ] {
        let said = Files::of(&draft, find).unwrap_err().to_string();
        assert!(said.contains("nothing went out"), "{said}");
    }
    assert!(
        Files::of(&text_post("x"), |_| None)
            .unwrap()
            .attached
            .is_empty()
    );
}

#[test]
fn every_platform_that_posts_is_checked_here() {
    let checked: Vec<_> = CASES.iter().map(|c| c().id).collect();
    for p in platforms::ALL.iter().filter(|p| p.publisher.is_some()) {
        assert!(checked.contains(&p.id), "{} has no stand-in", p.name);
    }
}

#[test]
fn connects_posts_once_and_comments_in_order() {
    for case in CASES {
        let case = case();
        let (id, answer) = (case.id, case.answer);
        let rig = Rig::new(case, answer);
        let c = rig.connect().unwrap_or_else(|e| panic!("{id}: {e:#}"));
        assert_eq!(c.account.name, rig.case.name, "{id}");
        assert!(
            !c.account.key.is_empty() && c.account.key != c.account.name,
            "{id}"
        );
        let shown = serde_json::to_string(&c.account).unwrap();
        assert!(!shown.contains("SECRET"), "{id} shows its login: {shown}");
        assert_eq!(rig.public(), 0, "{id} published something to connect");

        let format = davandi_posting::formats::find(id, &rig.case.draft.format).unwrap();
        assert!(
            format.shown && format.problems(&rig.case.draft).is_empty(),
            "{id}"
        );
        let sent = rig.post(&c.login).unwrap_or_else(|e| panic!("{id}: {e:#}"));
        assert_eq!(sent.url.as_deref(), Some(rig.case.url), "{id}");
        assert_eq!(rig.public(), 1, "{id}");
        let mut after = sent.id;
        let comments = &["First & last", "Second"][..format.comments.min(2)];
        for text in comments {
            after = rig
                .publisher()
                .comment(&rig.net(), &c.login, &after, text)
                .unwrap_or_else(|e| panic!("{id}: {e:#}"));
        }
        assert_eq!(rig.public(), 1 + comments.len(), "{id}");
        let words: Vec<_> = rig
            .server
            .asked()
            .iter()
            .filter_map(rig.case.words)
            .collect();
        assert_eq!(words[0], rig.case.draft.text, "{id}");
        assert_eq!(words[1..], *comments, "{id}");
    }
}

/// An upload takes time, and the user can pause or disconnect meanwhile.
#[test]
fn asks_once_more_right_before_it_becomes_public() {
    for case in CASES {
        let case = case();
        let (id, answer) = (case.id, case.answer);
        let rig = Rig::new(case, answer);
        let login = rig.connect().unwrap().login;
        let at = std::cell::Cell::new(None);
        let count = || rig.server.asked().len();
        let held = rig.post_if(&login, &|| {
            at.set(Some(count()));
            anyhow::bail!("Paused meanwhile.")
        });
        assert!(held.err().unwrap().is::<Held>(), "{id}");
        assert_eq!(at.take(), Some(count()), "{id} went on after it");
        assert_eq!(rig.public(), 0, "{id}");

        rig.post_if(&login, &|| {
            at.set(at.get().or(Some(count())));
            Ok(())
        })
        .unwrap_or_else(|e| panic!("{id}: {e:#}"));
        let next = &rig.server.asked()[at.get().unwrap()];
        assert!((rig.case.publishes)(next), "{id}: {}", next.path);
    }
}

/// Whatever goes wrong, the user learns what to do, and never sees a part of a login.
#[test]
fn says_what_went_wrong_without_the_login() {
    let long = "x".repeat(9000);
    let echo = json!({ "message": "SECRET", "error": { "message": long, "code": 190 } });
    for case in CASES {
        let case = case();
        let (id, answer) = (case.id, case.answer);
        let good = Rig::new(case, answer);
        let login = good.connect().unwrap().login;
        let broken: [(&str, Answer); 5] = [
            ("a dead login", Answer::json(401, json!({}))),
            ("too fast", Answer::json(429, json!({}))),
            ("their fault", Answer::json(503, json!({}))),
            ("no JSON", Answer::text(200, "<html>")),
            ("no answer", Answer::HangUp),
        ];
        for (what, bad) in broken {
            let case = CASES.iter().map(|c| c()).find(|c| c.id == id).unwrap();
            let rig = Rig::new(case, move |_| bad.clone());
            let e = rig.post(&login).err();
            let e = e.unwrap_or_else(|| panic!("{id} called it posted after {what}"));
            let said = format!("{e:#}");
            assert!(
                !said.contains("SECRET") && !said.contains("127.0.0.1"),
                "{id}: {said}"
            );
            assert!(said.len() < 400, "{id}: {said}");
            assert_eq!(
                e.is::<SignedOut>(),
                what == "a dead login",
                "{id}, {what}: {said}"
            );
            if ["their fault", "no JSON", "no answer"].contains(&what) {
                let clear = said.contains("Look there") || said.contains("Nothing went out");
                assert!(clear, "{id}, {what}: {said}");
            }
            assert!(rig.connect().is_err(), "{id} connected in spite of {what}");
        }
        let case = CASES.iter().map(|c| c()).find(|c| c.id == id).unwrap();
        let echo = echo.clone();
        let rig = Rig::new(case, move |_| Answer::json(400, echo.clone()));
        let said = format!("{:#}", rig.connect().err().unwrap());
        assert!(said.len() < 400, "{id}: {said}");
    }
}

#[test]
fn reaches_only_the_addresses_it_named() {
    for p in platforms::ALL {
        for url in [
            "https://example.com/",
            "http://api.x.com/",
            "https://api.x.com.example.com/",
            "https://user@example.com/",
            "file:///etc/passwd",
        ] {
            let e = Net::new(p).get(url).send().err().unwrap().to_string();
            assert!(e.contains("so it stopped"), "{url}: {e}");
        }
        for h in p.hosts {
            let e = Net::new(p).get(&format!("https://{h}@example.com/")).send();
            assert!(e.err().unwrap().to_string().contains("so it stopped"));
        }
    }
}

#[test]
fn renews_a_login_before_it_ends() {
    for case in CASES {
        let case = case();
        let (id, answer) = (case.id, case.answer);
        let rig = Rig::new(case, answer);
        let first = rig.connect().unwrap();
        let Some(at) = first.account.renew_at else {
            continue;
        };
        assert!(first.account.ends_at.is_none_or(|end| at < end), "{id}");
        let next = rig
            .publisher()
            .renew(&rig.net(), &first.login, &first.account, at)
            .unwrap_or_else(|e| panic!("{id}: {e:#}"));
        assert_ne!(next.login, first.login, "{id}");
        assert_eq!(next.account.name, first.account.name, "{id}");
        assert!(
            next.account.key == first.account.key,
            "{id} changed identity on renewal"
        );
        assert!(next.account.renew_at.unwrap() > at, "{id}");
        assert_eq!(rig.public(), 0, "{id}");
        let sent = rig.post(&next.login).unwrap();
        assert!(!sent.id.is_empty());
        let last = rig.server.asked().pop().unwrap();
        assert!(
            !last.everything().contains("SECRET-1"),
            "{id} still uses the old login"
        );
    }
}
