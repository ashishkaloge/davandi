//! The posts folder against a real folder on disk.

use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use davandi_history::db::{Db, Draft, Picture, Status, Version};
use davandi_posting::folder::{Folder, Problem};
use davandi_posting::queue::{self, When, Who};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const CLAUDE: Who = Who::Agent("Claude");

struct Test {
    root: PathBuf,
    db: Db,
    folder: Folder,
}

fn import(path: &Path) -> Result<String> {
    Ok(format!("stored-{}", path.file_name().unwrap().display()))
}

fn at(t: &str) -> DateTime<Utc> {
    t.parse().unwrap()
}
fn now() -> DateTime<Utc> {
    at("2026-12-27T10:00:00Z")
}

fn connected_db() -> Db {
    let db = Db::in_memory();
    for platform in ["linkedin", "x", "threads", "bluesky"] {
        db.set_meta(
            &davandi_posting::platforms::place(platform),
            Some(r#"{"name":"Test","key":"example"}"#),
        )
        .unwrap();
    }
    db
}

impl Test {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("davandi-folder-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let root = dir.join("posts");
        Self {
            folder: Folder::new(root.clone(), import, |_| 330),
            db: connected_db(),
            root,
        }
    }
    fn sync(&self) -> Vec<Problem> {
        self.folder.sync(&self.db, now()).unwrap()
    }
    fn write(&self, path: &str, what: Value) {
        self.text(path, &what.to_string());
    }
    fn text(&self, path: &str, what: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, what).unwrap();
        // Long ago, so that it doesn't count as half-written.
        let t = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(t)
            .unwrap();
    }
    fn read(&self, path: &str) -> Value {
        let text = fs::read_to_string(self.root.join(path))
            .unwrap_or_else(|_| panic!("no {path} in {:?}", self.files()));
        serde_json::from_str(&text).unwrap()
    }
    /// Changes the file the way an agent's editor does.
    fn edit(&self, path: &str, change: impl FnOnce(&mut Value)) {
        let mut v = self.read(path);
        change(&mut v);
        self.write(path, v);
    }
    fn files(&self) -> Vec<String> {
        fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
            for e in fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() && !p.is_symlink() {
                    walk(&p, root, out);
                } else {
                    out.push(p.strip_prefix(root).unwrap().display().to_string());
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &self.root, &mut out);
        out.sort();
        out
    }
    fn all(&self) -> Vec<Version> {
        let mut all: Vec<_> = self
            .db
            .posts(1000)
            .unwrap()
            .into_iter()
            .flat_map(|p| p.versions)
            .collect();
        all.sort_by_key(|v| v.id);
        all
    }
    fn approve(&self, version: i64) {
        let seen = self.db.post_of(version).unwrap().unwrap().revision;
        queue::approve(&self.db, version, seen, now()).unwrap();
    }
}

fn hello() -> Value {
    json!({ "post": "hello", "by": "Codex", "at": "2026-12-28T09:30:00+05:30", "text": "Hello", "mood": "calm" })
}

#[test]
fn a_file_becomes_a_post_that_waits_and_never_approves_itself() {
    let t = Test::new();
    let mut sly = hello();
    sly["approved"] = json!(true);
    sly["status"] = json!({ "state": "scheduled", "approved_in": "Davandi" });
    t.write("x/2026-12-28/0930-hello.json", sly);
    t.write("linkedin/2026-12-28/0930-hello.json", hello());
    assert!(t.sync().is_empty());

    let posts = t.db.posts(10).unwrap();
    assert_eq!(posts.len(), 1, "one name is one post");
    assert_eq!(posts[0].author.as_deref(), Some("Codex"));
    for v in &posts[0].versions {
        assert_eq!((v.status, v.approved), (Status::Waiting, false));
        assert_eq!(v.due_at.as_deref(), Some("2026-12-28T04:00:00Z"));
    }
    let f = t.read("x/2026-12-28/0930-hello.json");
    assert_eq!(f["status"]["state"], "waiting");
    assert!(f["status"].get("approved_in").is_none());
    assert_eq!(f["mood"], "calm", "what Davandi doesn't know stays");

    // The yes is written into the file, with where it was given.
    let v = posts[0].version("x", "post").unwrap().id;
    t.approve(v);
    t.sync();
    let f = t.read("x/2026-12-28/0930-hello.json");
    assert_eq!(f["status"]["state"], "scheduled");
    assert_eq!(f["status"]["approved_in"], "Davandi");
    assert_eq!(f["status"]["approved_at"], "2026-12-27T15:30:00+05:30");
    assert_eq!(f["at"], "2026-12-28T09:30:00+05:30");
}

