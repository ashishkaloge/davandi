//! Starts Davandi quietly at login on a Mac, through a LaunchAgent in the user's own folder.

use anyhow::{Context, Result, bail};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

const LABEL: &str = "com.davandi.app";

/// macOS starts whatever has a file here at the next login.
fn login_item() -> Result<PathBuf> {
    if !cfg!(target_os = "macos") {
        bail!("Starting at login is only set up for Macs so far.");
    }
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
    Ok(home
        .join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist")))
}

/// None where Davandi can't start at login at all.
pub fn is_on() -> Option<bool> {
    login_item().ok().map(|f| f.exists())
}

/// The switch in Settings. It decides about the next login and leaves this run alone, since
/// taking the running job away from macOS would stop the page the user is looking at.
pub fn set_for_next_login(on: bool, port: u16) -> Result<()> {
    save_login_item(&login_item()?, on, &std::env::current_exe()?, port)
}

fn save_login_item(file: &Path, on: bool, program: &Path, port: u16) -> Result<()> {
    if !on {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(e).context("can't remove the login item")
            }
            _ => Ok(()),
        };
    }
    std::fs::create_dir_all(file.parent().context("no LaunchAgents folder")?)?;
    std::fs::write(file, plist_for(&program.to_string_lossy(), port))
        .context("can't write the login item")
}

/// `davandi autostart on` and `off`, which also start or stop the background copy right away.
pub fn set(on: bool, port: u16) -> Result<()> {
    let plist = login_item()?;
    let id = Command::new("/usr/bin/id")
        .arg("-u")
        .output()
        .context("can't run id")?;
    let domain = format!("gui/{}", String::from_utf8_lossy(&id.stdout).trim());

    // Clears an older copy first. It fails harmlessly when there is none.
    let _ = Command::new("/bin/launchctl")
        .args(["bootout", &format!("{domain}/{LABEL}")])
        .output();
    if !on {
        save_login_item(&plist, false, Path::new(""), port)?;
        println!("Davandi no longer starts by itself.");
        return Ok(());
    }

    // The old copy needs a moment to let go of the port. Anything else on it is another Davandi,
    // which would keep the new one from starting.
    let free = || TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok();
    if !(0..50).any(|_| {
        free() || {
            sleep(Duration::from_millis(100));
            false
        }
    }) {
        bail!(
            "Davandi is already running in another window. Stop it there with Ctrl+C, then try again."
        );
    }

    let program = std::env::current_exe().context("can't tell where Davandi is")?;
    save_login_item(&plist, true, &program, port)?;
    let out = Command::new("/bin/launchctl")
        .args(["bootstrap", &domain])
        .arg(&plist)
        .output()
        .context("can't run launchctl")?;
    if !out.status.success() {
        bail!(
            "macOS didn't start it: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    println!("Davandi now runs in the background and starts at login. Keep the file where it is:");
    println!("  {}", program.display());
    sleep(Duration::from_secs(1));
    crate::open_browser(&format!("http://localhost:{port}"));
    Ok(())
}

fn plist_for(program: &str, port: u16) -> String {
    let program = program
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array><string>{program}</string><string>--no-open</string><string>--port</string><string>{port}</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
  <key>ProcessType</key><string>Background</string>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn plist_escapes_the_path() {
        let p = super::plist_for("/Users/a&b/davandi", 4747);
        assert!(p.contains("<string>/Users/a&amp;b/davandi</string>"));
    }

    #[test]
    fn the_login_item_can_be_switched_on_and_off_twice() {
        let dir = std::env::temp_dir().join(format!("davandi-login-{}", std::process::id()));
        let file = dir.join("LaunchAgents/com.davandi.app.plist");
        let program = std::path::Path::new("/x/davandi");
        for on in [true, true, false, false] {
            super::save_login_item(&file, on, program, 4747).unwrap();
            assert_eq!(file.exists(), on);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
