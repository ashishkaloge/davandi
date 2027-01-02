//! Davandi: your GitHub numbers, kept for good, for you and your AI agents.

mod account_health;
mod accounts;
mod autostart;
mod brands;
mod key;
mod library;
mod mcp;
mod notify;
mod performance;
mod planning;
mod posting_times;
mod posts;
mod routing;
mod skills;
mod social;
mod source_inbox;
mod startup;
mod sync;
mod update;
mod web;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use davandi_history::{db, lock};
use std::io::{ErrorKind, IsTerminal};
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};

#[derive(Parser)]
#[command(
    version,
    about = "Your GitHub and YouTube numbers and your posts, for you and your AI agents."
)]
struct Cli {
    /// Port for the dashboard on this computer
    #[arg(long, default_value_t = 4747)]
    port: u16,
    /// Don't open the dashboard in the browser
    #[arg(long)]
    no_open: bool,
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Quietly start or reuse this dashboard for an existing installation
    Start,
    /// Start a local MCP server for an agent
    Mcp {
        /// Stable profile selected in the MCP client configuration
        #[arg(long, value_parser = routing::profile)]
        agent: Option<String>,
        /// Start the dashboard on this port when the first tool is used
        #[arg(long, value_name = "PORT", value_parser = clap::value_parser!(u16).range(1..))]
        start_on_use: Option<u16>,
    },
    /// Run in the background and start at login
    Autostart { state: OnOff },
    /// Give Claude Code and Codex Davandi's skill, which you can then change
    Skills { act: SkillAct },
}

#[derive(Clone, Copy, ValueEnum)]
enum OnOff {
    On,
    Off,
}

#[derive(Clone, Copy, ValueEnum)]
enum SkillAct {
    /// Never replaces one that you changed
    Install,
    /// Puts the original back and keeps yours beside it
    Reset,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Some(Cmd::Start) => {
            startup::ensure(cli.port, &db::default_path()?)?;
            println!("Davandi is ready at http://localhost:{}", cli.port);
            Ok(())
        }
        Some(Cmd::Mcp {
            agent,
            start_on_use,
        }) => mcp::serve(db::default_path()?, agent, start_on_use).await,
        Some(Cmd::Autostart { state }) => autostart::set(matches!(state, OnOff::On), cli.port),
        Some(Cmd::Skills { act }) => {
            for line in skills::install(matches!(act, SkillAct::Reset))? {
                println!("{line}");
            }
            Ok(())
        }
        None => serve(cli.port, !cli.no_open).await,
    }
}

async fn serve(port: u16, open: bool) -> Result<()> {
    let url = format!("http://localhost:{port}");
    let listener = match tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
        Ok(l) => l,
        Err(e) if e.kind() == ErrorKind::AddrInUse => {
            println!("Port {port} is taken, most likely by Davandi itself. Opening {url}");
            if open {
                open_browser(&url);
            }
            return Ok(());
        }
        Err(e) => return Err(e).context(format!("can't listen on port {port}")),
    };
    let path = db::default_path()?;
    let _dashboard = startup::claim(&path)?;
    let db = Arc::new(Mutex::new(db::Db::open(&path)?));
    if !key::can_save() {
        // Where the key comes from the environment, there's no moment when it gets saved.
        let has = key::load()?.map(|_| "1");
        lock(&db).set_meta("has_key", has)?;
        let youtube = key::load_youtube()?.map(|_| "1");
        lock(&db).set_meta("youtube_connected", youtube)?;
    }
    sync::expire_youtube(&mut lock(&db), chrono::Utc::now())?;
    let manual = open && std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    let manual_update = update::started(&lock(&db), manual)?;
    #[cfg(target_os = "macos")]
    key::access::begin_check(&lock(&db))?;
    posts::start(&db)?;
    let syncer = Arc::new(sync::Syncer::new(db));
    tokio::spawn(Arc::clone(&syncer).run(manual_update));

    println!("Davandi is running at {url}. Press Ctrl+C to stop.");
    if open {
        open_browser(&url);
    }
    axum::serve(listener, web::app(syncer, port))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    // A sync may still be waiting on the network. Everything it finished is already saved.
    std::process::exit(0)
}

fn open_browser(url: &str) {
    let program = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(url).spawn();
}