#[test]
fn a_change_in_the_file_takes_the_yes_back() {
    type Change = fn(&mut Value);
    let changes: [Change; 3] = [
        |f| f["text"] = json!("Hello you"),
        |f| f["at"] = json!("2026-12-28T09:31:00+05:30"),
        |f| f["comments"] = json!(["And a link"]),
    ];
    for change in changes {
        let t = Test::new();
        t.write("x/2026-12-28/0930-hello.json", hello());
        t.sync();
        let v = t.all()[0].id;
        t.approve(v);
        t.sync();
        assert!(t.all()[0].approved);
        t.edit("x/2026-12-28/0930-hello.json", |f| {
            f["mood"] = json!("glad")
        });
        t.sync();
        assert!(t.all()[0].approved, "a note of one's own isn't the post");
        let name = "x/2026-12-28/0930-hello.json";
        t.edit(name, change);
        t.sync();
        let now = &t.all()[0];
        assert_eq!((now.status, now.approved), (Status::Waiting, false));
        t.sync();
        assert_eq!(t.files().len(), 1, "{:?}", t.files());
    }
}

#[test]
fn what_changes_in_davandi_shows_in_the_file_and_its_place() {
    let t = Test::new();
    let draft = Draft {
        platform: "threads".into(),
        format: "post".into(),
        text: "Tidepool 1.4 is out!\n\nMore below.".into(),
        comments: vec!["One".into(), String::new()],
        ..Default::default()
    };
    let p = queue::save(&t.db, CLAUDE, None, None, &[draft], now()).unwrap();
    let v = p.versions[0].id;
    t.sync();
    assert_eq!(t.files(), ["threads/drafts/tidepool-1-4-is-out.json"]);
    let plan = |when, said| queue::schedule(&t.db, CLAUDE, v, when, said, now(), 330).unwrap();
    // 19:00 UTC is half past midnight on the next day in India.
    plan(When::At(at("2026-12-28T19:00:00Z")), Some("yes, go"));
    t.sync();
    let place = "threads/2026-12-29/0030-tidepool-1-4-is-out.json";
    assert_eq!(t.files(), [place]);
    let f = t.read(place);
    assert_eq!(f["by"], "Claude");
    assert_eq!(f["comments"], json!(["One"]));
    assert_eq!(f["status"]["approved_in"], "Claude");
    assert_eq!(f["status"]["approved_words"], "yes, go");
    let before = fs::metadata(t.root.join(place))
        .unwrap()
        .modified()
        .unwrap();
    t.sync();
    let after = fs::metadata(t.root.join(place))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(before, after, "nothing new, nothing written");

    plan(When::At(at("2026-12-30T04:00:00Z")), None);
    t.sync();
    assert_eq!(
        t.files(),
        ["threads/2026-12-30/0930-tidepool-1-4-is-out.json"]
    );
    assert!(!t.root.join("threads/2026-12-29").exists());

    // Deleted there, it goes here too.
    queue::delete(&t.db, Who::User, v, now()).unwrap();
    t.sync();
    assert!(t.files().is_empty() && t.all().is_empty());
}

