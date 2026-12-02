//! Engine and theme configuration (`config.toml`, `theme.toml`).
//!
//! Struct shapes follow openspec/changes/add-world-engine-core/design.md (decision 3) and the
//! conventions in openspec/project.md. Every load error names the failing path; parse errors
//! surface the serde/toml message (which names the missing field or offending value).

use anyhow::{bail, Context, Result};
use clap::ValueEnum;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Where accepted frames appear. Config-level, overridable per invocation with `--mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    /// Live clear-and-redraw terminal view (default)
    #[default]
    Terminal,
    /// PNG render + wallpaper hook, no terminal view
    Wallpaper,
    /// Both terminal view and PNG/wallpaper
    Both,
}

/// Per-invocation `--mode` wins over config; otherwise the configured mode; else terminal.
pub fn resolve_display_mode(
    configured: Option<DisplayMode>,
    invocation: Option<DisplayMode>,
) -> DisplayMode {
    invocation.or(configured).unwrap_or(DisplayMode::Terminal)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub provider: ProviderCfg,
    pub render: RenderCfg,
    #[serde(default)]
    pub display: DisplayCfg,
}

impl Config {
    pub fn load(path: &Path) -> Result<Config> {
        let raw = fs::read_to_string(path).with_context(|| {
            format!(
                "reading config file \"{}\" (missing or unreadable)",
                path.display()
            )
        })?;
        toml::from_str(&raw).with_context(|| format!("parsing config file \"{}\"", path.display()))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderCfg {
    /// e.g. "https://api.inceptron.io/v1" or "http://localhost:11434/v1" (Ollama)
    pub base_url: String,
    pub model: String,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    /// Merged verbatim into the request body (provider-specific knobs,
    /// e.g. reasoning_effort = "low"); never overwrites core fields.
    #[serde(default)]
    pub payload_extra: Option<Value>,
    /// Reporting-only price metadata: USD per 1M tokens. Providers reprice often, so
    /// prices live in config, never in code; they never affect requests or tick behaviour.
    #[serde(default)]
    pub cost_per_mtok_input: Option<f64>,
    #[serde(default)]
    pub cost_per_mtok_output: Option<f64>,
}

fn default_temperature() -> f32 {
    0.9
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderCfg {
    /// The grid is locked in the engine; defaults are the spec's 80x24.
    #[serde(default = "default_cols")]
    pub cols: u32,
    #[serde(default = "default_rows")]
    pub rows: u32,
    pub font_path: String,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    pub fg: String,
    pub bg: String,
}

fn default_cols() -> u32 {
    80
}
fn default_rows() -> u32 {
    24
}
fn default_font_size() -> f32 {
    14.0
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayCfg {
    #[serde(default)]
    pub display: Option<DisplayMode>,
    /// Shell command run after each successful tick in wallpaper/both modes;
    /// "{file}" is replaced with the rendered PNG path. Failures never fail the tick.
    #[serde(default)]
    pub wallpaper_cmd: Option<String>,
}

/// Per-world theme (worlds/<name>/theme.toml).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub system_prompt: String,
    #[serde(default)]
    pub tick_instruction: Option<String>,
    pub interval_mins: u64,
    /// Single characters mapped to hex colours, shared by terminal and PNG rendering.
    #[serde(default)]
    pub palette: HashMap<String, String>,
    #[serde(default)]
    pub genesis: Option<String>,
    /// How many recent chronicle entries the ordinary tick prompt carries (the event
    /// ledger). Defaults to the engine's window (5) when unset.
    #[serde(default)]
    pub chronicle_window: Option<u32>,
}

impl Theme {
    pub fn load(world_dir: &Path, world: &str) -> Result<Theme> {
        let path = world_dir.join("theme.toml");
        let raw = fs::read_to_string(&path).with_context(|| {
            format!(
                "reading theme.toml for world \"{world}\" ({})",
                path.display()
            )
        })?;
        let theme: Theme = toml::from_str(&raw).with_context(|| {
            format!(
                "parsing theme.toml for world \"{world}\" ({})",
                path.display()
            )
        })?;
        theme
            .validate()
            .with_context(|| format!("invalid theme.toml for world \"{world}\""))?;
        Ok(theme)
    }

    /// Palette as characters -> RGB triples, validating keys and hex colours up front.
    pub fn palette_rgb(&self) -> Result<HashMap<char, [u8; 3]>> {
        self.validate()?;
        let mut map = HashMap::new();
        for (key, hex) in &self.palette {
            let ch = key.chars().next().expect("validated single-char keys");
            map.insert(ch, hex_to_rgb(hex)?);
        }
        Ok(map)
    }

    fn validate(&self) -> Result<()> {
        for key in self.palette.keys() {
            if key.chars().count() != 1 {
                bail!("palette key \"{key}\" must be exactly one character");
            }
        }
        Ok(())
    }
}

/// Parse a `#rrggbb` hex colour into an RGB triple.
pub fn hex_to_rgb(hex: &str) -> Result<[u8; 3]> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("invalid hex colour \"{hex}\" (expected #rrggbb)");
    }
    Ok([
        u8::from_str_radix(&h[0..2], 16)?,
        u8::from_str_radix(&h[2..4], 16)?,
        u8::from_str_radix(&h[4..6], 16)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;
    use std::path::PathBuf;

    const MINIMAL_CONFIG: &str = r##"
[provider]
base_url = "https://example.invalid/v1"
model = "test-model"

[render]
font_path = "/System/Library/Fonts/Menlo.ttc"
fg = "#c7c7c7"
bg = "#101410"
"##;

    fn write_config(tag: &str, body: &str) -> (TempDir, PathBuf) {
        let dir = TempDir::new(tag);
        let path = dir.path.join("config.toml");
        std::fs::write(&path, body).expect("write config");
        (dir, path)
    }

    #[test]
    fn defaults_apply_for_minimal_config() {
        let (_dir, path) = write_config("defaults", MINIMAL_CONFIG);
        let cfg = Config::load(&path).expect("minimal config parses");
        assert_eq!(cfg.provider.temperature, 0.9);
        assert_eq!(cfg.provider.api_key, None);
        assert_eq!(cfg.provider.api_key_env, None);
        assert_eq!(cfg.provider.payload_extra, None);
        assert_eq!(cfg.provider.cost_per_mtok_input, None);
        assert_eq!(cfg.provider.cost_per_mtok_output, None);
        assert_eq!(cfg.render.cols, 80);
        assert_eq!(cfg.render.rows, 24);
        assert_eq!(cfg.render.font_size, 14.0);
        assert_eq!(cfg.display.display, None);
        assert_eq!(cfg.display.wallpaper_cmd, None);
        assert_eq!(
            resolve_display_mode(cfg.display.display, None),
            DisplayMode::Terminal
        );
    }

    #[test]
    fn price_knobs_parse_when_present() {
        let (_dir, path) = write_config(
            "prices",
            "[provider]\n\
             base_url = \"https://example.invalid/v1\"\n\
             model = \"m\"\n\
             cost_per_mtok_input = 0.16\n\
             cost_per_mtok_output = 0.5\n\n\
             [render]\n\
             font_path = \"/System/Library/Fonts/Menlo.ttc\"\n\
             fg = \"#c7c7c7\"\n\
             bg = \"#101410\"\n",
        );
        let cfg = Config::load(&path).expect("config with prices parses");
        assert_eq!(cfg.provider.cost_per_mtok_input, Some(0.16));
        assert_eq!(cfg.provider.cost_per_mtok_output, Some(0.5));
    }

    #[test]
    fn missing_file_error_names_the_path() {
        let dir = TempDir::new("missing-config");
        let path = dir.path.join("nope").join("config.toml");
        let err = Config::load(&path).expect_err("missing config must fail");
        let rendered = format!("{err:#}");
        assert!(rendered.contains("config.toml"), "error: {rendered}");
        assert!(
            rendered.contains("missing or unreadable"),
            "error: {rendered}"
        );
    }

    #[test]
    fn unparsable_toml_error_names_the_path_and_problem() {
        let (_dir, path) = write_config("badtoml", "[provider\nbase_url = ");
        let err = Config::load(&path).expect_err("broken toml must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("parsing config file"),
            "error: {rendered}"
        );
        assert!(rendered.contains("config.toml"), "error: {rendered}");
    }

    #[test]
    fn missing_required_field_is_named() {
        let (_dir, path) = write_config(
            "missing-field",
            "[provider]\nbase_url = \"x\"\nmodel = \"y\"\n",
        );
        let err = Config::load(&path).expect_err("config without [render] must fail");
        let rendered = format!("{err:#}");
        assert!(
            rendered.contains("missing field `render`"),
            "error: {rendered}"
        );
        assert!(
            rendered.contains("parsing config file"),
            "error: {rendered}"
        );
    }

    #[test]
    fn display_section_and_overrides_parse() {
        let (_dir, path) = write_config(
            "display-section",
            &format!("{MINIMAL_CONFIG}\n[display]\ndisplay = \"both\"\n"),
        );
        let cfg = Config::load(&path).expect("config parses");
        assert_eq!(cfg.display.display, Some(DisplayMode::Both));
        // Invocation override wins; config is used otherwise; terminal is the fallback.
        assert_eq!(
            resolve_display_mode(cfg.display.display, Some(DisplayMode::Wallpaper)),
            DisplayMode::Wallpaper
        );
        assert_eq!(
            resolve_display_mode(None, Some(DisplayMode::Terminal)),
            DisplayMode::Terminal
        );
        assert_eq!(
            resolve_display_mode(Some(DisplayMode::Both), None),
            DisplayMode::Both
        );
        assert_eq!(resolve_display_mode(None, None), DisplayMode::Terminal);
    }

    #[test]
    fn unknown_config_keys_are_named_not_ignored() {
        // A key under the wrong table (or a typo) would otherwise vanish silently —
        // e.g. wallpaper_cmd under [render] meant the hook never ran with no explanation.
        let raw = format!("{MINIMAL_CONFIG}\n[display]\nwallpaper_cm = \"false\"\n");
        let (_dir, path) = write_config("unknown-key", &raw);
        let err = Config::load(&path).expect_err("unknown key must be rejected");
        let shown = format!("{err:#}");
        assert!(
            shown.contains("wallpaper_cm"),
            "error must name the unknown key: {shown}"
        );
    }

    #[test]
    fn unknown_theme_keys_are_named_not_ignored() {
        let dir = TempDir::new("unknown-theme-key");
        let world = dir.path.join("w");
        std::fs::create_dir_all(&world).unwrap();
        std::fs::write(
            world.join("theme.toml"),
            "system_prompt = \"s\"\ninterval_mins = 1\ncronicle_window = 10\n",
        )
        .unwrap();
        let err = Theme::load(&world, "w").expect_err("unknown theme key must be rejected");
        let shown = format!("{err:#}");
        assert!(
            shown.contains("cronicle_window"),
            "error must name the unknown key: {shown}"
        );
    }

    #[test]
    fn hex_colour_parsing() {
        assert_eq!(hex_to_rgb("#ff8000").unwrap(), [255, 128, 0]);
        assert_eq!(hex_to_rgb("ff8000").unwrap(), [255, 128, 0]);
        assert!(hex_to_rgb("#ff80").is_err());
        assert!(hex_to_rgb("#zzzzzz").is_err());
        assert!(hex_to_rgb("").is_err());
    }

    #[test]
    fn palette_must_use_single_character_keys() {
        let dir = TempDir::new("bad-palette");
        let world = dir.path.join("w");
        std::fs::create_dir_all(&world).unwrap();
        std::fs::write(
            world.join("theme.toml"),
            "system_prompt = \"s\"\ninterval_mins = 1\npalette = { \"TT\" = \"#ffffff\" }\n",
        )
        .unwrap();
        let err = Theme::load(&world, "w").expect_err("two-char palette key must fail");
        let rendered = format!("{err:#}");
        assert!(rendered.contains("\"TT\""), "error: {rendered}");
    }

    #[test]
    fn palette_rgb_maps_characters() {
        let theme: Theme = toml::from_str(
            "system_prompt = \"s\"\ninterval_mins = 1\npalette = { \"T\" = \"#ff0000\", \"~\" = \"#0000ff\" }\n",
        )
        .unwrap();
        let map = theme.palette_rgb().unwrap();
        assert_eq!(map.get(&'T'), Some(&[255, 0, 0]));
        assert_eq!(map.get(&'~'), Some(&[0, 0, 255]));
        assert_eq!(map.get(&'x'), None);
    }
}
