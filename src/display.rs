//! Terminal display: clear-and-redraw live view, palette-to-ANSI colouring, the `play`
//! flipbook, raw-mode-free printing helpers, and the Ctrl-C guard for `run`/`play`.
//!
//! The frame body is plain ANSI: cursor home, clear below, chronicle header, then the grid
//! with 24-bit glyph colours. Ctrl-C handling is the one place raw mode is entered: without
//! it the terminal driver turns Ctrl-C into SIGINT and a clean "exit 0 with the last frame
//! still visible and the cursor restored" is impossible in safe Rust.

use anyhow::{Context, Result};
use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::execute;
use crossterm::style::Print;
use crossterm::terminal::{Clear, ClearType};
use std::cell::Cell;
use std::collections::HashMap;
use std::io::{stderr, stdout, IsTerminal, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::config::{hex_to_rgb, Config, Theme};
use crate::store::{self, Frame};

/// How often the interruptible sleep wakes to look for a key event.
const POLL_SLICE: Duration = Duration::from_millis(100);

static TOO_SMALL_WARNED: AtomicBool = AtomicBool::new(false);

/// True when the terminal cannot show the full grid plus the chronicle header line.
fn terminal_too_small(term_cols: u16, term_rows: u16, cols: u32, rows: u32) -> bool {
    u32::from(term_cols) < cols || u32::from(term_rows) < rows + 1
}

/// Colour one grid line with 24-bit SGR sequences: palette glyphs in their colour,
/// unmapped glyphs in the default foreground.
pub fn colorize_line(line: &str, palette: &HashMap<char, [u8; 3]>, fg: [u8; 3]) -> String {
    let mut out = String::new();
    for ch in line.chars() {
        let [r, g, b] = palette.get(&ch).copied().unwrap_or(fg);
        out.push_str(&format!("\x1b[38;2;{r};{g};{b}m{ch}"));
    }
    out.push_str("\x1b[0m");
    out
}

/// Draw a frame in place: clear the visible area, print the chronicle header and the
/// coloured grid. Skipped silently when stdout is not a TTY (launchd, pipes).
pub fn draw_frame(world: &str, frame: &Frame, theme: &Theme, cfg: &Config) -> Result<()> {
    if !stdout().is_terminal() {
        return Ok(());
    }
    let (term_cols, term_rows) = crossterm::terminal::size().unwrap_or((u16::MAX, u16::MAX));
    // The once-per-process flag is consumed here, but the warning prints only after the
    // draw below: printed first, the redraw erases it before anyone can read it.
    let warn_too_small = terminal_too_small(term_cols, term_rows, cfg.render.cols, cfg.render.rows)
        && !TOO_SMALL_WARNED.swap(true, Ordering::Relaxed);

    let palette = theme.palette_rgb()?;
    let fg = hex_to_rgb(&cfg.render.fg)?;
    let chronicle = frame.chronicle_or_placeholder();
    // Keep the header inside the grid width so it cannot wrap the view off-screen.
    let header_budget = (cfg.render.cols as usize).max(1);
    let mut header = format!("[{world} | frame {:06}] {chronicle}", frame.number);
    if header.chars().count() > header_budget {
        header = header.chars().take(header_budget).collect();
    }
    let grid: Vec<String> = frame
        .grid
        .iter()
        .map(|line| colorize_line(line, &palette, fg))
        .collect();
    let body = format!("{header}\r\n{}", grid.join("\r\n"));

    execute!(
        stdout(),
        MoveTo(0, 0),
        Clear(ClearType::FromCursorDown),
        Print(body)
    )
    .context("writing the frame to the terminal")?;
    stdout().flush().ok();
    if warn_too_small {
        print_err_line(&format!(
            "warning: terminal is {term_cols}x{term_rows}, smaller than the {}x{} grid \
             plus header; the view may scroll or truncate",
            cfg.render.cols, cfg.render.rows
        ));
    }
    Ok(())
}

/// Terminal flipbook: show each existing frame from..=to in sequence, pausing between
/// frames; Ctrl-C leaves the current frame on screen and exits cleanly.
pub fn play(
    dir: &Path,
    world: &str,
    from: u32,
    to: u32,
    delay_ms: u64,
    theme: &Theme,
    cfg: &Config,
) -> Result<()> {
    let guard = TermGuard::activate(true)?;
    for n in from..=to {
        let Ok(frame) = store::load_frame(dir, n) else {
            continue; // gaps in history (or --to past HEAD) simply do not display
        };
        draw_frame(world, &frame, theme, cfg)?;
        if guard.sleep(Duration::from_millis(delay_ms))? {
            break;
        }
    }
    guard.finish();
    Ok(())
}

/// Prints that stay readable while raw mode is on (raw mode disables ONLCR, so a bare
/// `\n` would staircase; `\r\n` is correct in both modes).
pub fn print_line(text: &str) {
    let mut out = stdout();
    let _ = write!(out, "{text}\r\n");
    let _ = out.flush();
}

/// One stderr diagnostic as full bytes: starts on a fresh line (a drawn frame leaves the
/// cursor at the end of the last grid line, so the message must not append to the
/// picture) and ends with `\r\n` (raw mode disables ONLCR, so a bare `\n` would
/// staircase; `\r\n` is correct in both modes).
fn err_line(text: &str) -> String {
    format!("\r\n{text}\r\n")
}

pub fn print_err_line(text: &str) {
    let mut err = stderr();
    let _ = write!(err, "{}", err_line(text));
    let _ = err.flush();
}

/// Owns the terminal state changes for `run`/`play`: raw mode + hidden cursor while
/// active, restored on finish (also on drop, so panics do not leave the tty broken).
pub struct TermGuard {
    active: Cell<bool>,
}

impl TermGuard {
    /// Activate when the caller wants key events and stdout is a TTY; otherwise this
    /// guard is inert and sleeps are plain blocking sleeps (launchd, pipes).
    pub fn activate(interactive: bool) -> Result<TermGuard> {
        if interactive && stdout().is_terminal() {
            crossterm::terminal::enable_raw_mode().context("enabling terminal raw mode")?;
            execute!(stdout(), Hide).context("hiding the cursor")?;
            Ok(TermGuard {
                active: Cell::new(true),
            })
        } else {
            Ok(TermGuard {
                active: Cell::new(false),
            })
        }
    }

    /// Sleep for `dur`, interruptible by Ctrl-C. Returns true when Ctrl-C was seen.
    pub fn sleep(&self, dur: Duration) -> Result<bool> {
        if !self.active.get() {
            std::thread::sleep(dur);
            return Ok(false);
        }
        let deadline = Instant::now() + dur;
        loop {
            if event::poll(POLL_SLICE).context("polling terminal events")? {
                if let Event::Key(key) = event::read().context("reading terminal events")? {
                    if is_quit_key(&key) {
                        return Ok(true);
                    }
                }
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
        }
    }

    /// Restore cursor visibility and cooked mode; safe to call more than once.
    pub fn finish(&self) {
        if self.active.get() {
            let _ = execute!(stdout(), Show);
            let _ = crossterm::terminal::disable_raw_mode();
            self.active.set(false);
        }
    }
}

impl Drop for TermGuard {
    fn drop(&mut self) {
        self.finish();
    }
}

fn is_quit_key(key: &KeyEvent) -> bool {
    matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C'))
        && key.modifiers.contains(KeyModifiers::CONTROL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_glyphs_are_coloured_and_unmapped_use_default_fg() {
        let mut palette = HashMap::new();
        palette.insert('T', [255, 0, 0]);
        palette.insert('~', [0, 0, 255]);
        let fg = [16, 16, 16];
        let line = colorize_line("T~x", &palette, fg);
        assert_eq!(
            line,
            "\x1b[38;2;255;0;0mT\x1b[38;2;0;0;255m~\x1b[38;2;16;16;16mx\x1b[0m"
        );
    }

    #[test]
    fn empty_line_is_just_a_reset() {
        let palette = HashMap::new();
        assert_eq!(colorize_line("", &palette, [1, 2, 3]), "\x1b[0m");
    }

    #[test]
    fn too_small_predicate_demands_grid_plus_header() {
        // The 80x24 grid plus the chronicle header line needs 80 columns and 25 rows.
        assert!(
            !terminal_too_small(80, 25, 80, 24),
            "exactly fitting passes"
        );
        assert!(!terminal_too_small(200, 60, 80, 24));
        assert!(terminal_too_small(79, 40, 80, 24), "one column short");
        assert!(terminal_too_small(80, 24, 80, 24), "the header line counts");
        assert!(terminal_too_small(60, 15, 80, 24), "clearly too small");
    }

    #[test]
    fn ctrl_c_key_is_recognised() {
        let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(is_quit_key(&key));
        let plain = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE);
        assert!(!is_quit_key(&plain));
        let other = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL);
        assert!(!is_quit_key(&other));
    }

    #[test]
    fn err_diagnostics_start_on_a_fresh_line_below_the_picture() {
        // Regression: stderr warnings used to append straight onto the last grid line
        // of a drawn frame, because the draw leaves the cursor mid-line with no
        // trailing newline.
        let line = err_line("warning: terminal is 60x24, smaller than the 80x24 grid");
        assert!(
            line.starts_with("\r\n"),
            "the warning must start on its own line, got {line:?}"
        );
        assert!(line.ends_with("\r\n"), "the line must end with CR-LF");
    }
}
