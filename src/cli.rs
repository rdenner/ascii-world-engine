//! Clap CLI types for `ascii-we`.
//!
//! `--config` and `--mode` are global so both `ascii-we --mode terminal run forest` and
//! `ascii-we run forest --mode terminal` parse (task 7.1's per-invocation override).

use crate::config::DisplayMode;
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

    /// Override the configured display mode (terminal | wallpaper | both)
    #[arg(long, value_enum, global = true)]
    pub mode: Option<DisplayMode>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Advance a world one tick (model call, new frame, display)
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
    /// Render a frame (default: HEAD) to current.png without ticking
    Show {
        world: String,
        /// Frame number to render (default: HEAD)
        #[arg(long)]
        frame: Option<u32>,
        /// Whether to run the wallpaper hook after rendering
        #[arg(
            long,
            num_args(0..=1),
            default_value_t = true,
            default_missing_value = "true"
        )]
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
    /// Summarise a world's recorded provider usage and cost (reads usage.jsonl only)
    Cost { world: String },
}
