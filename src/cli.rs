//! Clap CLI types for `ascii-we`.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "ascii-we",
    version,
    about = "An evolving ASCII world driven by inference, living in your terminal"
)]
pub struct Cli {
    /// Path to the engine config file (default ./config.toml)
    #[arg(long, global = true, default_value = "config.toml")]
    pub config: PathBuf,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Advance a world one tick (model call, new frame, terminal view)
    Tick { world: String },
    /// Tick a world forever at its theme interval
    Run { world: String },
    /// List worlds and their current frame number
    List,
    /// Move HEAD back to a frame (non-destructive; later frames stay replayable)
    Revert {
        world: String,
        /// Frame number to make current
        #[arg(long)]
        to: u32,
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
    /// Summarise a world's recorded provider usage and cost (reads usage.jsonl only)
    Cost { world: String },
}
