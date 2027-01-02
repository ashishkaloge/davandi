//! The keys. On a Mac they live in the Keychain and nowhere else.
//!
//! Only the background collector and the settings endpoints call this. The MCP connection
//! never does.

use anyhow::{Result, bail};
use davandi_sources::youtube::Login;

#[cfg(target_os = "macos")]
pub mod access;

/// Fine-grained keys can be limited to reading. Classic keys can't, so they are refused.
pub fn check_format(key: &str) -> Result<()> {
    if key.starts_with("ghp_") || key.starts_with("gho_") {
        bail!(
            "That's a classic key, which could also change your repos. Please make a fine-grained one."
        );
    }
    let body = key.strip_prefix("github_pat_");
    if !body
        .is_some_and(|b| b.len() > 20 && b.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
    {
        bail!(
            "That doesn't look like a fine-grained GitHub key. It should start with github_pat_."
        );
    }
    Ok(())
}

#[cfg(target_os = "macos")]
mod system {
    use super::access;
    use anyhow::{Context, Result};
    use security_framework::passwords;

    const SERVICE: &str = "davandi";
    /// errSecItemNotFound
    const NOT_FOUND: i32 = -25300;

    pub fn can_save() -> bool {
        true
    }

    pub fn load(account: &str) -> Result<Option<String>> {
        access::silent(account, || read(account))
    }

    pub(super) fn read(account: &str) -> Result<Option<String>> {
        match passwords::get_generic_password(SERVICE, account) {
            Ok(bytes) => Ok(Some(
                String::from_utf8(bytes).context("the saved key is damaged")?,
            )),
            Err(e) if e.code() == NOT_FOUND => Ok(None),
            Err(e) => Err(e).with_context(|| denied("read", account)),
        }
    }

    pub fn save(account: &str, secret: &str) -> Result<()> {
        access::silent(account, || {
            passwords::set_generic_password(SERVICE, account, secret.as_bytes())
                .with_context(|| denied("save", account))
        })
    }

    pub fn remove(account: &str) -> Result<()> {
        access::silent(account, || {
            match passwords::delete_generic_password(SERVICE, account) {
                Err(e) if e.code() != NOT_FOUND => {
                    Err(e).with_context(|| denied("remove", account))
                }
                _ => Ok(()),
            }
        })
    }

    fn denied(what: &str, account: &str) -> String {
        let kind = match account {
            super::GITHUB_ACCOUNT => "GitHub",
            super::YOUTUBE_ACCOUNT => "YouTube",
            _ => "posting",
        };
        format!("Keychain didn't let Davandi {what} your {kind} sign-in. Check Settings → General.")
    }
}

/// Elsewhere there's no store yet: a key comes from the environment and is never written down.
#[cfg(not(target_os = "macos"))]
mod system {
    use anyhow::{Result, bail};
    pub fn can_save() -> bool {
        false
    }

    fn variable(account: &str) -> String {
        format!("DAVANDI_{}_KEY", account.to_uppercase())
    }

    pub fn load(account: &str) -> Result<Option<String>> {
        Ok(std::env::var(variable(account))
            .ok()
            .filter(|k| !k.is_empty()))
    }

    pub fn save(account: &str, _: &str) -> Result<()> {
        bail!(
            "Saving a key works only on a Mac for now. Set {} instead.",
            variable(account)
        )
    }

    pub fn remove(account: &str) -> Result<()> {
        bail!("Unset {} to remove the key.", variable(account))
    }
}

#[cfg(not(debug_assertions))]
use system as store;

// A test process opts into a separate folder. A missing fixture must never
// fall back to real credentials, including on a developer's Mac.
#[cfg(debug_assertions)]
mod store {
    use super::system;
    use anyhow::{Result, ensure};
    use std::{fs, path::PathBuf};

    fn folder() -> Option<PathBuf> {
        let dir = PathBuf::from(std::env::var_os("DAVANDI_DATA_DIR")?);
        (std::env::var("DAVANDI_TEST_STORE").as_deref() == Ok("1")).then(|| dir.join("keys"))
    }

    pub fn can_save() -> bool {
        folder().is_some() || system::can_save()
    }

    fn file(account: &str) -> Result<Option<PathBuf>> {
        let Some(dir) = folder() else { return Ok(None) };
        ensure!(
            account
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')),
            "Invalid test account"
        );
        Ok(Some(dir.join(account)))
    }

    pub fn load(account: &str) -> Result<Option<String>> {
        let Some(path) = file(account)? else {
            return system::load(account);
        };
        match fs::read_to_string(path) {
            Ok(key) => Ok(Some(key)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(account: &str, secret: &str) -> Result<()> {
        let Some(path) = file(account)? else {
            return system::save(account, secret);
        };
        Ok(fs::write(path, secret)?)
    }

    pub fn remove(account: &str) -> Result<()> {
        let Some(path) = file(account)? else {
            return system::remove(account);
        };
        Ok(fs::remove_file(path)?)
    }
}

pub use store::can_save;

/// The names of the entries. The first one has been in use since version 0.1.
const GITHUB_ACCOUNT: &str = "github";
const YOUTUBE_ACCOUNT: &str = "youtube";

pub fn load() -> Result<Option<String>> {
    store::load(GITHUB_ACCOUNT)
}

pub fn save(key: &str) -> Result<()> {
    store::save(GITHUB_ACCOUNT, key)
}

pub fn remove() -> Result<()> {
    store::remove(GITHUB_ACCOUNT)
}

/// The Google sign-in, with the user's own client, as one entry.
pub fn load_youtube() -> Result<Option<Login>> {
    Ok(store::load(YOUTUBE_ACCOUNT)?
        .map(|s| serde_json::from_str(&s))
        .transpose()?)
}

pub fn save_youtube(login: &Login) -> Result<()> {
    store::save(YOUTUBE_ACCOUNT, &serde_json::to_string(login)?)
}

pub fn remove_youtube() -> Result<()> {
    store::remove(YOUTUBE_ACCOUNT)
}

/// An account that Davandi posts to, under the platform's own name. YouTube and GitHub have
/// entries of their own above, which only read, so the names must never meet.
fn posting(platform: &str) -> String {
    format!("post_{platform}")
}

pub fn load_posting(platform: &str) -> Result<Option<String>> {
    store::load(&posting(platform))
}

pub fn save_posting(platform: &str, login: &str) -> Result<()> {
    store::save(&posting(platform), login)
}

pub fn remove_posting(platform: &str) -> Result<()> {
    store::remove(&posting(platform))
}

#[cfg(test)]
mod tests {
    use super::check_format;

    #[test]
    fn takes_only_fine_grained_keys() {
        assert!(check_format("github_pat_11ABCDEFG0123456789_abcdefghijkl").is_ok());
        for bad in [
            "",
            "ghp_0123456789012345678901234567890123456",
            "github_pat_",
            "github_pat_11ABC DEF0123456789012345",
            "hello",
        ] {
            assert!(check_format(bad).is_err(), "{bad}");
        }
    }

    // Run only via scripts/check-keychain.sh, on a disposable hosted Mac.
    #[cfg(all(target_os = "macos", not(debug_assertions)))]
    #[test]
    #[ignore = "requires two independently signed release test builds"]
    fn keychain_upgrade() -> anyhow::Result<()> {
        use super::system;
        use anyhow::ensure;
        use security_framework::os::macos::keychain::SecKeychain;
        use std::env::var;

        ensure!(var("GITHUB_ACTIONS")? == "true" && var("RUNNER_ENVIRONMENT")? == "github-hosted");
        let id = var("DAVANDI_PROBE_ID")?;
        ensure!(id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()));
        let account = format!("post_x_{id}");
        let sample = format!("fixture-{id}");
        let step = var("DAVANDI_PROBE_STEP")?;
        // Changing this compile-time flag changes the signed executable, as an update does.
        let updated = option_env!("DAVANDI_PROBE_UPDATE").is_some();
        ensure!(updated == step.starts_with("new-"));
        // Both signed executables have the same version. Use the real startup
        // decision on a disposable history, without answering a system dialog.
        if matches!(step.as_str(), "save" | "read" | "new-upgrade") {
            let path = std::path::PathBuf::from(var("DAVANDI_PROBE_DB")?);
            ensure!(path.starts_with(var("RUNNER_TEMP")?));
            let db = davandi_history::db::Db::open(&path)?;
            if updated {
                ensure!(!crate::update::started(&db, false)?);
            }
            let review = crate::update::started(&db, true)?;
            ensure!(review == updated);
            ensure!(!crate::update::started(&db, true)?);
            if updated {
                println!("Recognised the same-version rebuild once.");
            }
        }
        super::access::silent(&account, || {
            ensure!(!SecKeychain::user_interaction_allowed()?);
            ensure!(
                !std::thread::spawn(SecKeychain::user_interaction_allowed)
                    .join()
                    .unwrap()?
            );
            Ok(())
        })?;
        if matches!(step.as_str(), "save" | "new-save") {
            ensure!(system::load(&account)?.is_none());
            system::save(&account, &sample)?;
        }
        match system::load(&account) {
            Ok(value) => ensure!(
                value.as_ref() == Some(&sample),
                "Missing or changed fixture"
            ),
            Err(error) => {
                // Only the cross-build read may require fresh authorisation.
                if step == "new-upgrade" && super::access::blocked(&error) {
                    ensure!(super::access::is_blocked(&account));
                    let db = davandi_history::db::Db::in_memory();
                    let saved = serde_json::json!([{"key":id,"name":"Fixture"}]);
                    db.set_meta(
                        &davandi_posting::platforms::others("x"),
                        Some(&saved.to_string()),
                    )?;
                    let db = std::sync::Mutex::new(db);
                    super::access::check_saved(&db, false)?;
                    let db = davandi_history::lock(&db);
                    let pending = super::access::pending(&db)?;
                    use crate::account_health::{Viewer, report};
                    let health = report(&db, Viewer::Agent(None))?;
                    ensure!(health["accounts"][0]["keychain_blocked"] == true);
                    ensure!(health["accounts"][0]["ready"] == false);
                    ensure!(pending.as_array().is_some_and(|items| items.len() == 1));
                    ensure!(
                        !pending.to_string().contains(&sample)
                            && !pending.to_string().contains(&account)
                    );
                    println!("Keychain read blocked with prompts disabled. Recovery offered.");
                    return Ok(());
                }
                return Err(error);
            }
        }
        if matches!(step.as_str(), "cleanup" | "new-cleanup") {
            system::remove(&account)?;
            ensure!(system::load(&account)?.is_none());
        }
        println!("Keychain fixture verified");
        Ok(())
    }
}
