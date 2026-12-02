// ============================================================
// FILE: Cargo.toml
// ============================================================
[package]
name = "world-engine"
version = "0.1.0"
edition = "2021"

[dependencies]
anyhow = "1"
clap = { version = "4", features = ["derive"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
toml = "0.8"
reqwest = { version = "0.12", features = ["blocking", "json", "rustls-tls"], default-features = false }
image = { version = "0.25", default-features = false, features = ["png"] }
fontdue = "0.9"

// ============================================================
// FILE: src/main.rs
// ============================================================
use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use fontdue::{Font, FontSettings};
use image::{Rgb, RgbImage};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

// ---------------- config ----------------

#[derive(Deserialize, Clone)]
struct Config {
    provider: ProviderCfg,
    render: RenderCfg,
}

#[derive(Deserialize, Clone)]
struct ProviderCfg {
    /// e.g. "https://api.inceptron.io/v1" or "http://localhost:11434/v1" (Ollama)
    base_url: String,
    model: String,
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default)]
    api_key_env: Option<String>,
    #[serde(default = "default_temperature")]
    temperature: f32,
    /// Merged verbatim into the request body (provider-specific knobs,
    /// e.g. reasoning_effort = "low").
    #[serde(default)]
    payload_extra: Option<Value>,
}

fn default_temperature() -> f32 {
    0.9
}

#[derive(Deserialize, Clone)]
struct RenderCfg {
    cols: u32,
    rows: u32,
    font_path: String,
    font_size: f32,
    fg: String,
    bg: String,
    /// Shell command run after each render; "{file}" is replaced with the PNG path.
    /// e.g. osascript -e 'tell application "System Events" to tell every desktop to set picture to POSIX file "{file}"'
    #[serde(default)]
    wallpaper_cmd: Option<String>,
}

#[derive(Deserialize, Clone)]
struct Theme {
    system_prompt: String,
    tick_instruction: Option<String>,
    interval_mins: u64,
    #[serde(default)]
    palette: HashMap<String, String>, // single-char keys, e.g. "T" = "#2d5a27"
    genesis: Option<String>,
}

// ---------------- paths & frames ----------------

fn world_dir(root: &Path, name: &str) -> PathBuf {
    root.join("worlds").join(name)
}

fn frame_path(w: &Path, n: u32) -> PathBuf {
    w.join("history").join(format!("{:06}.txt", n))
}

fn list_frames(w: &Path) -> Result<Vec<u32>> {
    let dir = w.join("history");
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut nums = vec![];
    for entry in fs::read_dir(&dir)? {
        let name = entry?.file_name().into_string().unwrap_or_default();
        if let Ok(n) = name.trim_end_matches(".txt").parse::<u32>() {
            nums.push(n);
        }
    }
    nums.sort();
    Ok(nums)
}

fn head(w: &Path) -> Result<u32> {
    let head_file = w.join("HEAD");
    if head_file.exists() {
        return Ok(fs::read_to_string(&head_file)?.trim().parse()?);
    }
    // No HEAD pointer: the newest frame is "now".
    Ok(list_frames(w)?.last().copied().unwrap_or(0))
}

struct Frame {
    n: u32,
    chronicle: String,
    art: Vec<String>,
}

fn load_frame(w: &Path, n: u32) -> Result<Frame> {
    let raw = fs::read_to_string(frame_path(w, n)).context("reading frame")?;
    let mut lines = raw.lines();
    let chronicle = match lines.next() {
        Some(l) if l.starts_with('#') => l.trim_start_matches('#').trim().to_string(),
        _ => String::new(),
    };
    let art: Vec<String> = lines.map(|l| l.trim_end().to_string()).collect();
    Ok(Frame { n, chronicle, art })
}

