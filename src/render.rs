//! PNG rendering (fontdue + image) and the wallpaper hook.
//!
//! Cell width comes from the font's advance of 'M'; glyphs are rasterised once per
//! character and blended onto the background proportionally to their alpha coverage.
//! The wallpaper command's failure never fails a tick.

use anyhow::{Context, Result};
use fontdue::{Font, FontSettings, Metrics};
use image::{Rgb, RgbImage};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{hex_to_rgb, Config, DisplayCfg, Theme};
use crate::display;
use crate::store::Frame;

/// Padding around the grid, in pixels.
const PADDING_PX: u32 = 8;
/// Line height used when the font lacks horizontal line metrics.
const FALLBACK_LINE_HEIGHT: f32 = 1.2;

/// Render `frame` to `out` and return the canvas dimensions.
pub fn render_frame_to_png(
    frame: &Frame,
    theme: &Theme,
    cfg: &Config,
    out: &Path,
) -> Result<(u32, u32)> {
    let render = &cfg.render;
    let font_bytes = std::fs::read(&render.font_path)
        .with_context(|| format!("reading font file \"{}\"", render.font_path))?;
    let font = Font::from_bytes(
        font_bytes,
        FontSettings {
            collection_index: 0,
            scale: render.font_size,
            load_substitutions: true,
        },
    )
    .map_err(|e| anyhow::anyhow!("loading font \"{}\": {e}", render.font_path))?;

    let cell_w = (font.metrics('M', render.font_size).advance_width.ceil() as u32).max(1);
    let line_metrics = font.horizontal_line_metrics(render.font_size);
    let ascent = line_metrics.map_or(render.font_size * 0.8, |m| m.ascent);
    let cell_h = line_metrics
        .map(|m| (m.ascent - m.descent + m.line_gap).ceil() as u32)
        .unwrap_or_else(|| (render.font_size * FALLBACK_LINE_HEIGHT).ceil() as u32)
        .max(1);

    let width = PADDING_PX * 2 + cell_w * render.cols;
    let height = PADDING_PX * 2 + cell_h * render.rows;
    let bg = Rgb(hex_to_rgb(&render.bg)?);
    let fg_default = hex_to_rgb(&render.fg)?;
    let palette = theme.palette_rgb()?;

    let mut img = RgbImage::from_pixel(width, height, bg);

    let mut glyphs: HashMap<char, (Metrics, Vec<u8>)> = HashMap::new();
    for (row, line) in frame.grid.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let fg = palette.get(&ch).copied().unwrap_or(fg_default);
            let (metrics, bitmap) = glyphs
                .entry(ch)
                .or_insert_with(|| font.rasterize(ch, render.font_size));
            if metrics.width == 0 || metrics.height == 0 {
                continue;
            }
            // fontdue's origin is the left side of the baseline; ymin is the offset of the
            // bitmap's bottom edge above it (negative = below). The bitmap's top edge is
            // ymin + height above the baseline, and canvas y grows downward.
            let baseline_y = PADDING_PX as i64 + row as i64 * cell_h as i64 + ascent as i64;
            let x0 = PADDING_PX as i64 + col as i64 * cell_w as i64 + i64::from(metrics.xmin);
            let y0 = baseline_y - (i64::from(metrics.ymin) + metrics.height as i64);
            for (i, coverage) in bitmap.iter().enumerate() {
                if *coverage == 0 {
                    continue;
                }
                let x = x0 + (i % metrics.width) as i64;
                let y = y0 + (i / metrics.width) as i64;
                if x < 0 || y < 0 || x >= img.width() as i64 || y >= img.height() as i64 {
                    continue;
                }
                let a = f32::from(*coverage) / 255.0;
                let px = img.get_pixel_mut(x as u32, y as u32);
                for c in 0..3 {
                    px[c] = (f32::from(bg[c]) * (1.0 - a) + f32::from(fg[c]) * a).round() as u8;
                }
            }
        }
    }

    img.save(out)
        .with_context(|| format!("writing PNG {}", out.display()))?;
    Ok((width, height))
}

/// Render the frame to `worlds/<name>/current.png`, optionally running the wallpaper hook.
pub fn render_and_set_wallpaper(
    dir: &Path,
    frame: &Frame,
    theme: &Theme,
    cfg: &Config,
    run_hook: bool,
) -> Result<PathBuf> {
    let png = dir.join("current.png");
    render_frame_to_png(frame, theme, cfg, &png)?;
    if run_hook {
        set_wallpaper(&cfg.display, &png);
    }
    Ok(png)
}

