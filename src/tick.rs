//! The tick: one inference call producing the next frame — genesis path, ordinary path,
//! stand-still behaviour — plus the resilient `run` loop.

use anyhow::{Context, Result};
use std::path::Path;
use std::time::Duration;

use crate::config::{Config, DisplayMode, Theme};
use crate::display::{self, TermGuard};
use crate::provider::{ChatClient, Provider, Usage};
use crate::{lexicon, render, sanitize, store, usage};

/// Outcome of one tick. The CLI prints its effects directly; the fields are consumed
/// by the stubbed-provider tests (task 4.1) and by future changes reading tick results.
#[derive(Debug)]
#[allow(dead_code)]
pub struct TickReport {
    pub frame: Option<u32>,
    pub chronicle: Option<String>,
    pub stood_still: bool,
    pub usage: Option<Usage>,
}

/// The engine's standard reply contract, sent with every request. Reflects the
/// engine-locked grid; the model never controls dimensions. The optional `~~~blocks`
/// fence (add-world-memory) lets the model register new recurring structures.
pub fn standard_instruction(cols: u32, rows: u32) -> String {
    format!(
        "Advance the world by a few minutes of its time. Mostly quiet: small shifts in light, \
         weather, growth, idle movement; at most one subtle event. Reply format (mandatory): \
         the first line is the chronicle entry for this moment and starts with '#'; after it \
         come the grid lines — exactly {rows} lines of exactly {cols} ASCII characters, the \
         full scene redrawn. No code fences, no commentary. Optionally, after the grid, name \
         any NEW recurring structure you introduced in a '~~~blocks' fence — one entry per \
         block: 'name — short description' on its own line (one-word name), then its current \
         ASCII stencil indented two spaces (at most 8 rows of 24 columns); for example: \
         '~~~blocks' / 'broadleaf — the old broadleaf by the stream' / '  \\\\T/' / '~~~'. \
         Skip structures already listed under KNOWN SHAPES."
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
    let lexicon = load_lexicon(&dir, world);

    let head = store::head_number(&dir)?;
    // Fail fast on a fork collision before spending a provider call.
    store::check_no_fork(&dir, head)
        .with_context(|| format!("world \"{world}\" cannot advance from frame {head:06}"))?;

    let (system, user) = compose_request(&dir, &theme, head, cols, rows, &lexicon)
        .with_context(|| format!("preparing the tick for world \"{world}\""))?;

    let completion = match client.chat(&system, &user) {
        Ok(completion) => {
            let cost = usage::cost_usd(
                completion.usage.as_ref().unwrap_or(&Usage::default()),
                cfg.provider.cost_per_mtok_input,
                cfg.provider.cost_per_mtok_output,
            );
            // Enriched usage line replaces the bare token total (spec: cost-reporting).
            if let Some(line) = usage::format_usage_line(world, completion.usage.as_ref(), cost) {
                display::print_line(&line);
            }
            completion
        }
        Err(e) => {
            // The call failed but may still have billed server-side; record it.
            log_usage(
                &dir,
                usage::UsageRecord::error(usage::now_secs(), &format!("{e:#}")),
            );
            return Err(e);
        }
    };

    // The blocks fence is split off before sanitisation: the grid contract is unchanged.
    let (art_body, blocks_section) = sanitize::extract_blocks(&completion.content);

    let Some(sanitized) = sanitize::sanitize(&art_body, cols as usize, rows as usize) else {
        display::print_line(&format!(
            "[{world}] the world stood still: unusable model output, frame {head:06} kept"
        ));
        log_call(&dir, cfg, "stood-still", None, completion.usage.as_ref());
        return Ok(TickReport {
            frame: None,
            chronicle: None,
            stood_still: true,
            usage: completion.usage,
        });
    };

    let n = store::append_frame(&dir, head, &sanitized.chronicle, &sanitized.grid)?;
    display::print_line(&format!("[{world}] frame {n:06}: {}", sanitized.chronicle));

    // The frame is written: memory only ever reflects worlds that actually advanced.
    let block_lines: Vec<&str> = blocks_section.iter().map(String::as_str).collect();
    register_blocks(&dir, world, &lexicon, &block_lines, n);

    let frame = store::load_frame(&dir, n)?;
    show_frame(&dir, world, &frame, &theme, cfg, mode)?;

    log_call(&dir, cfg, "frame", Some(n), completion.usage.as_ref());

    Ok(TickReport {
        frame: Some(n),
        chronicle: Some(sanitized.chronicle),
        stood_still: false,
        usage: completion.usage,
    })
}

/// Append one usage record. The log is observational: a failure to write it warns and
/// carries on rather than failing a tick that already succeeded at the provider.
fn log_usage(dir: &Path, record: usage::UsageRecord) {
    if let Err(e) = usage::append(dir, &record) {
        display::print_err_line(&format!("warning: could not write usage log: {e:#}"));
    }
}

/// Record a completed (billed) call with its computed cost, if prices are configured.
fn log_call(
    dir: &Path,
    cfg: &Config,
    outcome: &str,
    frame: Option<u32>,
    usage_split: Option<&Usage>,
) {
    let cost = usage_split.and_then(|u| {
        usage::cost_usd(
            u,
            cfg.provider.cost_per_mtok_input,
            cfg.provider.cost_per_mtok_output,
        )
    });
    log_usage(
        dir,
        usage::UsageRecord::call(usage::now_secs(), outcome, frame, usage_split, cost),
    );
}

/// Build the (system, user) message pair: genesis when the world is empty, otherwise the
/// previous frame verbatim, the theme's chronicle window, the lexicon legend, theme
/// flavour, and the standard advance instruction. Genesis never carries a legend.
fn compose_request(
    dir: &Path,
    theme: &Theme,
    head: u32,
    cols: u32,
    rows: u32,
    lexicon: &lexicon::Lexicon,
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
        let window = theme.chronicle_window.unwrap_or(store::CHRONICLE_WINDOW);
        let recent = store::recent_chronicles(dir, head, window)?;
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
        if let Some(legend) = lexicon::format_legend(lexicon) {
            user.push('\n');
            user.push_str(&legend);
        } else {
            // Bootstrap invitation (design.md decision 8): gone once the legend exists.
            user.push_str(
                "\nSHAPE REGISTRY: no shapes are named yet. If the scene contains recurring \
                 structures worth naming (a tree, a bird, a building), register one or two in \
                 a '~~~blocks' fence this tick — one-word name, a dash, a short description, \
                 then the shape's ASCII stencil indented two spaces.\n",
            );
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

/// Tolerant lexicon load (design.md decision 7): a corrupt file must not freeze the
/// world — warn, rename it aside, and continue with an empty registry.
fn load_lexicon(dir: &Path, world: &str) -> lexicon::Lexicon {
    match lexicon::load(dir) {
        Ok(lex) => lex,
        Err(e) => {
            display::print_err_line(&format!(
                "[{world}] warning: ignoring unreadable lexicon: {e:#}"
            ));
            let path = lexicon::path(dir);
            let _ = std::fs::rename(&path, path.with_extension("toml.bad"));
            lexicon::Lexicon::default()
        }
    }
}

/// Persist the reply's valid block entries onto the world's lexicon. Failures warn and
/// carry on: memory is a bonus, never a reason to fail an otherwise-good tick.
fn register_blocks(
    dir: &Path,
    world: &str,
    lexicon: &lexicon::Lexicon,
    block_lines: &[&str],
    frame: u32,
) {
    let parsed = lexicon::parse_section(block_lines, frame);
    if parsed.is_empty() {
        return;
    }
    let mut updated = lexicon.clone();
    updated.upsert(parsed);
    if let Err(e) = lexicon::save(dir, &updated) {
        display::print_err_line(&format!("[{world}] warning: could not save lexicon: {e:#}"));
    }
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
    use crate::usage::UsageRecord;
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
                cost_per_mtok_input: Some(0.16),
                cost_per_mtok_output: Some(0.45),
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
                usage: Some(crate::provider::Usage {
                    prompt_tokens: Some(100),
                    completion_tokens: Some(200),
                    reasoning_tokens: Some(50),
                    total_tokens: Some(300),
                }),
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
        let report_usage = report.usage.expect("stub reports usage");
        assert_eq!(report_usage.total_tokens, Some(300));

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
                    usage: None,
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

    // ---- usage log behaviour (add-cost-reporting, task 2.1) ----

    fn read_log(world: &TestWorld) -> Vec<UsageRecord> {
        let path = crate::usage::log_path(&world.dir());
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("usage log at {}", path.display()));
        text.lines()
            .map(|l| serde_json::from_str(l).expect("valid JSONL line"))
            .collect()
    }

    #[test]
    fn frame_tick_logs_a_costed_record() {
        let world = TestWorld::new("usage-frame");
        let cfg = test_config();
        let stub = Stub::new(&reply("Growth.", &["....T...."; 6]));
        tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .unwrap();

        let records = read_log(&world);
        assert_eq!(records.len(), 1, "exactly one line per completed call");
        assert_eq!(records[0].outcome, "frame");
        assert_eq!(records[0].frame, Some(1));
        let tokens = records[0].tokens.as_ref().expect("stub reports usage");
        assert_eq!(tokens.prompt, Some(100));
        assert_eq!(tokens.completion, Some(200));
        assert_eq!(tokens.reasoning, Some(50));
        // cost = 100/1M*0.16 + 200/1M*0.45
        let cost = records[0].cost_usd.expect("prices configured");
        assert!((cost - (100.0 / 1e6 * 0.16 + 200.0 / 1e6 * 0.45)).abs() < 1e-12);
        assert!(records[0].error.is_none());
    }

    #[test]
    fn stand_still_logs_the_billed_call() {
        let world = TestWorld::new("usage-stand-still");
        let cfg = test_config();
        seed_frame(&world, 1, "before", grid(20, 6, 'x'));
        store::set_head(&world.dir(), 1).unwrap();
        let stub = Stub::new("prose only, no grid");
        let report = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .unwrap();
        assert!(report.stood_still);

        let records = read_log(&world);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].outcome, "stood-still");
        assert_eq!(records[0].frame, None, "no frame was written");
        assert!(records[0].tokens.is_some(), "the provider billed this call");
    }

    #[test]
    fn provider_error_logs_without_usage() {
        let world = TestWorld::new("usage-error");
        let cfg = test_config();
        struct FailingClient;
        impl ChatClient for FailingClient {
            fn chat(&self, _system: &str, _user: &str) -> Result<Completion> {
                Err(anyhow::anyhow!("provider returned 503 Service Unavailable"))
            }
        }
        let err = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &FailingClient,
        )
        .expect_err("provider errors propagate");

        let records = read_log(&world);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].outcome, "error");
        assert_eq!(records[0].tokens, None, "no usage on a failed call");
        assert_eq!(records[0].cost_usd, None);
        assert!(
            records[0].error.as_deref().unwrap().contains("503"),
            "error message preserved: {:?}",
            records[0].error
        );
        let _ = err;
    }

    #[test]
    fn pre_provider_refusal_logs_nothing() {
        let world = TestWorld::new("usage-refusal");
        let cfg = test_config();
        seed_frame(&world, 5, "old", grid(20, 6, 'x'));
        seed_frame(&world, 6, "future", grid(20, 6, 'x'));
        store::set_head(&world.dir(), 5).unwrap();
        let stub = Stub::new(&reply("never called", &["."; 6]));
        tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .expect_err("fork collision refuses");

        assert!(
            !crate::usage::log_path(&world.dir()).exists(),
            "nothing was billed, so nothing is logged"
        );
        assert!(stub.recorded().is_empty());
    }

    // ---- lexicon behaviour (add-world-memory, tasks 1.3 / 2.1) ----

    fn blocks_reply(chronicle: &str, rows: &[&str], section: &[&str]) -> String {
        let mut out = reply(chronicle, rows);
        out.push_str("~~~blocks\n");
        for line in section {
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("~~~\n");
        out
    }

    #[test]
    fn frame_tick_registers_valid_blocks() {
        let world = TestWorld::new("lexicon-register");
        let cfg = test_config();
        let stub = Stub::new(&blocks_reply(
            "A doe appears.",
            &["....T...."; 6],
            &["doe — a roe deer at the treeline", "  (o.o)"],
        ));
        let report = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .unwrap();
        assert_eq!(report.frame, Some(1));

        let lex = crate::lexicon::load(&world.dir()).unwrap();
        assert_eq!(lex.blocks.len(), 1);
        assert_eq!(lex.blocks[0].name, "doe");
        assert_eq!(lex.blocks[0].first_seen, 1);
        assert_eq!(lex.blocks[0].stencil, vec!["(o.o)"]);
    }

    #[test]
    fn malformed_blocks_are_skipped_but_valid_ones_kept() {
        let world = TestWorld::new("lexicon-malformed");
        let cfg = test_config();
        let stub = Stub::new(&blocks_reply(
            "Mixed bag.",
            &["....T...."; 6],
            &[
                "the doe bounds across the clearing", // prose header: skipped
                "doe — a roe deer",                   // valid
            ],
        ));
        tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .unwrap();

        let lex = crate::lexicon::load(&world.dir()).unwrap();
        assert_eq!(lex.blocks.len(), 1);
        assert_eq!(lex.blocks[0].name, "doe");
    }

    #[test]
    fn stand_still_leaves_the_lexicon_absent() {
        let world = TestWorld::new("lexicon-stand-still");
        let cfg = test_config();
        seed_frame(&world, 1, "before", grid(20, 6, 'x'));
        store::set_head(&world.dir(), 1).unwrap();
        let stub = Stub::new(&blocks_reply(
            "",
            &[],
            &["doe — never stored"], // never even reached: parse happens after frame
        ));
        // A prose-only body stands still regardless of the blocks section.
        let report = tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .unwrap();
        assert!(report.stood_still);
        assert!(!crate::lexicon::path(&world.dir()).exists());
    }

    #[test]
    fn ordinary_prompt_carries_the_legend() {
        let world = TestWorld::new("lexicon-legend");
        let cfg = test_config();
        seed_frame(&world, 1, "first", grid(20, 6, 'x'));
        store::set_head(&world.dir(), 1).unwrap();
        // Pre-seed a lexicon with one block.
        let mut lex = crate::lexicon::Lexicon::default();
        lex.upsert(crate::lexicon::parse_section(
            &["doe — a roe deer at the treeline", "  (o.o)"],
            1,
        ));
        crate::lexicon::save(&world.dir(), &lex).unwrap();

        let stub = Stub::new(&reply("Quiet.", &["....T...."; 6]));
        tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .unwrap();

        let (_, user) = &stub.recorded()[0];
        assert!(user.contains("KNOWN SHAPES"));
        assert!(user.contains("- doe — a roe deer at the treeline"));
        assert!(user.contains("  (o.o)"));
        assert!(user.contains("do not list them again"));
    }

    #[test]
    fn empty_lexicon_and_genesis_add_no_legend() {
        // Empty lexicon: no legend, but the bootstrap invitation is present.
        let world = TestWorld::with_theme(
            "lexicon-invite",
            r#"
system_prompt = "s"
interval_mins = 1
genesis = "draw the beginning"
"#,
        );
        let cfg = test_config();
        seed_frame(&world, 1, "first", grid(20, 6, 'x'));
        store::set_head(&world.dir(), 1).unwrap();
        let stub = Stub::new(&reply("Quiet.", &["....T...."; 6]));
        tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .unwrap();
        let (_, user) = &stub.recorded()[0];
        assert!(
            !user.contains("KNOWN SHAPES (already part of the scene"),
            "no lexicon, no legend"
        );
        assert!(
            user.contains("SHAPE REGISTRY"),
            "bootstrap invitation present"
        );

        // Genesis stays bare: neither legend nor invitation.
        let world2 = TestWorld::new("lexicon-genesis");
        let stub2 = Stub::new(&reply("Dawn.", &["....T...."; 6]));
        tick_once_with(
            world2.worlds_root(),
            &world2.name,
            &cfg,
            DisplayMode::Terminal,
            &stub2,
        )
        .unwrap();
        let (_, user2) = &stub2.recorded()[0];
        assert!(
            !user2.contains("KNOWN SHAPES (already part of the scene"),
            "genesis has no legend"
        );
        assert!(
            !user2.contains("SHAPE REGISTRY"),
            "genesis carries no registration invitation"
        );

        // Genesis stays legend-free even if a lexicon file somehow exists.
        let world3 = TestWorld::new("lexicon-genesis-preseeded");
        let mut lex = crate::lexicon::Lexicon::default();
        lex.upsert(crate::lexicon::parse_section(&["mill — the mill"], 0));
        crate::lexicon::save(&world3.dir(), &lex).unwrap();
        let stub3 = Stub::new(&reply("Dawn.", &["....T...."; 6]));
        tick_once_with(
            world3.worlds_root(),
            &world3.name,
            &cfg,
            DisplayMode::Terminal,
            &stub3,
        )
        .unwrap();
        let (_, user3) = &stub3.recorded()[0];
        assert!(
            !user3.contains("KNOWN SHAPES (already part of the scene"),
            "genesis has no legend even with a lexicon file"
        );
    }

    #[test]
    fn standard_instruction_documents_the_blocks_protocol() {
        let instruction = standard_instruction(20, 6);
        assert!(instruction.contains("~~~blocks"));
        assert!(instruction.contains("KNOWN SHAPES"));
    }

    // ---- chronicle window knob (add-world-memory, task 3.1) ----

    #[test]
    fn theme_window_widens_the_chronicle_ledger() {
        let world = TestWorld::with_theme(
            "lexicon-window",
            r#"
system_prompt = "s"
interval_mins = 1
chronicle_window = 3
"#,
        );
        let cfg = test_config();
        for n in 1..=5u32 {
            seed_frame(&world, n, &format!("c{n}"), grid(20, 6, 'x'));
        }
        store::set_head(&world.dir(), 5).unwrap();

        let stub = Stub::new(&reply("Next.", &["....T...."; 6]));
        tick_once_with(
            world.worlds_root(),
            &world.name,
            &cfg,
            DisplayMode::Terminal,
            &stub,
        )
        .unwrap();

        let (_, user) = &stub.recorded()[0];
        assert!(user.contains("- c3") && user.contains("- c5"));
        assert!(
            !user.contains("- c1") && !user.contains("- c2"),
            "3-entry window"
        );
    }
}
