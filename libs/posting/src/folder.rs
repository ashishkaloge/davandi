//! The posts folder: every post as a file that people and agents can read, in a folder for its
//! platform and in there one for its day.
//!
//! The database is what Davandi sends from. The folder is the user's own copy of it, and a way
//! in: a new or changed file changes the post. A file can plan a post but never approve one,
//! whatever it says, because anyone can write a file.

use crate::platforms;
use crate::queue::{self, When, Who};
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Duration, NaiveDate, SecondsFormat, Utc};
use davandi_history::db::{Db, Draft, Extra, FileState, Post, Status, Version};
use davandi_history::lock;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// Where pictures for the posts go, beside the platforms' folders.
const MEDIA: &str = "media";
const DRAFTS: &str = "drafts";
const MAX_SIZE: u64 = 256 << 10;
/// A file that changed just now may still be on its way to disk.
const SETTLE: std::time::Duration = std::time::Duration::from_secs(3);

pub struct Folder {
    root: PathBuf,
    /// Takes a picture or video into Davandi's own store and answers with its name there. The
    /// same content always gets the same name.
    import: fn(&Path) -> Result<String>,
    /// Minutes that the user's clock is ahead of UTC at that moment
    offset: fn(DateTime<Utc>) -> i32,
    /// What was read before, so that only changed files are read again
    cache: Mutex<HashMap<PathBuf, (SystemTime, u64, Read)>>,
}

/// A file that Davandi can't take over, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    pub file: String,
    pub problem: String,
}

type Read = std::result::Result<Written, String>;

/// What a file says.
#[derive(Debug, Clone)]
struct Written {
    /// All of it, so that what Davandi doesn't know stays in the file
    raw: Map<String, Value>,
    id: Option<String>,
    post: Option<String>,
    by: Option<String>,
    draft: Draft,
    at: Option<When>,
}

struct File {
    /// Below the root, with forward slashes
    path: String,
    platform: &'static str,
    read: Read,
}

impl Written {
    fn parse(text: &str, platform: &str) -> Read {
        let raw: Map<String, Value> = serde_json::from_str(text).map_err(|e| {
            format!(
                "This isn't valid JSON (line {}, column {}).",
                e.line(),
                e.column()
            )
        })?;
        let text = |key: &str| match raw.get(key) {
            None | Some(Value::Null) => Ok(String::new()),
            Some(Value::String(s)) => Ok(s.clone()),
            Some(_) => Err(format!("\"{key}\" has to be a text in quotes.")),
        };
        let some = |key: &str| Ok::<_, String>(Some(text(key)?).filter(|s| !s.trim().is_empty()));
        let comments = match raw.get("comments") {
            None | Some(Value::Null) => Vec::new(),
            Some(v) => serde_json::from_value(v.clone())
                .map_err(|_| "\"comments\" has to be a list of texts.")?,
        };
        let made_for_kids = match raw.get("made_for_kids") {
            None | Some(Value::Null) => None,
            Some(Value::Bool(yes)) => Some(*yes),
            Some(_) => return Err("\"made_for_kids\" has to be true or false.".into()),
        };
        let at = match some("at")?.as_deref().map(str::trim) {
            None => None,
            Some("now") => Some(When::Now),
            Some(t) => Some(When::At(
                DateTime::parse_from_rfc3339(t)
                    .map_err(|_| {
                        "\"at\" has to be a time with its offset, such as 2026-12-28T09:30:00+05:30, or \"now\"."
                    })?
                    .to_utc(),
            )),
        };
        let shown = |f: &&crate::formats::Format| f.platform == platform && f.shown;
        let format = match some("format")? {
            Some(f) => f,
            None => crate::formats::all()
                .find(shown)
                .map_or("post", |f| f.format)
                .to_string(),
        };
        Ok(Self {
            id: some("id")?,
            post: some("post")?.as_deref().and_then(slug),
            by: some("by")?.map(|s| s.trim().chars().take(40).collect()),
            draft: Draft {
                platform: platform.into(),
                account: String::new(),
                format,
                title: text("title")?,
                text: text("text")?,
                comments,
                repo: text("repo")?,
                tag: text("tag")?,
                topic: text("topic")?,
                image_url: text("image_url")?,
                media: some("media")?,
                extra: Extra {
                    alt: text("alt")?,
                    visibility: text("visibility")?,
                    made_for_kids,
                    ..Default::default()
                },
            },
            at,
            raw,
        })
    }