/// Run the configured wallpaper command once, substituting `{file}` with the PNG path.
/// Any failure is a warning: the tick still succeeded and the PNG remains saved.
pub fn set_wallpaper(display: &DisplayCfg, png: &Path) {
    let Some(template) = &display.wallpaper_cmd else {
        return;
    };
    let cmd = template.replace("{file}", &png.display().to_string());
    match Command::new("sh").arg("-c").arg(&cmd).status() {
        Ok(status) if status.success() => {}
        // print_err_line, not eprintln!: in run's raw mode a bare \n staircases the
        // text off-screen and the owner never sees why their wallpaper did not change.
        Ok(status) => display::print_err_line(&format!(
            "warning: wallpaper command exited with {status}; the PNG remains saved and the \
             tick is unaffected"
        )),
        Err(e) => display::print_err_line(&format!(
            "warning: wallpaper command could not run: {e}; the PNG remains saved and the \
             tick is unaffected"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DisplayCfg, RenderCfg};
    use crate::testing::TempDir;

    const MENLO: &str = "/System/Library/Fonts/Menlo.ttc";

    fn test_config(font_path: &str) -> Config {
        Config {
            provider: crate::config::ProviderCfg {
                base_url: "http://unused.invalid/v1".into(),
                model: "stub".into(),
                api_key: None,
                api_key_env: None,
                temperature: 0.5,
                payload_extra: None,
                cost_per_mtok_input: None,
                cost_per_mtok_output: None,
            },
            render: RenderCfg {
                cols: 10,
                rows: 3,
                font_path: font_path.to_string(),
                font_size: 14.0,
                fg: "#ffffff".into(),
                bg: "#101410".into(),
            },
            display: DisplayCfg {
                display: None,
                wallpaper_cmd: None,
            },
        }
    }

    fn frame_with_grid(grid: Vec<String>) -> Frame {
        Frame {
            number: 1,
            chronicle: Some("test frame".into()),
            grid,
        }
    }

    fn theme_with_palette() -> Theme {
        toml::from_str(
            r##"
system_prompt = "s"
interval_mins = 1
palette = { "T" = "#ff0000" }
"##,
        )
        .unwrap()
    }

    #[test]
    fn known_frame_renders_to_a_readable_png() {
        if !Path::new(MENLO).exists() {
            eprintln!("skipping: {MENLO} not present on this machine");
            return;
        }
        let dir = TempDir::new("render-png");
        let cfg = test_config(MENLO);
        let theme = theme_with_palette();
        let grid = vec![
            "T.........".to_string(),
            "..........".to_string(),
            "........T.".to_string(),
        ];
        let out = dir.path.join("current.png");
        let (w, h) =
            render_frame_to_png(&frame_with_grid(grid), &theme, &cfg, &out).expect("renders");

        assert!(out.exists(), "PNG written");
        assert!(w > 2 * PADDING_PX && h > 2 * PADDING_PX);

        let img = image::open(&out).expect("PNG decodes").to_rgb8();
        assert_eq!((img.width(), img.height()), (w, h));

        // Glyph pixels: the red 'T' cells must contain reddish pixels on the dark bg,
        // proving palette colouring and alpha blending both happened.
        let bg = hex_to_rgb("#101410").unwrap();
        let reddish = img
            .pixels()
            .any(|p| p[0] > bg[0] + 60 && p[0] > p[1] + 40 && p[0] > p[2] + 40);
        assert!(reddish, "at least one red glyph pixel expected");
    }

    #[test]
    fn missing_font_is_a_clear_error() {
        let dir = TempDir::new("render-bad-font");
        let cfg = test_config("/ascii/we/no/such/font.ttf");
        let grid = vec!["....".to_string()];
        let out = dir.path.join("out.png");
        let err = render_frame_to_png(&frame_with_grid(grid), &theme_with_palette(), &cfg, &out)
            .expect_err("missing font must fail");
        assert!(format!("{err:#}").contains("no/such/font.ttf"));
    }

    #[test]
    fn wallpaper_hook_substitutes_file_and_runs() {
        let dir = TempDir::new("wallpaper-hook");
        let png = dir.path.join("current.png");
        std::fs::write(&png, b"png").unwrap();
        let display = DisplayCfg {
            display: None,
            wallpaper_cmd: Some(format!("cat {} > {}.copy", png.display(), png.display())),
        };
        set_wallpaper(&display, &png);
        assert!(
            png.with_extension("png.copy").exists(),
            "the wallpaper command ran with the substituted path"
        );
    }

    #[test]
    fn wallpaper_hook_failure_never_panics() {
        let dir = TempDir::new("wallpaper-fail");
        let png = dir.path.join("current.png");
        std::fs::write(&png, b"png").unwrap();
        let display = DisplayCfg {
            display: None,
            wallpaper_cmd: Some("exit 7".to_string()),
        };
        set_wallpaper(&display, &png); // must not panic; failure is only a warning
        let none = DisplayCfg::default();
        set_wallpaper(&none, &png); // no command configured: no-op
    }
}
