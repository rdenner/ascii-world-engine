//! Engine and theme configuration (`config.toml`, `theme.toml`).
//!
//! Struct shapes follow openspec/changes/add-world-engine-core/design.md (decision 3) and the
//! conventions in openspec/project.md. Defaults and error messages are specified by tasks 1.2
//! and verified by unit tests then; this skeleton carries the serde shapes only.

use clap::ValueEnum;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

/// Where accepted frames appear. Config-level, overridable per invocation with `--mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    /// Live clear-and-redraw terminal view (default)
    Terminal,
    /// PNG render + wallpaper hook, no terminal view
    Wallpaper,
    /// Both terminal view and PNG/wallpaper
    Both,
}

#[derive(Debug, Deserialize)]
pub struct Config {
    pub provider: ProviderCfg,
    pub render: RenderCfg,
    #[serde(default)]
    pub display: DisplayCfg,
}

#[derive(Debug, Deserialize)]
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
}

fn default_temperature() -> f32 {
    0.9
}

#[derive(Debug, Deserialize)]
pub struct RenderCfg {
    pub cols: u32,
    pub rows: u32,
    pub font_path: String,
    pub font_size: f32,
    pub fg: String,
    pub bg: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct DisplayCfg {
    #[serde(default)]
    pub display: Option<DisplayMode>,
    /// Shell command run after each successful tick in wallpaper/both modes;
    /// "{file}" is replaced with the rendered PNG path.
    #[serde(default)]
    pub wallpaper_cmd: Option<String>,
}

/// Per-world theme (worlds/<name>/theme.toml).
#[derive(Debug, Deserialize)]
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
}
