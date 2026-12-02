//! ASCII World Engine (`ascii-we`): an evolving ASCII world driven by inference.
//!
//! Skeleton only — verbs report themselves as unimplemented and exit non-zero.
//! Implementation proceeds per `openspec/changes/add-world-engine-core/tasks.md`.

mod config;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

use crate::config::DisplayMode;

#[derive(Parser)]
#[command(
    name = "ascii-we",
    version,
    about = "An evolving ASCII world driven by inference, living in your terminal"
)]
struct Cli {
    /// Path to the engine config file (default ./config.toml)
    #[arg(long, default_value = "config.toml")]
    config: PathBuf,

    /// Override the configured display mode on viewing verbs
    #[arg(long, value_enum)]
    mode: Option<DisplayMode>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Advance a world one tick (model call, new frame, display)
    Tick { world: String },
    /// Tick a world forever at its theme interval
    Run { world: String },
    /// List worlds and their current frame number
    List,
    /// Move HEAD back to a frame (non-destructive; old future stays replayable)
    Revert {
        world: String,
        /// Frame number to make current
        #[arg(long)]
        to: u32,
    },
    /// Render a frame (default: HEAD) to current.png without ticking
    Show {
        world: String,
        /// Frame number to render (default: HEAD)
        #[arg(long)]
        frame: Option<u32>,
        /// Whether to run the wallpaper hook after rendering
        #[arg(long, default_value_t = true)]
        wallpaper: bool,
    },
    /// Terminal flipbook replay of a frame range
    Play {
        world: String,
        /// First frame to play
        #[arg(long, default_value_t = 1)]
        from: u32,
        /// Last frame to play (default: HEAD)
        #[arg(long)]
        to: Option<u32>,
        /// Pause between frames, milliseconds
        #[arg(long, default_value_t = 800)]
        delay_ms: u64,
    },
}

fn unimplemented(verb: &str, task: &str) -> Result<()> {
    anyhow::bail!(
        "{verb} is not implemented yet — see openspec/changes/add-world-engine-core/tasks.md ({task})"
    )
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Tick { .. } => unimplemented("tick", "4.1"),
        Command::Run { .. } => unimplemented("run", "4.2"),
        Command::List => unimplemented("list", "7.1"),
        Command::Revert { .. } => unimplemented("revert", "3.3"),
        Command::Show { .. } => unimplemented("show", "6.3"),
        Command::Play { .. } => unimplemented("play", "5.5"),
    }
}
