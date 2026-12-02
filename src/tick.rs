//! The tick: one inference call producing the next frame — genesis path, ordinary path,
//! stand-still behaviour — plus the resilient `run` loop.

use anyhow::{Context, Result};
use std::path::Path;
use std::time::Duration;

use crate::config::{Config, DisplayMode, Theme};
use crate::display::{self, TermGuard};
use crate::provider::{ChatClient, Provider};
use crate::{render, sanitize, store};

/// Outcome of one tick. The CLI prints its effects directly; the fields are consumed
/// by the stubbed-provider tests (task 4.1) and by future changes reading tick results.
#[derive(Debug)]
#[allow(dead_code)]
pub struct TickReport {
    pub frame: Option<u32>,
    pub chronicle: Option<String>,
    pub stood_still: bool,
    pub total_tokens: Option<u64>,
}

/// The engine's standard reply contract, sent with every request. Reflects the
/// engine-locked grid; the model never controls dimensions.
pub fn standard_instruction(cols: u32, rows: u32) -> String {
    format!(
        "Advance the world by a few minutes of its time. Mostly quiet: small shifts in light, \
         weather, growth, idle movement; at most one subtle event. Reply format (mandatory): \
         the first line is the chronicle entry for this moment and starts with '#'; after it \
         come the grid lines — exactly {rows} lines of exactly {cols} ASCII characters, the \
         full scene redrawn. No code fences, no commentary."
    )
}

/// Run one tick against the real provider configured in `cfg`.
pub fn tick_once(root: &Path, world: &str, cfg: &Config, mode: DisplayMode) -> Result<TickReport> {
    let provider = Provider::new(&cfg.provider)?;
    tick_once_with(root, world, cfg, mode, &provider)
}

/// One tick with an injected client (the seam used for stubbed-provider tests).
pub fn tick_once_with(
    root: &Path,
    world: &str,
    cfg: &Config,
    mode: DisplayMode,
    client: &dyn ChatClient,
) -> Result<TickReport> {
    let dir = store::ensure_world(root, world)?;
    let theme = Theme::load(&dir, world)?;
    let (cols, rows) = (cfg.render.cols, cfg.render.rows);

    let head = store::head_number(&dir)?;
    // Fail fast on a fork collision before spending a provider call.
    store::check_no_fork(&dir, head)
        .with_context(|| format!("world \"{world}\" cannot advance from frame {head:06}"))?;

    let (system, user) = compose_request(&dir, &theme, head, cols, rows)
        .with_context(|| format!("preparing the tick for world \"{world}\""))?;

    let completion = client.chat(&system, &user)?;
    if let Some(tokens) = completion.total_tokens {
        display::print_line(&format!("[{world}] provider usage: {tokens} tokens"));
    }

    let Some(sanitized) = sanitize::sanitize(&completion.content, cols as usize, rows as usize)
    else {
        display::print_line(&format!(
            "[{world}] the world stood still: unusable model output, frame {head:06} kept"
        ));
        return Ok(TickReport {
            frame: None,
            chronicle: None,
            stood_still: true,
            total_tokens: completion.total_tokens,
        });
    };

    let n = store::append_frame(&dir, head, &sanitized.chronicle, &sanitized.grid)?;
    display::print_line(&format!("[{world}] frame {n:06}: {}", sanitized.chronicle));

    let frame = store::load_frame(&dir, n)?;
    show_frame(&dir, world, &frame, &theme, cfg, mode)?;

    Ok(TickReport {
        frame: Some(n),
        chronicle: Some(sanitized.chronicle),
        stood_still: false,
        total_tokens: completion.total_tokens,
    })
}