/// Turn raw model output into a chronicle line plus an exact rows x cols grid.
/// Returns None if there's nothing usable (world "stands still" instead).
fn parse_output(raw: &str, rows: usize, cols: usize) -> Option<(String, Vec<String>)> {
    let mut chronicle = String::new();
    let mut lines: Vec<String> = Vec::new();
    let mut in_fence = false;
    for line in raw.lines() {
        let l = line.trim_end();
        if l.trim().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence {
            if chronicle.is_empty() && l.starts_with('#') {
                chronicle = l.trim_start_matches('#').trim().chars().take(200).collect();
                continue;
            }
            lines.push(l.chars().take(cols).collect());
        }
    }
    // Drop leading/trailing blank lines, bail if empty.
    while lines.first().map(|l| l.trim().is_empty()).unwrap_or(false) {
        lines.remove(0);
    }
    while lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        lines.pop();
    }
    if lines.is_empty() {
        return None;
    }
    // Lock the grid: exactly `rows` lines, each exactly `cols` chars.
    let mut art: Vec<String> = lines.into_iter().take(rows).collect();
    while art.len() < rows {
        art.push(String::new());
    }
    for l in &mut art {
        let len = l.chars().count();
        if len < cols {
            l.push_str(&" ".repeat(cols - len));
        }
    }
    Some((chronicle, art))
}

fn write_frame(w: &Path, n: u32, chronicle: &str, art: &[String]) -> Result<()> {
    fs::create_dir_all(w.join("history"))?;
    let mut body = format!("# {}\n", chronicle);
    for l in art {
        body.push_str(l);
        body.push('\n');
    }
    fs::write(frame_path(w, n), body)?;
    fs::write(w.join("HEAD"), format!("{}\n", n))?;
    Ok(())
}

// ---------------- inference ----------------

fn call_model(config: &Config, theme: &Theme, w: &Path, prev: &Frame) -> Result<String> {
    // Last 5 chronicle lines, so the model doesn't forget a death or disaster.
    let mut recent = String::new();
    for n in prev.n.saturating_sub(4)..=prev.n {
        if let Ok(f) = load_frame(w, n) {
            if !f.chronicle.is_empty() {
                recent.push_str(&format!("- {}\n", f.chronicle));
            }
        }
    }

    let msgs = json!([
        { "role": "system", "content": theme.system_prompt },
        { "role": "user", "content": format!(
            "PREVIOUS FRAME:\n{}\n\nRECENT EVENTS:\n{}\n\nAdvance the world by a few minutes of its time. Mostly quiet: small shifts in light, weather, growth, idle movement. At most one subtle event. First reply with one line starting with '#': today's chronicle entry. Then on the following lines, draw the next frame.",
            prev.art.join("\n"),
            recent.trim_end(),
        )},
        { "role": "user", "content": theme.tick_instruction.clone().unwrap_or_default() },
    ]);

    let mut body = json!({
        "model": config.provider.model,
        "messages": msgs,
        "temperature": config.provider.temperature,
    });
    if let Some(extra) = &config.provider.payload_extra {
        if let (Some(obj), Some(src)) = (body.as_object_mut(), extra.as_object()) {
            for (k, v) in src {
                obj.insert(k.clone(), v.clone());
            }
        }
    }

    let url = format!("{}/chat/completions", config.provider.base_url.trim_end_matches('/'));
    let mut req = reqwest::blocking::Client::new().post(&url);
    let key = config
        .provider
        .api_key
        .clone()
        .or_else(|| config.provider.api_key_env.as_ref().and_then(|e| std::env::var(e).ok()));
    if let Some(k) = key {
        req = req.header("Authorization", format!("Bearer {}", k));
    }
    let resp: Value = req.json(&body).send()?.error_for_status()?.json()?;
    resp["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .context("no content in response")
}

fn genesis_call(config: &Config, theme: &Theme) -> Result<String> {
    let msgs = json!([
        { "role": "system", "content": theme.system_prompt },
        { "role": "user", "content": format!(
            "Draw the very first frame of this world. One subtle detail only. First reply with one line starting with '#': a chronicle entry saying the world begins. Then on the following lines, draw the frame. {}",
            theme.tick_instruction.clone().unwrap_or_default()
        )},
    ]);
    let body = json!({
        "model": config.provider.model,
        "messages": msgs,
        "temperature": config.provider.temperature,
    });
    let url = format!("{}/chat/completions", config.provider.base_url.trim_end_matches('/'));
    let mut req = reqwest::blocking::Client::new().post(&url);
    if let Some(k) = &config.provider.api_key {
        req = req.header("Authorization", format!("Bearer {}", k));
    }
    let resp: Value = req.json(&body).send()?.error_for_status()?.json()?;
    resp["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .context("no content in response")
}

// ---------------- PNG rendering ----------------

fn hex_to_rgb(s: &str) -> Result<Rgb<u8>> {
    let h = s.trim_start_matches('#');
    if h.len() != 6 {
        bail!("bad hex color: {}", s);
    }
    Ok(Rgb([
        u8::from_str_radix(&h[0..2], 16)?,
        u8::from_str_radix(&h[2..4], 16)?,
        u8::from_str_radix(&h[4..6], 16)?,
    ]))
}

fn render_png(frame: &Frame, theme: &Theme, config: &Config, world: &Path) -> Result<PathBuf> {
    let r = &config.render;
    let font_bytes = fs::read(&r.font_path).context("reading font file")?;
    let font = Font::from_bytes(
        font_bytes,
        FontSettings { collection_index: 0, scale: r.font_size },
    )?;

    let pad = 8u32;
    let cw = font
        .horizontal_advance('M', r.font_size)
        .unwrap_or(r.font_size * 0.6)
        .ceil() as u32;
    let lh = (r.font_size * 1.35).ceil() as u32;
    let mut img = RgbImage::new(r.cols * cw + pad * 2, r.rows * lh + pad * 2);

    let default_fg = hex_to_rgb(&r.fg)?;
    let bg = hex_to_rgb(&r.bg)?;
    for px in img.pixels_mut() {
        *px = bg;
    }

    for (row, line) in frame.art.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let fg = theme
                .palette
                .get(&ch.to_string())
                .and_then(|s| hex_to_rgb(s).ok())
                .unwrap_or(default_fg);
            let (metrics, bitmap) = font.rasterize(ch, r.font_size);
            let ox = pad + col as u32 * cw;
            let oy = pad + row as u32 * lh;
            for (i, v) in bitmap.iter().enumerate() {
                if metrics.width == 0 || *v == 0 {
                    continue;
                }
                let dx = (i % metrics.width) as u32;
                let dy = (i / metrics.width) as u32;
                let x = ox + dx;
                let y = oy + metrics.ymin.max(0) as u32 + dy;
                if x >= img.width() || y >= img.height() {
                    continue;
                }
                let a = *v as f32 / 255.0;
                let px = img.get_pixel_mut(x, y);
                for c in 0..3 {
                    px[c] = (bg[c] as f32 * (1.0 - a) + fg[c] as f32 * a) as u8;
                }
            }
        }
    }

    let out = world.join("current.png");
    img.save(&out)?;
    Ok(out)
}

