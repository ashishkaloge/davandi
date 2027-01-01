//! Davandi's skill for Claude Code and Codex. It's the user's to change: the rules that keep a
//! post from going out without a yes are in the MCP connection, not here.

use anyhow::{Context, Result};
use davandi_history::db::Db;
use std::path::{Path, PathBuf};

const SKILL: &str = include_str!("../../../skills/davandi/SKILL.md");
/// What earlier versions installed, so that one nobody touched can be brought up to date.
const MARK: &str = "davandi/SKILL.original.md";
/// Each agent, and where it looks for skills in the user's own folder.
const AGENTS: [(&str, &str); 2] = [("Claude", ".claude/skills"), ("Codex", ".agents/skills")];
const DECLINED: &str = "skill_declined";

/// Nobody asks for a skill that they've never heard of, so the agent brings it up.
const OFFER: &str = "Davandi has an official writing skill for Claude and Codex, and you don't have it yet. \
Tell the user once in this conversation, without holding up what they asked for. \
Say that it teaches you how to write for each platform and plan their posts, that it's a file they can change at any time, \
and that nothing goes out without their yes, with or without it. \
Ask if they want it, and pass their answer to set_up_skill. Never answer for them.";

/// Says what it did for each agent.
pub fn install(reset: bool) -> Result<Vec<String>> {
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
    let mut said = Vec::new();
    for (name, dir) in AGENTS {
        said.push(format!("{name}: {}", put(&home.join(dir), reset)?));
    }
    said.push("Start a new session for it to show up.".into());
    Ok(said)
}

/// For an agent that has no skill yet, until the user says no.
pub fn offer(db: &Db, agent: &str) -> Result<Option<&'static str>> {
    let dir = AGENTS.iter().find(|(name, _)| *name == agent);
    let (Some((_, dir)), Some(home)) = (dir, std::env::var_os("HOME")) else {
        return Ok(None);
    };
    let has = Path::new(&home).join(dir).join("davandi/SKILL.md").exists();
    Ok((!has && db.meta(DECLINED)?.is_none()).then_some(OFFER))
}

/// The user's answer to the offer. A no is kept, so that no agent asks again.
pub fn answer(db: &Db, wanted: bool) -> Result<Vec<String>> {
    let said = if wanted {
        install(false)?
    } else {
        vec!["No agent will offer it again. `davandi skills install` adds it later.".into()]
    };
    db.set_meta(DECLINED, (!wanted).then_some("1"))?;
    Ok(said)
}

/// A file in another encoding is still the user's work. Only a missing file is new.
fn read_existing(path: &Path) -> Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !path.is_symlink() => Ok(None),
        Err(e) => Err(e).with_context(|| format!("couldn't read {}", path.display())),
    }
}

fn put(skills: &Path, reset: bool) -> Result<String> {
    let file = skills.join("davandi/SKILL.md");
    let original = skills.join(MARK);
    let at = file.display();
    let now = read_existing(&file)?;
    let previous = read_existing(&original)?;
    let theirs = now.as_deref().is_some_and(|bytes| {
        bytes != SKILL.as_bytes()
            && (std::str::from_utf8(bytes).is_err() || Some(bytes) != previous.as_deref())
    });
    let mut said = format!("the skill is in {at}");
    if theirs {
        if !reset {
            // The new original goes beside it, to compare.
            std::fs::write(&original, SKILL)?;
            return Ok(format!(
                "you changed {at}, so it stays as it is. The new original is beside it, as SKILL.original.md."
            ));
        }
        let mine = skills.join("davandi/SKILL.mine.md");
        std::fs::rename(&file, &mine)?;
        said = format!("the original is back in {at}. Yours is beside it, as SKILL.mine.md");
    }
    std::fs::create_dir_all(skills.join("davandi"))?;
    std::fs::write(&file, SKILL)?;
    std::fs::write(&original, SKILL)?;
    Ok(said + ".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_error_stops_installation_before_writing_either_file() {
        let dir = std::env::temp_dir().join(format!("davandi-read-{}", getrandom::u64().unwrap()));
        std::fs::create_dir(&dir).unwrap();
        for path in ["davandi/SKILL.md", MARK] {
            let blocked = dir.join(path);
            std::fs::create_dir_all(&blocked).unwrap();
            assert!(
                put(&dir, false)
                    .unwrap_err()
                    .to_string()
                    .contains("couldn't read")
            );
            assert!(blocked.is_dir());
            assert_eq!(std::fs::read_dir(dir.join("davandi")).unwrap().count(), 1);
            std::fs::remove_dir(blocked).unwrap();
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_skill_that_the_user_changed_is_never_replaced_unasked() {
        let dir =
            std::env::temp_dir().join(format!("davandi-skills-{}", getrandom::u64().unwrap()));
        std::fs::create_dir(&dir).unwrap();
        let read = |f: &str| std::fs::read_to_string(dir.join("davandi").join(f)).unwrap();
        put(&dir, false).unwrap();
        assert_eq!(read("SKILL.md"), SKILL);
        // An older original that nobody touched is brought up to date.
        for f in ["SKILL.md", "SKILL.original.md"] {
            std::fs::write(dir.join("davandi").join(f), "old").unwrap();
        }
        put(&dir, false).unwrap();
        assert_eq!(read("SKILL.md"), SKILL);
        std::fs::write(dir.join("davandi/SKILL.md"), "mine").unwrap();
        for _ in 0..2 {
            assert!(put(&dir, false).unwrap().contains("stays as it is"));
            assert_eq!(read("SKILL.md"), "mine");
        }
        put(&dir, true).unwrap();
        assert_eq!(
            (read("SKILL.md").as_str(), read("SKILL.mine.md").as_str()),
            (SKILL, "mine")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