#[test]
fn a_file_describes_its_picture_and_keeps_the_ones_added_in_davandi() {
    let t = Test::new();
    t.text("media/drum.png", "a drum");
    let name = "bluesky/2026-12-28/0930-hello.json";
    let mut file = hello();
    (file["media"], file["alt"]) = (json!("drum.png"), json!("A brass drum"));
    t.write(name, file);
    assert!(t.sync().is_empty());
    let p = t.db.posts(1).unwrap().remove(0);
    let mut draft = p.versions[0].draft.clone();
    assert_eq!(draft.media.as_deref(), Some("stored-drum.png"));
    assert_eq!(draft.extra.alt, "A brass drum");

    draft.extra.more_pictures = vec![Picture {
        media: "stored-sticks.png".into(),
        alt: "Two sticks".into(),
    }];
    let changed = std::slice::from_ref(&draft);
    queue::save(
        &t.db,
        Who::User,
        Some(p.id),
        Some(p.revision),
        changed,
        now(),
    )
    .unwrap();
    t.sync();
    assert_eq!(
        t.read(name)["status"]["more_pictures"],
        "1 added in Davandi."
    );
    t.approve(p.versions[0].id);
    t.sync();
    assert!(t.all()[0].approved, "writing the file changed nothing");

    t.edit(name, |f| f["alt"] = json!("A drum of brass"));
    t.sync();
    let now = &t.all()[0];
    assert!(!now.approved, "what a picture shows is part of the post");
    draft.extra.alt = "A drum of brass".into();
    assert_eq!(now.draft.extra, draft.extra);
}

/// Half a video is none, and the yes for one picture isn't for another with its name.
#[test]
fn a_picture_is_taken_whole_and_again_when_it_is_another_one() {
    let mut t = Test::new();
    let by_content = |path: &Path| Ok(format!("{}.png", fs::read_to_string(path)?));
    t.folder = Folder::new(t.root.clone(), by_content, |_| 330);
    let mut file = hello();
    file["media"] = json!("tour.png");
    t.write("linkedin/2026-12-28/0930-hello.json", file);
    fs::create_dir_all(t.root.join("media")).unwrap();
    fs::write(t.root.join("media/tour.png"), "half").unwrap();
    let problems = t.sync();
    assert!(problems[0].problem.contains("still being copied"));
    assert!(t.all().is_empty());

    t.text("media/tour.png", "whole");
    assert!(t.sync().is_empty());
    let taken = t.all().remove(0);
    assert_eq!(taken.draft.media.as_deref(), Some("whole.png"));
    t.approve(taken.id);
    t.sync();
    assert!(t.all()[0].approved);

    fs::write(t.root.join("media/tour.png"), "another").unwrap();
    assert!(t.sync().is_empty());
    assert!(t.all()[0].approved, "it's not whole yet");
    t.text("media/tour.png", "another");
    assert!(t.sync().is_empty());
    let taken = t.all().remove(0);
    assert_eq!(taken.draft.media.as_deref(), Some("another.png"));
    assert!(!taken.approved);

    fs::remove_file(t.root.join("media/tour.png")).unwrap();
    assert!(t.sync().is_empty());
    assert_eq!(t.all()[0].draft.media.as_deref(), Some("another.png"));

    // Older than the clocks of computers, like a scanned photo with the day it was taken.
    t.text("media/tour.png", "old");
    let old = std::time::SystemTime::UNIX_EPOCH - std::time::Duration::from_secs(86_400 * 3_650);
    let file = fs::File::options();
    let file = file.clone().write(true).open(t.root.join("media/tour.png"));
    file.unwrap().set_modified(old).unwrap();
    assert!(t.sync().is_empty());
    assert_eq!(t.all()[0].draft.media.as_deref(), Some("old.png"));
}