fn set_wallpaper(config: &Config, png: &Path) {
    if let Some(cmd) = &config.render.wallpaper_cmd {
        let full = cmd.replace("{file}", &png.display().to_string());
        let _ = std::process::Command::new("sh").arg("-c").arg(full).status();
    }
}

// ---------------- commands ----------------

fn tick(root: &Path, config: &Config, name: &str) -> Result<()> {
    let w = world_dir(root, name);
    if !w.exists() {
        bail!("world '{}' not found under worlds/", name);
    }
    let theme: Theme = toml::from_str(&fs::read_to_string(w.join("theme.toml"))?)?;
    let rows = config.render.rows as usize;
    let cols = config.render.cols as usize;

    let h = head(&w)?;
    let parsed = if h == 0 {
        theme.genesis.as_ref().context("no frames yet and theme has no genesis")?;
        let raw = genesis_call(config, &theme)?;
        parse_output(&raw, rows, cols)
    } else {
        let prev = load_frame(&w, h)?;
        let raw = call_model(config, &theme, &w, &prev)?;
        parse_output(&raw, rows, cols)
    };

    let Some((chronicle, art)) = parsed else {
        println!(
            "[{}] the world stood still (unusable model output; keeping frame {:06})",
            name, h
        );
        return Ok(());
    };

    let n = h + 1;
    write_frame(&w, n, &chronicle, &art)?;
    println!("[{}] frame {:06}: {}", name, n, chronicle);

    let frame = load_frame(&w, n)?;
    let png = render_png(&frame, &theme, config, &w)?;
    set_wallpaper(config, &png);
    Ok(())
}

