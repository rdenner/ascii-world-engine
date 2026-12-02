//! ASCII World Engine (`ascii-we`): an evolving ASCII world driven by inference.
//!
//! CLI parse + dispatch; the verbs live in their modules per design.md's module layout.
//! Implementation proceeds per `openspec/changes/add-world-engine-core/tasks.md`.

mod cli;
mod config;
mod display;
mod lexicon;
mod provider;
mod render;
mod sanitize;
mod store;
#[cfg(test)]
mod testing;
mod tick;
mod usage;

use anyhow::{bail, Result};
use clap::Parser;

use crate::cli::{Cli, Command};
use crate::config::{resolve_display_mode, Config, DisplayMode, Theme};

fn main() -> Result<()> {
    let cli = Cli::parse();
    run(cli)
}

fn run(cli: Cli) -> Result<()> {
    let worlds = store::worlds_root();
    match cli.command {
        // list and revert work on world state alone; they do not need config.toml
        // (a fresh clone can list worlds before any configuration exists).
        Command::List => {
            for (name, head) in store::list_worlds(&worlds)? {
                println!("{name}  (frame {head:06})");
            }
            Ok(())
        }
        Command::Revert { world, to } => {
            let dir = store::ensure_world(&worlds, &world)?;
            store::revert(&dir, to)?;
            println!(
                "[{world}] HEAD moved to {to:06} — later frames are preserved and replayable; \
                 ticking now forks a new timeline from {to:06}"
            );
            Ok(())
        }
        // cost reads the usage log only; like list/revert it does not need config.toml
        Command::Cost { world } => {
            let dir = store::world_dir(&worlds, &world);
            if !dir.is_dir() {
                bail!(
                    "world \"{world}\" does not exist under {}",
                    worlds.display()
                );
            }
            let path = usage::log_path(&dir);
            if !path.exists() {
                println!(
                    "[{world}] no usage recorded yet — each tick appends one line to {}",
                    path.display()
                );
                return Ok(());
            }
            let summary = usage::summarize(&dir, usage::now_secs())?;
            print!("{}", usage::format_summary(&world, &summary));
            Ok(())
        }
        Command::Tick { world } => {
            let cfg = Config::load(&cli.config)?;
            let mode = resolve_display_mode(cfg.display.display, cli.mode);
            tick::tick_once(&worlds, &world, &cfg, mode)?;
            Ok(())
        }
        Command::Run { world } => {
            let cfg = Config::load(&cli.config)?;
            let mode = resolve_display_mode(cfg.display.display, cli.mode);
            tick::run(&worlds, &world, &cfg, mode)
        }
        Command::Show {
            world,
            frame,
            wallpaper,
        } => {
            let cfg = Config::load(&cli.config)?;
            let mode = resolve_display_mode(cfg.display.display, cli.mode);
            let dir = store::ensure_world(&worlds, &world)?;
            let theme = Theme::load(&dir, &world)?;
            let n = match frame {
                Some(n) => n,
                None => store::head_number(&dir)?,
            };
            if n == 0 {
                bail!("world \"{world}\" has no frames yet — run a tick first");
            }
            let frame = store::load_frame(&dir, n)?;
            // HEAD is untouched: show renders on demand without ticking.
            let png = render::render_and_set_wallpaper(&dir, &frame, &theme, &cfg, wallpaper)?;
            println!("[{world}] rendered frame {n:06} -> {}", png.display());
            if matches!(mode, DisplayMode::Terminal | DisplayMode::Both) {
                display::draw_frame(&world, &frame, &theme, &cfg)?;
            }
            Ok(())
        }
        Command::Play {
            world,
            from,
            to,
            delay_ms,
        } => {
            let cfg = Config::load(&cli.config)?;
            let dir = store::ensure_world(&worlds, &world)?;
            let theme = Theme::load(&dir, &world)?;
            let to = to.unwrap_or_else(|| store::head_number(&dir).unwrap_or(from));
            display::play(&dir, &world, from, to, delay_ms, &theme, &cfg)
        }
    }
}
