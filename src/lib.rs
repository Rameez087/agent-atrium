mod art;
mod atmosphere;
#[cfg(any(windows, test))]
mod auto_link;
mod board;
mod claude_registry;
#[cfg(windows)]
mod console_probe;
mod discovery;
#[cfg(windows)]
mod fullscreen;
mod habitat;
mod integration;
mod model;
mod paint;
mod room_picker;
mod rooms;
mod skins;
#[cfg(any(windows, test))]
mod tab_title;
#[cfg(windows)]
mod terminal_window;
mod ui;
#[cfg(windows)]
mod warp_tabs;
mod web;
#[cfg(windows)]
mod windows_tabs;

use clap::{Parser, Subcommand};
use model::Status;
use std::{error::Error, path::PathBuf};

#[derive(Parser)]
#[command(version, about, subcommand_negates_reqs = true)]
struct Args {
    #[command(subcommand)]
    command: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    /// Open the native window.
    Open {
        #[arg(long, value_enum, default_value_t = art::Theme::Dojo)]
        theme: art::Theme,
        #[arg(long, value_parser = clap::value_parser!(u16).range(1..=500))]
        demo: Option<u16>,
        /// Use a 640×400 window.
        #[arg(long)]
        compact: bool,
        /// Disable walking and ambient motion.
        #[arg(long)]
        still: bool,
    },
    /// Track a program in this terminal, preserving its terminal I/O.
    Run {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(last = true, required = true, num_args = 1.., allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// Set an agent status from another CLI or script.
    Set {
        id: String,
        #[arg(value_enum)]
        status: Status,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value = "")]
        detail: String,
    },
    /// Remove a saved agent row.
    Forget { id: String },
    /// Print a hook configuration to merge into an agent's settings.
    Hooks {
        #[arg(value_enum)]
        provider: integration::Provider,
    },
    #[command(hide = true)]
    Hook,
    /// Install the local Claude Code status integration.
    ClaudeSetup,
    #[cfg(windows)]
    #[command(hide = true)]
    ConsoleProbe { pid: u32 },
    /// Serve an optional read-only dashboard on 127.0.0.1.
    Serve {
        #[arg(long, default_value_t = 8765)]
        port: u16,
        #[arg(long, value_parser = clap::value_parser!(u16).range(1..=500))]
        demo: Option<u16>,
    },
    /// Render a PNG without launching a window.
    Snapshot {
        output: PathBuf,
        #[arg(long, value_enum, default_value_t = art::Theme::Dojo)]
        theme: art::Theme,
        #[arg(long, value_parser = clap::value_parser!(u16).range(1..=500))]
        demo: Option<u16>,
    },
}

fn entry(action: Option<Action>) -> Result<i32, Box<dyn Error>> {
    if matches!(&action, Some(Action::Hook)) {
        if let Ok(dir) = model::data_dir() {
            integration::hook(&dir);
        }
        return Ok(0);
    }
    if let Some(Action::Hooks { provider }) = action {
        println!(
            "{}",
            serde_json::to_string_pretty(&integration::config(provider))?
        );
        return Ok(0);
    }
    #[cfg(windows)]
    if let Some(Action::ConsoleProbe { pid }) = &action {
        console_probe::report(*pid);
        return Ok(0);
    }
    if matches!(&action, Some(Action::ClaudeSetup)) {
        integration::setup_claude()?;
        println!("Claude Code status hooks installed.");
        return Ok(0);
    }
    let dir = model::data_dir()?;
    match action.unwrap_or(Action::Open {
        theme: art::Theme::Dojo,
        demo: None,
        compact: false,
        still: false,
    }) {
        Action::Open {
            theme,
            demo,
            compact,
            still,
        } => board::desktop(&dir, theme, demo, compact, still)?,
        Action::Run { id, name, command } => {
            return Ok(integration::run(
                &dir,
                &id,
                name.as_deref().unwrap_or(&id),
                &command,
            )?);
        }
        Action::Set {
            id,
            status,
            name,
            detail,
        } => {
            let existing = if name.is_none() {
                model::load(&dir)?
                    .into_iter()
                    .find(|agent| agent.id.eq_ignore_ascii_case(&id))
            } else {
                None
            };
            let name = name
                .as_deref()
                .or_else(|| existing.as_ref().map(|a| a.name.as_str()))
                .unwrap_or(&id);
            model::put(
                &dir,
                &id,
                name,
                status,
                &detail,
                existing.as_ref().and_then(|a| a.parent.clone()),
            )?;
        }
        Action::Forget { id } => model::forget(&dir, &id)?,
        Action::Serve { port, demo } => web::serve(&dir, port, demo)?,
        Action::Snapshot {
            output,
            theme,
            demo,
        } => {
            let agents = board::source(&dir, demo, &mut discovery::Discovery::local())?;
            let mut frame = art::Frame::scaled(if paint::background(theme).is_some() {
                2
            } else {
                1
            });
            board::View::new(theme, true).draw(&mut frame, &agents, demo.is_some(), None);
            let file = std::fs::File::create(output)?;
            frame.png(std::io::BufWriter::new(file))?;
        }
        #[cfg(windows)]
        Action::ConsoleProbe { .. } => unreachable!(),
        Action::Hook | Action::Hooks { .. } | Action::ClaudeSetup => unreachable!(),
    }
    Ok(0)
}

pub fn run_cli() -> std::process::ExitCode {
    match entry(Args::parse().command) {
        Ok(code) => std::process::ExitCode::from(code.clamp(0, 255) as u8),
        Err(error) => {
            eprintln!("agent-commons: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

pub fn launch_desktop() -> std::process::ExitCode {
    match entry(None) {
        Ok(_) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            #[cfg(windows)]
            {
                use windows::{
                    core::{w, PCWSTR},
                    Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK},
                };
                let message: Vec<_> = format!("Unable to open Agent Atrium.\n\n{error}")
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                unsafe {
                    MessageBoxW(
                        None,
                        PCWSTR(message.as_ptr()),
                        w!("Agent Atrium"),
                        MB_OK | MB_ICONERROR,
                    );
                }
            }
            #[cfg(not(windows))]
            eprintln!("agent-commons: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