    /// Everything in it that makes the post, in one text to compare.
    fn seen(&self) -> String {
        seen(&self.draft, self.at)
    }

    fn says_it_is_out(&self) -> bool {
        let state = self.raw.get("status").and_then(|s| s.get("state"));
        matches!(
            state.and_then(Value::as_str),
            Some("sending" | "sent" | "partly")
        )
    }
}

fn seen(d: &Draft, at: Option<When>) -> String {
    let at = at.map(|at| match at {
        When::At(t) => queue::stamp(t),
        When::Now => "now".into(),
    });
    // Preserve the exact comparison for unchanged files from earlier releases.
    let mut value = vec![
        json!(d.platform),
        json!(d.format),
        json!(d.title),
        json!(d.text),
        json!(d.comments),
        json!(d.repo),
        json!(d.tag),
        json!(d.media),
        json!(at),
    ];
    if !d.topic.is_empty() || !d.image_url.is_empty() {
        value.extend([json!(d.topic), json!(d.image_url)]);
    }
    if d.extra != Extra::default() {
        value.push(json!(d.extra));
    }
    Value::Array(value).to_string()
}

fn when(v: &Version) -> Option<When> {
    match &v.due_at {
        Some(t) => t.parse().ok().map(When::At),
        None => (v.status == Status::Waiting).then_some(When::Now),
    }
}

