//! Davandi's skill for Claude Code and Codex. It's the user's to change: the rules that keep a
//! post from going out without a yes are in the MCP connection, not here.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

const SKILL: &str = include_str!("../../../skills/davandi/SKILL.md");
/// What earlier versions installed, so that one nobody touched can be brought up to date.
const MARK: &str = "davandi/SKILL.original.md";

pub fn install(reset: bool) -> Result<()> {
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
    for (name, dir) in [
        ("Claude Code", ".claude/skills"),
        ("Codex", ".agents/skills"),
    ] {
        println!("{name}: {}", put(&home.join(dir), reset)?);
    }
    println!("Start a new session for it to show up.");
    Ok(())
}

fn put(skills: &Path, reset: bool) -> Result<String> {
    let file = skills.join("davandi/SKILL.md");
    let original = skills.join(MARK);
    let at = file.display();
    let now = std::fs::read_to_string(&file).ok();
    let theirs = now
        .as_ref()
        .is_some_and(|n| Some(n) != std::fs::read_to_string(&original).ok().as_ref() && n != SKILL);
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
    fn a_skill_that_the_user_changed_is_never_replaced_unasked() {
        let dir = std::env::temp_dir().join(format!("davandi-skills-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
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
    }
}
