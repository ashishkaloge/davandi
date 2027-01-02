//! On-demand startup for local clients. No login item, network discovery or browser.
use anyhow::{Context, Result, ensure};
use davandi_history::db::{Db, create_private_dir};
use serde::Deserialize;
use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Ad hoc signed Mac builds can change without a version bump. Compare the
/// executable itself, so a symlink, move or timestamp change doesn't count.
#[cfg(target_os = "macos")]
pub fn build_id() -> std::io::Result<String> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut file = File::open(std::env::current_exe()?)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(URL_SAFE_NO_PAD.encode(hash.finalize()));
        }
        hash.update(&buffer[..n]);
    }
}

/// Hold this until exit, and take it before the data is opened, because opening can update it.
/// Different ports can otherwise run recovery and delivery against the same database. The OS
/// releases the lock even after a power loss.
pub fn claim(database: &Path) -> Result<File> {
    if let Some(dir) = database.parent() {
        create_private_dir(dir)?;
    }
    let file = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(database.with_extension("lock"))?;
    file.try_lock().context(
        "Another Davandi dashboard is using this data folder. Check the configured port.",
    )?;
    Ok(file)
}

/// The data for one call by an agent.
pub fn open(path: &Path) -> Result<Db> {
    ensure!(
        path.is_file(),
        "Davandi hasn't been started yet. Ask the user to open it once."
    );
    Db::open_read_only(path)?.check_current()?;
    Db::open(path)
}

#[derive(Deserialize)]
struct Status {
    program: PathBuf,
    data_file: PathBuf,
}

fn ready(port: u16, path: &Path) -> Result<bool> {
    let client = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .new_agent();
    let url = format!("http://127.0.0.1:{port}/api/status");
    let mut response = match client.get(url).call() {
        Err(ureq::Error::Io(e)) if e.kind() == ErrorKind::ConnectionRefused => return Ok(false),
        r => r.with_context(|| {
            format!("Cannot verify Davandi on port {port}. Check the MCP settings.")
        })?,
    };
    ensure!(
        response.status().is_success(),
        "Another app is using port {port}."
    );
    let status: Status = response
        .body_mut()
        .read_json()
        .context("This port did not return a Davandi status.")?;
    ensure!(
        status.data_file == path && status.program == std::env::current_exe()?,
        "A different Davandi installation is using port {port}. Check the executable and data folder."
    );
    Ok(true)
}

pub fn ensure(port: u16, path: &Path) -> Result<()> {
    ensure!(port != 0, "Choose a fixed dashboard port.");
    let running = ready(port, path)?;
    ensure!(
        path.is_file(),
        "Open this Davandi installation once to set up its data before using agent startup."
    );
    // The one that runs can be from before an update.
    Db::open_read_only(path)?.check_current()?;
    if running {
        return Ok(());
    }
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.args(["--no-open", "--port", &port.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().context("Cannot start Davandi.")?;
    // An MCP server can outlive the dashboard. Reap the child on exit.
    std::thread::spawn(move || {
        let _ = child.wait();
    });

    // Another client may have won the bind. Either way, verify the responder.
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
        if ready(port, path)? {
            return Ok(());
        }
    }
    anyhow::bail!(
        "Davandi didn't start on port {port}. Check for another dashboard using this data folder."
    )
}