/// An agent may save another chart under the old name, for another post.
#[test]
fn a_picture_chosen_in_davandi_stays_when_the_one_in_the_folder_changes() {
    let mut t = Test::new();
    let by_content = |path: &Path| Ok(format!("{}.png", fs::read_to_string(path)?));
    t.folder = Folder::new(t.root.clone(), by_content, |_| 330);
    t.text("media/chart.png", "chart");
    let name = "bluesky/2026-12-28/0930-hello.json";
    let mut file = hello();
    file["media"] = json!("chart.png");
    t.write(name, file);
    assert!(t.sync().is_empty());

    let chosen = |media: &str, more: &[&str]| {
        let p = t.db.posts(1).unwrap().remove(0);
        let mut draft = p.versions[0].draft.clone();
        draft.media = Some(media.into());
        let picture = |m: &&str| Picture {
            media: (*m).into(),
            alt: String::new(),
        };
        draft.extra.more_pictures = more.iter().map(picture).collect();
        let (id, seen) = (Some(p.id), Some(p.revision));
        queue::save(&t.db, Who::User, id, seen, &[draft], now()).unwrap();
        t.approve(p.versions[0].id);
        t.sync();
    };
    let pictures = || {
        let v = t.all().remove(0);
        let more = v.draft.extra.more_pictures.into_iter().map(|p| p.media);
        let all: Vec<_> = v.draft.media.into_iter().chain(more).collect();
        (all.join(" "), v.approved)
    };
    // Another picture, and then the same two with the other one first.
    for (n, more) in [&[][..], &["chart.png"]].into_iter().enumerate() {
        chosen("mine.png", more);
        let before = pictures();
        assert!(before.0.starts_with("mine.png") && before.1);
        t.text("media/chart.png", &format!("chart for another post {n}"));
        assert!(t.sync().is_empty());
        assert_eq!(pictures(), before);
    }
    // Its words still come from the file, without the picture.
    t.edit(name, |f| f["text"] = json!("Hello again"));
    assert!(t.sync().is_empty());
    assert_eq!(pictures(), ("mine.png chart.png".into(), false));
    assert_eq!(t.all()[0].draft.text, "Hello again");
}

#[test]
fn a_name_that_an_agent_chose_stays() {
    let t = Test::new();
    t.write("x/launch day.json", hello());
    t.sync();
    assert_eq!(t.files(), ["x/2026-12-28/launch day.json"]);
    t.sync();
    assert_eq!(t.all().len(), 1);
}

#[test]
fn what_went_out_stays_as_it_went_out_and_a_copy_does_not_go_out_again() {
    let t = Test::new();
    let place = "x/2026-12-28/0930-hello.json";
    t.write(place, hello());
    t.sync();
    let v = t.all()[0].id;
    t.approve(v);
    t.db.set_sent(v, Some("https://x.com/i/status/7"), "2026-12-28T04:00:02Z")
        .unwrap();
    t.db.set_status(v, Status::Sent, Some("2026-12-28T04:00:00Z"), None)
        .unwrap();
    t.sync();
    let f = t.read(place);
    assert_eq!(f["status"]["link"], "https://x.com/i/status/7");
    assert_eq!(f["status"]["sent_at"], "2026-12-28T09:30:02+05:30");

    t.edit(place, |f| f["text"] = json!("I never said that"));
    t.sync();
    assert_eq!(t.read(place)["text"], "Hello");
    assert_eq!(t.all()[0].draft.text, "Hello");

    t.write("x/2026-12-29/0930-hello.json", t.read(place));
    let p = t.sync();
    assert_eq!(p.len(), 1);
    assert!(p[0].problem.contains("copy of a post"), "{p:?}");
    assert_eq!(t.all().len(), 1);
    // Without its id and status it's a new post, which waits.
    t.edit("x/2026-12-29/0930-hello.json", |f| {
        f.as_object_mut().unwrap().remove("id");
        f.as_object_mut().unwrap().remove("status");
        f["at"] = json!("2026-12-29T09:30:00+05:30");
    });
    assert!(t.sync().is_empty());
    assert_eq!(t.all().len(), 2);
    assert_eq!(t.all()[1].status, Status::Waiting);

    // A new computer has the files and no database. What is out isn't posted again.
    let fresh = Test {
        root: t.root.clone(),
        db: connected_db(),
        folder: Folder::new(t.root.clone(), import, |_| 330),
    };
    fresh.sync();
    let all = fresh.all();
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].status, all[0].approved), (Status::Waiting, false));
}