/// Build the (system, user) message pair: genesis when the world is empty, otherwise the
/// previous frame verbatim, the last up-to-five chronicle lines, theme flavour, and the
/// standard advance instruction.
fn compose_request(
    dir: &Path,
    theme: &Theme,
    head: u32,
    cols: u32,
    rows: u32,
) -> Result<(String, String)> {
    let system = theme.system_prompt.clone();
    let user = if head == 0 {
        let genesis = theme
            .genesis
            .as_ref()
            .context("world has no frames yet and its theme.toml has no genesis prompt")?;
        format!("{genesis}\n\n{}", standard_instruction(cols, rows))
    } else {
        let prev = store::load_frame(dir, head)?;
        let recent = store::recent_chronicles(dir, head, store::CHRONICLE_WINDOW)?;
        let mut user = format!(
            "PREVIOUS FRAME (redraw it in full, then advance it):\n{}\n",
            prev.grid.join("\n")
        );
        if !recent.is_empty() {
            user.push_str("\nRECENT CHRONICLE:\n");
            for chronicle in &recent {
                user.push_str("- ");
                user.push_str(chronicle);
                user.push('\n');
            }
        }
        if let Some(instruction) = &theme.tick_instruction {
            user.push('\n');
            user.push_str(instruction);
            user.push('\n');
        }
        user.push('\n');
        user.push_str(&standard_instruction(cols, rows));
        user
    };
    Ok((system, user))
}

/// Where an accepted frame appears, per the resolved display mode.
fn show_frame(
    dir: &Path,
    world: &str,
    frame: &store::Frame,
    theme: &Theme,
    cfg: &Config,
    mode: DisplayMode,
) -> Result<()> {
    match mode {
        DisplayMode::Terminal => display::draw_frame(world, frame, theme, cfg)?,
        DisplayMode::Wallpaper => {
            render::render_and_set_wallpaper(dir, frame, theme, cfg, true)?;
        }
        DisplayMode::Both => {
            display::draw_frame(world, frame, theme, cfg)?;
            render::render_and_set_wallpaper(dir, frame, theme, cfg, true)?;
        }
    }
    Ok(())
}