fn show(root: &Path, config: &Config, name: &str, n: Option<u32>, wallpaper: bool) -> Result<()> {
    let w = world_dir(root, name);
    let theme: Theme = toml::from_str(&fs::read_to_string(w.join("theme.toml"))?)?;
    let n = n.unwrap_or_else(|| head(&w).unwrap_or(0));
    if n == 0 {
        bail!("no frames yet — run a tick first");
    }
    let frame = load_frame(&w, n)?;
    let png = render_png(&frame, &theme, config, &w)?;
    println!("rendered frame {:06} -> {}", n, png.display());
    if wallpaper {
        set_wallpaper(config, &png);
    }
    Ok(())
}

fn revert(root: &Path, name: &str, to: u32) -> Result<()> {
    let w = world_dir(root, name);
    if !frame_path(&w, to).exists() {
        bail!("frame {:06} does not exist", to);
    }
    // Non-destructive: later frames remain on disk and are still replayable.
    fs::write(w.join("HEAD"), format!("{}\n", to))?;
    println!(
        "[{}] HEAD moved to {:06} — frames beyond it are preserved; resuming forks an alternate timeline",
        name, to
    );
    Ok(())
}

fn play(root: &Path, name: &str, from: u32, to: u32, delay_ms: u64) -> Result<()> {
    let w = world_dir(root, name);
    for n in from..=to {
        let Ok(frame) = load_frame(&w, n) else { continue };
        print!("\x1b[2J\x1b[H");
        println!("[{} | frame {:06}] {}\n", name, n, frame.chronicle);
        for l in &frame.art {
            println!("{}", l);
        }
        thread::sleep(Duration::from_millis(delay_ms));
    }
    Ok(())
}

// ---------------- cli ----------------

#[derive(Parser)]
struct Cli {
    /// Path to config.toml (defaults to ./config.toml)
    #[arg(long, default_value = "config.toml")]
    config: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Advance a world one tick (model call, new frame, PNG, wallpaper)
    Tick { world: String },
    /// Tick a world forever at its theme interval
    Run { world: String },
    /// List worlds and their current frame
    List,
    /// Move HEAD back to a frame (non-destructive; old future stays playable)
    Revert { world: String, #[arg(long)] to: u32 },
    /// Render a frame (default: HEAD) to current.png
    Show {
        world: String,
        #[arg(long)]
        frame: Option<u32>,
        #[arg(long, default_value_t = true)]
        wallpaper: bool,
    },
    /// Terminal flipbook replay of frames
    Play {
        world: String,
        #[arg(long, default_value_t = 1)]
        from: u32,
        #[arg(long)]
        to: Option<u32>,
        #[arg(long, default_value_t = 800)]
        delay_ms: u64,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let config: Config = toml::from_str(&fs::read_to_string(&cli.config)?)?;
    let root = cli.config.parent().unwrap_or(Path::new(".")).to_path_buf();

    match cli.command {
        Command::Tick { world } => tick(&root, &config, &world)?,
        Command::Run { world } => {
            let w = world_dir(&root, &world);
            let theme: Theme = toml::from_str(&fs::read_to_string(w.join("theme.toml"))?)?;
            let interval = Duration::from_secs(theme.interval_mins * 60);
            loop {
                if let Err(e) = tick(&root, &config, &world) {
                    eprintln!("[{}] tick failed: {}", world, e);
                }
                thread::sleep(interval);
            }
        }
        Command::List => {
            let dir = root.join("worlds");
            for entry in fs::read_dir(dir)? {
                let w = entry?.path();
                if w.is_dir() {
                    println!(
                        "{}  (frame {:06})",
                        w.file_name().unwrap().to_string_lossy(),
                        head(&w).unwrap_or(0)
                    );
                }
            }
        }
        Command::Revert { world, to } => revert(&root, &world, to)?,
        Command::Show { world, frame, wallpaper } => show(&root, &config, &world, frame, wallpaper)?,
        Command::Play { world, from, to, delay_ms } => {
            let w = world_dir(&root, &world);
            let to = to.unwrap_or_else(|| head(&w).unwrap_or(from));
            play(&root, &world, from, to, delay_ms)?
        }
    }
    Ok(())
}