#[test]
fn a_moved_file_is_the_same_post_and_a_copy_is_a_new_one() {
    let t = Test::new();
    t.write("x/2026-12-28/0930-hello.json", hello());
    t.sync();
    let v = t.all()[0].id;
    t.approve(v);
    t.sync();
    fs::create_dir_all(t.root.join("x/2027-01-01")).unwrap();
    fs::rename(
        t.root.join("x/2026-12-28/0930-hello.json"),
        t.root.join("x/2027-01-01/0930-hello.json"),
    )
    .unwrap();
    t.sync();
    assert_eq!(
        t.files(),
        ["x/2026-12-28/0930-hello.json"],
        "its time says where"
    );
    assert!(t.all()[0].approved);

    let copy = t.read("x/2026-12-28/0930-hello.json");
    t.write("x/2026-12-28/again.json", copy);
    t.sync();
    let all = t.all();
    assert_eq!(all.len(), 2);
    assert!(all[0].approved && !all[1].approved);
    assert_eq!(all[1].status, Status::Waiting);
    let id = |f| t.read(f)["id"].clone();
    assert_ne!(
        id("x/2026-12-28/again.json"),
        id("x/2026-12-28/0930-hello.json")
    );
}

#[test]
fn a_deleted_file_takes_the_post_off_the_schedule_and_keeps_its_text() {
    let t = Test::new();
    t.write("x/2026-12-28/0930-hello.json", hello());
    t.write(
        "x/2026-12-28/1000-other.json",
        json!({ "text": "Other", "at": "2026-12-28T10:00:00+05:30" }),
    );
    t.sync();
    t.approve(1);
    t.approve(2);
    t.sync();
    fs::remove_file(t.root.join("x/2026-12-28/0930-hello.json")).unwrap();
    t.sync();
    t.sync();
    let all = t.all();
    assert_eq!((all[0].status, all[0].approved), (Status::Draft, false));
    assert_eq!(all[0].draft.text, "Hello");
    assert!(all[0].problem.as_deref().unwrap().contains("deleted"));
    assert_eq!(all[1].status, Status::Scheduled);
    assert_eq!(t.files().len(), 1, "it doesn't come back by itself");

    // The whole folder gone isn't a wish to delete every post.
    fs::remove_dir_all(&t.root).unwrap();
    t.sync();
    assert_eq!(t.all()[1].status, Status::Scheduled);
    assert_eq!(t.files(), ["x/2026-12-28/1000-other.json"]);
}

#[test]
fn a_file_with_a_mistake_says_what_it_is_and_nothing_goes_out() {
    let t = Test::new();
    t.text("x/2026-12-28/broken.json", "{ \"text\": \"Hello");
    t.write(
        "x/2026-12-28/late.json",
        json!({ "text": "Late", "at": "2026-12-26T09:30:00+05:30" }),
    );
    t.write(
        "x/2026-12-28/zone.json",
        json!({ "text": "Zone", "at": "2026-12-28T09:30:00" }),
    );
    t.write(
        "bluesky/drafts/long.json",
        json!({ "text": "x".repeat(301), "at": "now" }),
    );
    t.write("linkedin/drafts/odd.json", json!({ "text": 7 }));
    let p = t.sync();
    let of = |f: &str| {
        p.iter()
            .find(|p| p.file.contains(f))
            .map(|p| p.problem.as_str())
    };
    assert!(of("broken").unwrap().contains("valid JSON"));
    assert!(of("zone").unwrap().contains("offset"));
    assert!(of("odd").unwrap().contains("text in quotes"));
    assert_eq!(p.len(), 3, "{p:?}");
    let late = t.read("x/2026-12-28/late.json");
    assert_eq!(late["status"]["state"], "draft");
    assert!(
        late["status"]["problem"]
            .as_str()
            .unwrap()
            .contains("passed")
    );
    assert_eq!(
        late["at"], "2026-12-26T09:30:00+05:30",
        "it's theirs to correct"
    );
    assert!(t.all().iter().all(|v| v.status == Status::Draft));

    // Corrected, they work. While an approved one is broken, its post stays what was approved.
    t.edit("x/2026-12-28/late.json", |f| {
        f["at"] = json!("2026-12-28T09:30:00+05:30")
    });
    t.sync();
    let v = t
        .all()
        .into_iter()
        .find(|v| v.draft.text == "Late")
        .unwrap();
    assert_eq!((v.status, v.problem), (Status::Waiting, None));
    t.approve(v.id);
    t.sync();
    t.text("x/2026-12-28/late.json", "{");
    assert!(t.sync().iter().any(|p| p.file.contains("late")));
    let v = t
        .all()
        .into_iter()
        .find(|v| v.draft.text == "Late")
        .unwrap();
    assert_eq!(v.status, Status::Scheduled);
}