/// Tick a world forever at its theme interval, continuing past failed ticks, until
/// interrupted with Ctrl-C (clean exit 0, cursor restored, last frame left visible).
pub fn run(root: &Path, world: &str, cfg: &Config, mode: DisplayMode) -> Result<()> {
    let dir = store::ensure_world(root, world)?;
    let theme = Theme::load(&dir, world)?;
    let provider = Provider::new(&cfg.provider)?;
    let interval = Duration::from_secs(theme.interval_mins.saturating_mul(60));
    let interactive = matches!(mode, DisplayMode::Terminal | DisplayMode::Both);
    let guard = TermGuard::activate(interactive)?;

    display::print_line(&format!(
        "[{world}] running: one tick every {} min — press Ctrl-C to stop",
        theme.interval_mins
    ));

    let result = loop {
        if let Err(e) = tick_once_with(root, world, cfg, mode, &provider) {
            display::print_err_line(&format!("[{world}] tick failed: {e:#}"));
        }
        match guard.sleep(interval) {
            Ok(true) => break Ok(()), // Ctrl-C
            Ok(false) => {}
            Err(e) => break Err(e),
        }
    };
    guard.finish();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DisplayCfg, ProviderCfg, RenderCfg};
    use crate::provider::Completion;
    use crate::testing::TestWorld;
    use std::sync::Mutex;

    fn test_config() -> Config {
        Config {
            provider: ProviderCfg {
                base_url: "http://unused.invalid/v1".into(),
                model: "stub".into(),
                api_key: None,
                api_key_env: None,
                temperature: 0.5,
                payload_extra: None,
            },
            render: RenderCfg {
                cols: 20,
                rows: 6,
                font_path: "unused".into(),
                font_size: 12.0,
                fg: "#ffffff".into(),
                bg: "#000000".into(),
            },
            display: DisplayCfg {
                display: None,
                wallpaper_cmd: None,
            },
        }
    }

    fn grid(cols: usize, rows: usize, fill: char) -> Vec<String> {
        vec![fill.to_string().repeat(cols); rows]
    }

    fn reply(chronicle: &str, rows: &[&str]) -> String {
        let mut out = format!("# {chronicle}\n");
        for line in rows {
            out.push_str(line);
            out.push('\n');
        }
        out
    }

    struct Stub {
        content: String,
        calls: Mutex<Vec<(String, String)>>,
    }

    impl Stub {
        fn new(content: &str) -> Stub {
            Stub {
                content: content.to_string(),
                calls: Mutex::new(Vec::new()),
            }
        }
        fn recorded(&self) -> Vec<(String, String)> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl ChatClient for Stub {
        fn chat(&self, system: &str, user: &str) -> Result<Completion> {
            self.calls
                .lock()
                .unwrap()
                .push((system.to_string(), user.to_string()));
            Ok(Completion {
                content: self.content.clone(),
                total_tokens: Some(42),
            })
        }
    }

    /// Writes a frame file directly (bypassing the fork guard) so tests can set up history.
    fn seed_frame(world: &TestWorld, n: u32, chronicle: &str, grid: Vec<String>) {
        std::fs::create_dir_all(world.dir().join("history")).unwrap();
        let mut body = format!("# {chronicle}\n");
        for line in &grid {
            body.push_str(line);
            body.push('\n');
        }
        std::fs::write(store::frame_path(&world.dir(), n), body).unwrap();
    }

    #[test]
    fn genesis_tick_stores_frame_one() {
        let world = TestWorld::new("tick-genesis");
        let cfg = test_config();
        let stub = Stub::new(&reply("The forest wakes.", &["....T...."; 6]));

        let report = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .expect("genesis tick succeeds");

        assert_eq!(report.frame, Some(1));
        assert!(!report.stood_still);
        assert_eq!(report.total_tokens, Some(42));

        let frame = store::load_frame(&world.dir(), 1).unwrap();
        assert_eq!(frame.chronicle.as_deref(), Some("The forest wakes."));
        assert_eq!(frame.grid.len(), 6);
        assert_eq!(store::head_number(&world.dir()).unwrap(), 1);

        let (system, user) = &stub.recorded()[0];
        assert_eq!(system, "test system prompt");
        assert!(user.contains("draw the beginning"), "genesis prompt sent");
        assert!(
            !user.contains("PREVIOUS FRAME"),
            "no previous frame on genesis"
        );
        assert!(user.contains("exactly 6 lines of exactly 20"));
    }

    #[test]
    fn genesis_without_genesis_prompt_is_a_clear_error() {
        let world = TestWorld::with_theme(
            "tick-no-genesis",
            r#"
system_prompt = "s"
interval_mins = 1
"#,
        );
        let cfg = test_config();
        let stub = Stub::new(&reply("ignored", &["."; 6]));
        let err = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .expect_err("genesis tick without genesis prompt must fail");
        assert!(format!("{err:#}").contains("no genesis prompt"));
        assert!(stub.recorded().is_empty(), "no provider call was made");
    }

    #[test]
    fn ordinary_tick_sends_grid_verbatim_and_chronicle_window() {
        let world = TestWorld::new("tick-ordinary");
        let cfg = test_config();
        // Frames 1..=7 so the window check is meaningful.
        for n in 1..=7u32 {
            seed_frame(&world, n, &format!("c{n}"), grid(20, 6, 'x'));
        }
        store::set_head(&world.dir(), 7).unwrap();

        let grid_row = "y".repeat(20);
        let content = reply("The stream rises.", &[grid_row.as_str(); 6]);
        let stub = Stub::new(&content);

        let report = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .expect("ordinary tick succeeds");
        assert_eq!(report.frame, Some(8));

        let (system, user) = &stub.recorded()[0];
        assert_eq!(system, "test system prompt");
        // The previous frame's grid appears verbatim in the request.
        assert!(user.contains(&"x".repeat(20)), "frame 7's grid verbatim");
        assert!(user.contains("PREVIOUS FRAME"));
        // Chronicle window: frames 3..=7 (the last five), not 1..=2.
        assert!(user.contains("- c3") && user.contains("- c7"));
        assert!(!user.contains("- c1") && !user.contains("- c2"));
        // The brand-new chronicle is the reply, not part of the request.
        assert!(!user.contains("The stream rises."));
    }

    #[test]
    fn stand_still_writes_nothing_and_reports_ok() {
        let world = TestWorld::new("tick-stand-still");
        let cfg = test_config();
        seed_frame(&world, 1, "before", grid(20, 6, 'x'));
        store::set_head(&world.dir(), 1).unwrap();
        let before = std::fs::read(store::frame_path(&world.dir(), 1)).unwrap();

        let stub = Stub::new("The forest grows quiet as dusk settles.");
        let report = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .expect("stand-still tick exits 0");

        assert!(report.stood_still);
        assert_eq!(report.frame, None);
        assert_eq!(store::head_number(&world.dir()).unwrap(), 1);
        assert_eq!(std::fs::read(store_frame(&world)).unwrap(), before);
        assert!(!store::frame_path(&world.dir(), 2).exists());
    }

    fn store_frame(world: &TestWorld) -> std::path::PathBuf {
        store::frame_path(&world.dir(), 1)
    }

    #[test]
    fn fork_collision_is_detected_before_the_provider_call() {
        let world = TestWorld::new("tick-fork");
        let cfg = test_config();
        seed_frame(&world, 87, "old timeline", grid(20, 6, 'x'));
        seed_frame(&world, 88, "preserved future", grid(20, 6, 'x'));
        store::set_head(&world.dir(), 87).unwrap();

        let stub = Stub::new(&reply("never called", &["."; 6]));
        let err = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .expect_err("fork collision must refuse");

        assert!(format!("{err:#}").contains("fork collision"));
        assert!(stub.recorded().is_empty(), "no provider call was spent");
        assert_eq!(store::head_number(&world.dir()).unwrap(), 87);
        assert_eq!(
            store::load_frame(&world.dir(), 88)
                .unwrap()
                .chronicle
                .as_deref(),
            Some("preserved future")
        );
    }

    #[test]
    fn empty_content_stands_still_with_exit_zero() {
        let world = TestWorld::new("tick-bad-response");
        let cfg = test_config();
        struct EmptyReply;
        impl ChatClient for EmptyReply {
            fn chat(&self, _system: &str, _user: &str) -> Result<Completion> {
                Ok(Completion {
                    content: String::new(),
                    total_tokens: None,
                })
            }
        }
        // An empty content string is a valid response that sanitises to nothing:
        // stand still, exit 0, nothing written.
        let report = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &EmptyReply,
        )
        .expect("empty content stands still with exit 0");
        assert!(report.stood_still);
        assert_eq!(store::head_number(&world.dir()).unwrap(), 0);
        assert!(!store::frame_path(&world.dir(), 1).exists());
    }

    #[test]
    fn provider_error_fails_the_tick_without_writing() {
        let world = TestWorld::new("tick-provider-error");
        let cfg = test_config();
        struct FailingClient;
        impl ChatClient for FailingClient {
            fn chat(&self, _system: &str, _user: &str) -> Result<Completion> {
                Err(anyhow::anyhow!(
                    "provider returned 500 Internal Server Error"
                ))
            }
        }
        // A provider-level failure (bad status, missing content) propagates: the tick
        // exits non-zero and no frame is written.
        let err = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &FailingClient,
        )
        .expect_err("provider errors propagate");
        assert!(format!("{err:#}").contains("500"));
        assert_eq!(store::head_number(&world.dir()).unwrap(), 0);
        assert!(!store::frame_path(&world.dir(), 1).exists());
    }

    #[test]
    fn tick_report_carries_chronicle() {
        let world = TestWorld::new("tick-report");
        let cfg = test_config();
        let stub = Stub::new(&reply("A chronicle line.", &["....T...."; 6]));
        let report = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .unwrap();
        assert_eq!(report.chronicle.as_deref(), Some("A chronicle line."));
    }

    #[test]
    fn missing_world_is_a_clear_error() {
        let root = crate::testing::TempDir::new("tick-missing-world");
        let cfg = test_config();
        let stub = Stub::new(&reply("x", &["."; 6]));
        let err = tick_once_with(&root.path, "nowhere", &cfg, DisplayMode::Terminal, &stub)
            .expect_err("missing world must fail");
        assert!(format!("{err:#}").contains("nowhere"));
    }
}