/// `Tidepool 1.4 is out!` becomes `tidepool-1-4-is-out`.
fn slug(text: &str) -> Option<String> {
    let mut out = String::new();
    for c in text.chars() {
        if out.len() >= 40 {
            break;
        }
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    (!out.is_empty()).then(|| out.to_string())
}

impl Folder {
    pub fn new(
        root: PathBuf,
        import: fn(&Path) -> Result<String>,
        offset: fn(DateTime<Utc>) -> i32,
    ) -> Self {
        Self {
            root,
            import,
            offset,
            cache: Mutex::default(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Takes over what changed in the files, then writes what changed in Davandi. Both programs
    /// that write posts call this around each change. It holds the database meanwhile, so they
    /// never do it at the same time.
    pub fn sync(&self, db: &Db, now: DateTime<Utc>) -> Result<Vec<Problem>> {
        db.all_or_nothing(|db| {
            let mut states = db.file_states()?;
            // A folder that is gone as a whole was moved or is out of reach, and nobody meant to
            // delete every post with it.
            if !self.root.is_dir() {
                for (id, s) in &mut states {
                    if s.file.as_deref().is_some_and(|f| !f.is_empty()) {
                        *s = FileState {
                            file_id: s.file_id.take(),
                            media_from: s.media_from.take(),
                            media_seen: s.media_seen.take(),
                            ..Default::default()
                        };
                        db.set_file_state(*id, s)?;
                    }
                }
            }
            for p in platforms::ALL.iter().filter(|p| shown(p.id)) {
                make_dir(&self.root.join(p.id))?;
            }
            make_dir(&self.root.join(MEDIA))?;

            let mut problems = Vec::new();
            let files = self.scan(&mut problems)?;
            self.take_in(db, &files, &mut states, now, &mut problems)?;
            self.write_out(db, &files, now)?;
            problems.sort_by(|a, b| a.file.cmp(&b.file));
            Ok(problems)
        })
    }

    // ---- Reading ----

    fn scan(&self, problems: &mut Vec<Problem>) -> Result<Vec<File>> {
        let mut cache = lock(&self.cache);
        let mut fresh = HashMap::new();
        let mut files = Vec::new();
        for p in platforms::ALL.iter().filter(|p| shown(p.id)) {
            let mut dirs = vec![p.id.to_string()];
            while let Some(dir) = dirs.pop() {
                for entry in fs::read_dir(self.root.join(&dir))? {
                    let entry = entry?;
                    let name = entry.file_name().to_string_lossy().into_owned();
                    let path = format!("{dir}/{name}");
                    // Never followed, so that nothing outside the folder can get in.
                    let kind = entry.file_type()?;
                    if name.starts_with('.') || kind.is_symlink() {
                        continue;
                    }
                    if kind.is_dir() {
                        if dir == p.id {
                            dirs.push(path);
                        }
                        continue;
                    }
                    if !name.ends_with(".json") {
                        continue;
                    }
                    let full = entry.path();
                    let Ok(meta) = entry.metadata() else {
                        continue;
                    };
                    let changed = meta.modified()?;
                    let read = match cache.remove(&full) {
                        Some((t, size, read)) if t == changed && size == meta.len() => read,
                        _ => read_file(&full, meta.len(), p.id),
                    };
                    let settled = changed.elapsed().map_or(true, |a| a > SETTLE);
                    if let (Err(why), true) = (&read, settled) {
                        problems.push(Problem {
                            file: path.clone(),
                            problem: why.clone(),
                        });
                    }
                    fresh.insert(full, (changed, meta.len(), read.clone()));
                    files.push(File {
                        path,
                        platform: p.id,
                        read,
                    });
                }
            }
        }
        *cache = fresh;
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }

    fn take_in(
        &self,
        db: &Db,
        files: &[File],
        states: &mut HashMap<i64, FileState>,
        now: DateTime<Utc>,
        problems: &mut Vec<Problem>,
    ) -> Result<()> {
        // Which file belongs to which version. A copy says the same id, and the one in the old
        // place is the original.
        let ids: HashMap<String, i64> = states
            .iter()
            .filter_map(|(v, s)| Some((s.file_id.clone()?, *v)))
            .collect();
        let mut owner: HashMap<i64, usize> = HashMap::new();
        for (i, f) in files.iter().enumerate() {
            let Ok(w) = &f.read else {
                // Broken for now. Its post stays what it was.
                if let Some((v, _)) = states
                    .iter()
                    .find(|(_, s)| s.file.as_ref() == Some(&f.path))
                {
                    owner.insert(*v, i);
                }
                continue;
            };
            let Some(v) = w.id.as_ref().and_then(|id| ids.get(id)) else {
                continue;
            };
            let at_home = states[v].file.as_ref() == Some(&f.path);
            if at_home || !owner.contains_key(v) {
                owner.insert(*v, i);
            }
        }
        let owned: HashSet<usize> = owner.values().copied().collect();

        for (i, f) in files.iter().enumerate() {
            let Ok(w) = &f.read else { continue };
            let found = owner.iter().find(|(_, o)| **o == i).map(|(v, _)| *v);
            let mut state = found.map(|v| states[&v].clone()).unwrap_or_default();
            if found.is_none() {
                debug_assert!(!owned.contains(&i));
                if let Some(id) = &w.id
                    && let Some(last) = db.deleted_file(id)?
                    && !w.says_it_is_out()
                    && last.as_deref() == Some(&w.seen())
                {
                    // Its post was deleted in Davandi. A record of one that went out stays.
                    fs::remove_file(self.root.join(&f.path))?;
                    continue;
                }
                if w.says_it_is_out() {
                    if w.id.as_ref().is_some_and(|id| ids.contains_key(id)) {
                        problems.push(Problem {
                            file: f.path.clone(),
                            problem: "This is a copy of a post that is already out. To post it again, take out \"id\" and \"status\".".into(),
                        });
                    }
                    continue;
                }
            } else if state.file_seen.as_deref() == Some(&w.seen())
                && !self.other_media(db, found, w, &state)?
            {
                if state.file.as_ref() != Some(&f.path) {
                    state.file = Some(f.path.clone());
                    db.set_file_state(found.unwrap_or_default(), &state)?;
                }
                continue;
            }
            let taken = db.all_or_nothing(|db| self.take(db, found, f, w, &mut state, now));
            match taken {
                Ok(id) => {
                    states.insert(id, state);
                }
                Err(e) => problems.push(Problem {
                    file: f.path.clone(),
                    problem: e.to_string(),
                }),
            }
        }

        for (v, s) in states.iter_mut() {
            let had = s.file.as_deref().is_some_and(|f| !f.is_empty());
            let known = s.file_id.as_ref().is_some_and(|id| ids.contains_key(id));
            if !had || !known || owner.contains_key(v) {
                continue;
            }
            let Some(post) = db.post_of(*v)? else {
                continue;
            };
            let Some(version) = post.versions.iter().find(|x| x.id == *v) else {
                continue;
            };
            if !shown(&version.draft.platform) {
                continue;
            }
            if matches!(version.status, Status::Scheduled | Status::Waiting) {
                let why = "Its file was deleted, so this is a draft again.";
                queue::unschedule(db, *v, Some(why), now)?;
            }
            s.file = Some(String::new());
            s.row_seen = Some(row_seen(db, *v)?);
            db.set_file_state(*v, s)?;
        }
        Ok(())
    }

    /// Makes the post what the file says it is. Answers with the version's id.
    fn take(
        &self,
        db: &Db,
        found: Option<i64>,
        f: &File,
        w: &Written,
        state: &mut FileState,
        now: DateTime<Utc>,
    ) -> Result<i64> {
        let mut draft = w.draft.clone();
        let from = draft.media.take();
        let who = Who::File(w.by.as_deref().unwrap_or("A file"));
        let old = found
            .and_then(|v| db.post_of(v).transpose())
            .transpose()?
            .and_then(|p| {
                Some((
                    p.clone(),
                    p.versions.into_iter().find(|v| Some(v.id) == found)?,
                ))
            });
        if let Some((_, v)) = &old {
            // A file can change the words, never redirect an existing post.
            draft.account.clone_from(&v.draft.account);
            if matches!(v.status, Status::Sending | Status::Sent | Status::Partly) {
                // It's a record now. What went out is written back into it.
                state.row_seen = None;
                state.file = Some(f.path.clone());
                db.set_file_state(v.id, state)?;
                return Ok(v.id);
            }
            ensure!(
                v.draft.format == draft.format && v.draft.platform == f.platform,
                "To use another format or platform, make a new file without \"id\" and \"status\"."
            );
        }
        let mut media_seen = from.as_ref().and(state.media_seen.clone());
        let same = state.media_from == from && !self.other_media(db, found, w, state)?;
        draft.media = match &from {
            Some(_) if same => old.as_ref().and_then(|(_, v)| v.draft.media.clone()),
            Some(name) => {
                let path = self.media(name)?;
                let seen = settled(&path).with_context(|| {
                    format!("{name} is still being copied. Davandi takes it as soon as it's whole.")
                })?;
                let file = (self.import)(&path)?;
                media_seen = Some(format!("{seen} {file}"));
                if let Some(format) = crate::formats::find(&draft.platform, &draft.format) {
                    format.fits(&draft, &file, fs::metadata(path)?.len())?;
                }
                Some(file)
            }
            // One that the user added in Davandi isn't in the file and stays.
            None if state.media_from.is_none() => {
                old.as_ref().and_then(|(_, v)| v.draft.media.clone())
            }
            None => None,
        };
        // Only Davandi itself adds these, so a file can't say anything about them.
        if let Some((_, v)) = old.as_ref().filter(|_| draft.media.is_some()) {
            let was = &v.draft.extra;
            draft.extra.more_pictures.clone_from(&was.more_pictures);
            if draft.media == v.draft.media {
                draft.extra.cover.clone_from(&was.cover);
            }
        }
        let (post, revision) = match &old {
            Some((p, _)) => (Some(p.id), Some(p.revision)),
            None => {
                let same = match &w.post {
                    Some(name) => db.open_post_named(name)?,
                    None => None,
                }
                .filter(|p| p.author.is_some())
                .filter(|p| p.version(&draft.platform, &draft.format).is_none());
                (same.as_ref().map(|p| p.id), same.map(|p| p.revision))
            }
        };
        let saved = queue::save(db, who, post, revision, std::slice::from_ref(&draft), now)?;
        if post.is_none()
            && let Some(name) = &w.post
        {
            db.set_post_name(saved.id, name)?;
        }
        let version = saved
            .version(&draft.platform, &draft.format)
            .context("Davandi has no such post.")?
            .id;
        // What can't be planned stays a draft that says why, there and in the file.
        let planned = match w.at {
            None => old
                .is_some_and(|(_, v)| matches!(v.status, Status::Scheduled | Status::Waiting))
                .then(|| queue::unschedule(db, version, None, now)),
            Some(at) => {
                let offset = (self.offset)(now);
                Some(queue::schedule(db, who, version, at, None, now, offset))
            }
        };
        if let Some(Err(e)) = planned {
            db.set_status(version, Status::Draft, None, Some(&e.to_string()))?;
            db.set_approved(version, None)?;
        }
        *state = FileState {
            file_id: Some(match found {
                Some(_) => state
                    .file_id
                    .take()
                    .unwrap_or_else(|| new_id(db, version, now)),
                None => new_id(db, version, now),
            }),
            file: Some(f.path.clone()),
            file_seen: Some(w.seen()),
            row_seen: Some(row_seen(db, version)?),
            media_from: from,
            media_seen,
        };
        db.set_file_state(version, state)?;
        Ok(version)
    }

    /// Whether the folder now has another picture or video under the name of the one that the post
    /// took. One that is gone changes nothing, and neither does anything once the post is out or
    /// has one that was chosen in Davandi instead.
    fn other_media(
        &self,
        db: &Db,
        version: Option<i64>,
        w: &Written,
        state: &FileState,
    ) -> Result<bool> {
        let seen = state.media_seen.as_ref().and_then(|s| s.rsplit_once(' '));
        let (Some(name), Some((was, took)), Some(version)) = (&w.draft.media, seen, version) else {
            return Ok(false);
        };
        let now = || settled(&self.media(name).ok()?);
        if w.says_it_is_out()
            || state.media_from.as_ref() != Some(name)
            || now().is_none_or(|now| now == was)
        {
            return Ok(false);
        }
        let post = db.post_of(version)?;
        let mut versions = post.iter().flat_map(|p| &p.versions);
        let still_it = |v: &Version| v.id == version && v.draft.media.as_deref() == Some(took);
        Ok(versions.any(still_it))
    }

    pub fn import_media(&self, name: &str) -> Result<String> {
        make_dir(&self.root.join(MEDIA))?;
        (self.import)(&self.media(name)?)
    }

    /// Only a file inside the folder's own `media`, and never through a link.
    fn media(&self, name: &str) -> Result<PathBuf> {
        let mut path = self.root.join(MEDIA);
        let inside = Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        ensure!(
            inside && !name.trim().is_empty(),
            "\"media\" has to be the name of a file in the {MEDIA} folder, such as chart.png."
        );
        for part in Path::new(name).components() {
            path.push(part);
            let kind = fs::symlink_metadata(&path).map(|m| m.file_type());
            ensure!(
                kind.is_ok_and(|k| !k.is_symlink()),
                "There's no {name} in the {MEDIA} folder."
            );
        }
        ensure!(path.is_file(), "There's no {name} in the {MEDIA} folder.");
        Ok(path)
    }

    // ---- Writing ----

    fn write_out(&self, db: &Db, files: &[File], now: DateTime<Utc>) -> Result<()> {
        let mut raws: HashMap<&str, &File> = files.iter().map(|f| (f.path.as_str(), f)).collect();
        let mut taken: HashSet<String> = files.iter().map(|f| f.path.clone()).collect();
        let mut states = db.file_states()?;
        for mut post in db.posts(u32::MAX)? {
            for v in post.versions.clone() {
                let mut s = states.remove(&v.id).unwrap_or_default();
                if !shown(&v.draft.platform) {
                    continue;
                }
                let row = seen(&v.draft, when(&v));
                let changed = s.row_seen.as_ref() != Some(&row);
                if s.file.as_deref() == Some("") && !changed {
                    continue;
                }
                let old = s.file.clone().filter(|f| !f.is_empty());
                let read = old.as_deref().and_then(|p| raws.remove(p));
                if old.is_some() && !read.is_some_and(|f| f.read.is_ok()) {
                    // Broken, or on its way. It isn't Davandi's to throw away.
                    continue;
                }
                if post.name.is_none() {
                    let name = name_for(db, &post)?;
                    db.set_post_name(post.id, &name)?;
                    post.name = Some(name);
                }
                let name = post.name.as_deref().unwrap_or("post");
                let written = read.and_then(|f| f.read.as_ref().ok());
                let mut raw = written.map(|w| w.raw.clone()).unwrap_or_default();
                let before = raw.clone();
                if s.file_id.is_none() {
                    s.file_id = Some(new_id(db, v.id, now));
                }
                self.fill(&mut raw, &post, name, &v, &s, changed);
                let path = self.place(&v, name, old.as_deref(), &taken, now);
                if raw == before && old.as_ref() == Some(&path) {
                    continue;
                }
                let full = self.root.join(&path);
                let was = old.as_ref().map(|p| self.root.join(p));
                if let (Some(was), Some(f)) = (&was, read) {
                    // Someone may have saved it a moment ago. Then it's read first, next time.
                    if !self.still(was, f) {
                        continue;
                    }
                }
                write(&full, &raw)?;
                if let Some(was) = was.filter(|w| *w != full) {
                    fs::remove_file(&was)?;
                    // Only goes if nothing else is in it.
                    if let Some(day) = was.parent().filter(|d| !d.ends_with(DRAFTS)) {
                        let _ = fs::remove_dir(day);
                    }
                }
                taken.insert(path.clone());
                let text = Value::Object(raw).to_string();
                let again = Written::parse(&text, &v.draft.platform).map_err(anyhow::Error::msg)?;
                s.file = Some(path);
                s.file_seen = Some(again.seen());
                s.row_seen = Some(row);
                db.set_file_state(v.id, &s)?;
            }
        }
        Ok(())
    }

    fn still(&self, path: &Path, f: &File) -> bool {
        let Ok(meta) = fs::symlink_metadata(path) else {
            return false;
        };
        lock(&self.cache)
            .get(&self.root.join(&f.path))
            .is_some_and(|(t, size, _)| meta.modified().ok() == Some(*t) && meta.len() == *size)
    }

    /// Sets only what differs, and what a file by an agent left out stays out.
    fn fill(
        &self,
        raw: &mut Map<String, Value>,
        post: &Post,
        name: &str,
        v: &Version,
        s: &FileState,
        changed: bool,
    ) {
        let new = raw.is_empty();
        raw.insert("id".into(), json!(s.file_id));
        if new || !raw.contains_key("post") {
            raw.insert("post".into(), json!(name));
        }
        if new {
            raw.insert("by".into(), json!(post.author.as_deref().unwrap_or("You")));
        }
        if changed {
            let d = &v.draft;
            let mut set = |key: &str, value: Value, empty: bool| {
                if !empty {
                    raw.insert(key.into(), value);
                } else if raw.contains_key(key) {
                    raw.shift_remove(key);
                }
            };
            set("format", json!(d.format), false);
            let at = when(v).map(|at| match at {
                When::At(t) => self.local(t),
                When::Now => "now".into(),
            });
            set("at", json!(at), false);
            set("title", json!(d.title), d.title.is_empty());
            set("text", json!(d.text), false);
            let last = d.comments.iter().rposition(|c| !c.trim().is_empty());
            let comments = &d.comments[..last.map_or(0, |i| i + 1)];
            set("comments", json!(comments), comments.is_empty());
            set("repo", json!(d.repo), d.repo.is_empty());
            set("tag", json!(d.tag), d.tag.is_empty());
            set("topic", json!(d.topic), d.topic.is_empty());
            set("image_url", json!(d.image_url), d.image_url.is_empty());
            let from = s.media_from.as_ref().filter(|_| d.media.is_some());
            set("media", json!(from), from.is_none());
            set("alt", json!(d.extra.alt), d.extra.alt.is_empty());
            let who = &d.extra.visibility;
            set("visibility", json!(who), who.is_empty());
            let kids = d.extra.made_for_kids;
            set("made_for_kids", json!(kids), kids.is_none());
        }
        raw.shift_remove("status");
        raw.insert("status".into(), self.status(v, s));
    }

    /// Davandi's own part of the file. Whatever stood there before is replaced.
    fn status(&self, v: &Version, s: &FileState) -> Value {
        let time = |t: &Option<String>| {
            let t = t.as_deref()?.parse().ok()?;
            Some(self.local(t))
        };
        let mut status = Map::new();
        status.insert("state".into(), json!(v.status));
        let says = match v.status {
            Status::Draft => "Not planned yet.",
            Status::Waiting => "Waiting for the user's yes, in the chat or in Davandi.",
            Status::Scheduled => "Approved. Goes out at its time.",
            Status::Sending => "Going out now.",
            Status::Sent => "Out.",
            Status::Partly => "The post is out, and something that belongs to it isn't.",
            Status::Missed => "Its time passed and nothing went out.",
            Status::Failed => "It may not have gone out.",
        };
        status.insert("says".into(), json!(says));
        let mut add = |key: &str, value: Option<String>| {
            if let Some(value) = value {
                status.insert(key.into(), json!(value));
            }
        };
        add("approved_in", v.approved_in.clone());
        add("approved_at", time(&v.approved_at));
        add("approved_words", v.approved_words.clone());
        add("sent_at", time(&v.sent_at));
        add("link", v.url.clone());
        add("problem", v.problem.clone());
        if v.draft.media.is_some() && s.media_from.is_none() {
            add("media", Some("Added in Davandi.".into()));
        }
        let more = v.draft.extra.more_pictures.len();
        if more > 0 {
            add("more_pictures", Some(format!("{more} added in Davandi.")));
        }
        if v.draft.extra.cover.is_some() {
            add("cover", Some("Added in Davandi.".into()));
        }
        Value::Object(status)
    }

    fn local(&self, t: DateTime<Utc>) -> String {
        let zone = chrono::FixedOffset::east_opt((self.offset)(t) * 60);
        match zone {
            Some(zone) => t
                .with_timezone(&zone)
                .to_rfc3339_opts(SecondsFormat::Secs, true),
            None => queue::stamp(t),
        }
    }

    /// The folder of the day it goes out on, on the user's clock. A name that someone else gave
    /// the file stays.
    fn place(
        &self,
        v: &Version,
        name: &str,
        old: Option<&str>,
        taken: &HashSet<String>,
        now: DateTime<Utc>,
    ) -> String {
        let old_dir = old.and_then(|p| Some(p.rsplit_once('/')?.0));
        let file = old.and_then(|p| Some(p.rsplit_once('/')?.1.strip_suffix(".json")?.to_string()));
        // It keeps its place while there is something to fix in it.
        if let (Some(old), Status::Draft, Some(_)) = (old, v.status, &v.problem) {
            return old.into();
        }
        let at = match when(v) {
            Some(When::At(t)) => Some(t),
            Some(When::Now) if old_dir.is_some_and(is_day) => {
                return old.unwrap_or_default().into();
            }
            Some(When::Now) => Some(now),
            None => None,
        };
        let (dir, time) = match at {
            None => (DRAFTS.to_string(), String::new()),
            Some(t) => {
                let local = t + Duration::minutes(i64::from((self.offset)(t)));
                (
                    local.date_naive().to_string(),
                    local.format("%H%M-").to_string(),
                )
            }
        };
        let platform = &v.draft.platform;
        let dir = format!("{platform}/{dir}");
        // `0930-name`, `name` and `name-2` are Davandi's own way.
        let bare = file.as_deref().map(|f| {
            let b = f.as_bytes();
            let timed = b.len() > 5 && b[..4].iter().all(u8::is_ascii_digit) && b[4] == b'-';
            if timed { &f[5..] } else { f }
        });
        let ours = bare.is_none_or(|b| {
            b.strip_prefix(name).is_some_and(|rest| {
                rest.is_empty()
                    || rest
                        .strip_prefix('-')
                        .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
            })
        });
        let stem = match (&file, ours) {
            (Some(file), false) => file.clone(),
            _ => format!("{time}{}", bare.unwrap_or(name)),
        };
        (1..)
            .map(|n| match n {
                1 => format!("{dir}/{stem}.json"),
                n => format!("{dir}/{stem}-{n}.json"),
            })
            .find(|p| Some(p.as_str()) == old || !taken.contains(p))
            .unwrap_or_default()
    }
}

fn is_day(dir: &str) -> bool {
    dir.rsplit('/')
        .next()
        .is_some_and(|d| d.parse::<NaiveDate>().is_ok())
}

fn shown(platform: &str) -> bool {
    crate::formats::all().any(|f| f.platform == platform && f.shown)
}

fn row_seen(db: &Db, version: i64) -> Result<String> {
    let post = db.post_of(version)?.context("Davandi has no such post.")?;
    let v = post.versions.iter().find(|v| v.id == version);
    Ok(v.map(|v| seen(&v.draft, when(v))).unwrap_or_default())
}

/// Unlike the row's number it's never used twice, not even after a delete.
fn new_id(_db: &Db, version: i64, now: DateTime<Utc>) -> String {
    format!("{:x}-{version}", now.timestamp_micros())
}

/// From the post's first words, and different from every other post's.
fn name_for(db: &Db, post: &Post) -> Result<String> {
    let words = post.versions.iter().find_map(|v| {
        let d = &v.draft;
        let first = if d.title.trim().is_empty() {
            &d.text
        } else {
            &d.title
        };
        slug(first.trim().lines().next()?)
    });
    let name = words.unwrap_or_else(|| "post".into());
    let mut n = 1;
    let mut one = name.clone();
    while db.has_post_named(&one)? {
        n += 1;
        one = format!("{name}-{n}");
    }
    Ok(one)
}

/// When a file was changed, and how large it is. None while it may still be on its way to disk.
fn settled(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    let changed = meta.modified().ok()?;
    // A scanned photo can carry the day it was taken, and that can be before computers count.
    let at = changed
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_else(|before| before.duration());
    let long_ago = changed.elapsed().map_or(true, |a| a > SETTLE);
    long_ago.then(|| format!("{} {}", at.as_millis(), meta.len()))
}

fn read_file(path: &Path, size: u64, platform: &str) -> Read {
    if size > MAX_SIZE {
        return Err("This is too big for a post.".into());
    }
    let text = fs::read_to_string(path).map_err(|_| "This isn't readable text.")?;
    Written::parse(&text, platform)
}

/// Only the user can look inside, and a link in its place is refused.
fn make_dir(dir: &Path) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let can_not = || format!("Davandi can't use the folder {}.", dir.display());
    match fs::symlink_metadata(dir) {
        Ok(m) => {
            ensure!(m.is_dir(), can_not());
            Ok(())
        }
        Err(e) if e.kind() == ErrorKind::NotFound => fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .with_context(can_not),
        Err(e) => Err(e).with_context(can_not),
    }
}

/// Whole or not at all, so nobody ever reads half a file.
fn write(path: &Path, raw: &Map<String, Value>) -> Result<()> {
    let dir = path.parent().context("no folder")?;
    make_dir(dir)?;
    let name = path.file_name().context("no name")?.to_string_lossy();
    let part = dir.join(format!(".{name}.part"));
    let mut text = serde_json::to_string_pretty(raw)?;
    text.push('\n');
    fs::write(&part, text)
        .and_then(|()| fs::rename(&part, path))
        .with_context(|| format!("Davandi can't write {}.", path.display()))
}