#[test]
fn nothing_outside_the_folder_gets_in() {
    let t = Test::new();
    t.sync();
    let secret = t.root.parent().unwrap().join("secret.png");
    fs::write(&secret, "secret").unwrap();
    std::os::unix::fs::symlink(&secret, t.root.join("media/link.png")).unwrap();
    std::os::unix::fs::symlink(t.root.parent().unwrap(), t.root.join("media/up")).unwrap();
    t.text("media/chart.png", "chart");
    let outside = t.root.parent().unwrap().join("elsewhere");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("a.json"), hello().to_string()).unwrap();
    std::os::unix::fs::symlink(&outside, t.root.join("x/2026-12-28")).unwrap();
    std::os::unix::fs::symlink(outside.join("a.json"), t.root.join("x/a.json")).unwrap();
    assert!(t.sync().is_empty() && t.all().is_empty());

    for (n, bad) in [
        "../secret.png",
        "/etc/passwd",
        "link.png",
        "up/secret.png",
        "no.png",
        "..",
    ]
    .iter()
    .enumerate()
    {
        t.write(
            &format!("linkedin/drafts/{n}.json"),
            json!({ "text": "Hi", "media": bad }),
        );
    }
    assert_eq!(t.sync().len(), 6);
    assert!(t.all().is_empty());
    t.write(
        "linkedin/drafts/ok.json",
        json!({ "text": "Hi", "media": "chart.png" }),
    );
    t.sync();
    assert_eq!(t.all()[0].draft.media.as_deref(), Some("stored-chart.png"));
    assert_eq!(t.read("linkedin/drafts/ok.json")["media"], "chart.png");
}

#[test]
fn a_month_of_files_waits_for_one_yes() {
    let t = Test::new();
    for day in 0..30 {
        let when = at("2026-12-28T04:00:00Z") + Duration::days(day);
        for p in ["x", "threads", "linkedin"] {
            t.write(
                &format!("{p}/{}/0930-day-{day}.json", when.date_naive()),
                json!({ "post": format!("day-{day}"), "by": "Claude", "at": when.to_rfc3339(), "text": format!("Day {day}") }),
            );
        }
    }
    assert!(t.sync().is_empty());
    let posts = t.db.posts(1000).unwrap();
    assert_eq!(posts.len(), 30);
    assert_eq!(t.files().len(), 90);
    let seen: Vec<_> = posts
        .iter()
        .flat_map(|p| p.versions.iter().map(|v| (v.id, p.revision)))
        .collect();
    queue::approve_all(&t.db, &seen, now()).unwrap();
    t.sync();
    assert!(t.all().iter().all(|v| v.status == Status::Scheduled));
    let f = t.read("linkedin/2027-01-26/0930-day-29.json");
    assert_eq!(f["status"]["approved_in"], "Davandi");
}
