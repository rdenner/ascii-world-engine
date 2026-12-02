//! Sanitisation: turn raw model output into a chronicle line plus an exact grid.
//!
//! Grid lock-in per the tick-loop spec: extract the first `#`-prefixed chronicle line
//! (max 200 chars) and at most `rows` lines of at most `cols` characters, trimming code
//! fences, blank padding at both ends, and overlong lines; the grid is then padded to
//! exactly rows x cols with spaces. If nothing usable remains, the world stands still.

/// Maximum chronicle sentence length, per the tick-loop spec.
pub const MAX_CHRONICLE_CHARS: usize = 200;

pub struct SanitizedFrame {
    pub chronicle: String,
    /// Exactly `rows` entries of exactly `cols` characters each.
    pub grid: Vec<String>,
}

/// Sanitise a raw reply. `None` means the world stands still: no frame is written.
///
/// A reply is only usable when the model followed the reply contract far enough to
/// include a chronicle line: a prose-only or empty reply yields `None` (stand still),
/// as does a reply whose art body is empty.
pub fn sanitize(raw: &str, cols: usize, rows: usize) -> Option<SanitizedFrame> {
    let lines = strip_fences(raw);
    let mut chronicle: Option<String> = None;
    let mut art: Vec<String> = Vec::new();
    for line in lines {
        let line = line.trim_end();
        if chronicle.is_none() && line.starts_with('#') {
            let text = line[1..].trim();
            chronicle = Some(text.chars().take(MAX_CHRONICLE_CHARS).collect());
            continue;
        }
        art.push(line.chars().take(cols).collect());
    }
    let chronicle = chronicle?;

    // Blank padding at both ends of the art body.
    while art.first().is_some_and(|l| l.trim().is_empty()) {
        art.remove(0);
    }
    while art.last().is_some_and(|l| l.trim().is_empty()) {
        art.pop();
    }
    if art.is_empty() {
        return None; // no art lines: stand still
    }

    // Lock the grid: at most `rows` lines (truncated from the start of the art body),
    // each at most `cols` chars (already applied), then pad to exactly rows x cols.
    art.truncate(rows);
    while art.len() < rows {
        art.push(" ".repeat(cols));
    }
    for line in &mut art {
        let len = line.chars().count();
        if len < cols {
            line.push_str(&" ".repeat(cols - len));
        }
    }

    Some(SanitizedFrame {
        chronicle,
        grid: art,
    })
}

/// Split a `~~~blocks` (or ` ```blocks `) fence off a raw reply: everything before the
/// opener is the art body (chronicle + grid), the lines between opener and closer are the
/// blocks section for the lexicon. The closer is a trimmed, tilde-only line (three or
/// more); an unclosed fence runs to the end of the reply. Tilde grid art never collides
/// with the opener, which requires the literal text `blocks` after the tildes.
pub fn extract_blocks(raw: &str) -> (String, Vec<String>) {
    let lines: Vec<&str> = raw.lines().collect();
    let Some(open_idx) = lines.iter().position(|l| is_blocks_opener(l)) else {
        return (raw.to_string(), Vec::new());
    };
    let art = lines[..open_idx].join("\n");
    let blocks = lines[open_idx + 1..]
        .iter()
        .take_while(|l| !is_blocks_closer(l))
        .map(|l| l.to_string())
        .collect();
    (art, blocks)
}

fn is_blocks_opener(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("~~~blocks") || trimmed.starts_with("```blocks")
}

fn is_blocks_closer(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.len() >= 3 && (trimmed.chars().all(|c| c == '~') || trimmed.chars().all(|c| c == '`'))
}

/// Remove code fences. With no fence present the lines pass through unchanged; with
/// fences present only interior lines are used (dropping prose around the art).
fn strip_fences(raw: &str) -> Vec<&str> {
    let all: Vec<&str> = raw.lines().collect();
    if !all.iter().any(|l| is_fence(l)) {
        return all;
    }
    let mut inside = false;
    let mut interior = Vec::new();
    for line in all {
        if is_fence(line) {
            inside = !inside;
            continue;
        }
        if inside {
            interior.push(line);
        }
    }
    interior
}

fn is_fence(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLS: usize = 8;
    const ROWS: usize = 4;

    fn sanitize_ok(raw: &str) -> SanitizedFrame {
        sanitize(raw, COLS, ROWS).expect("reply should sanitise to a frame")
    }

    #[test]
    fn ordinary_reply_is_extracted_and_padded() {
        let frame = sanitize_ok("# The mist lifts.\n....T...\n~=======\n");
        assert_eq!(frame.chronicle, "The mist lifts.");
        assert_eq!(frame.grid.len(), ROWS);
        assert_eq!(frame.grid[0], "....T...");
        assert_eq!(frame.grid[1], "~=======");
        assert_eq!(frame.grid[2], " ".repeat(COLS));
        assert_eq!(frame.grid[3], " ".repeat(COLS));
        for line in &frame.grid {
            assert_eq!(line.chars().count(), COLS);
        }
    }

    #[test]
    fn fenced_reply_uses_interior_lines() {
        let raw = "```\n# Dawn over the clearing.\n..T..\n~~~~\n```";
        let frame = sanitize_ok(raw);
        assert_eq!(frame.chronicle, "Dawn over the clearing.");
        assert_eq!(frame.grid[0], "..T..   ");
        assert_eq!(frame.grid[1], "~~~~    ");
        // Fence markers and surrounding blank rows are gone; grid is exact.
        assert_eq!(frame.grid.len(), ROWS);
    }

    #[test]
    fn prose_around_a_fence_is_dropped() {
        let raw = "Here is the next frame:\n```\n# A deer passes.\n.~.\n```\nHope you like it!";
        let frame = sanitize_ok(raw);
        assert_eq!(frame.chronicle, "A deer passes.");
        assert_eq!(frame.grid[0], ".~.     ");
        assert!(!frame
            .grid
            .iter()
            .any(|l| l.contains("Here") || l.contains("Hope")));
    }

    #[test]
    fn overlong_lines_are_truncated_to_cols() {
        let line = "X".repeat(90);
        let frame = sanitize_ok(&format!("# long lines\n{line}"));
        assert_eq!(frame.grid[0].chars().count(), COLS);
        assert_eq!(frame.grid[0], "X".repeat(COLS));
    }

    #[test]
    fn too_many_lines_truncates_from_the_start_of_the_art_body() {
        // 30 lines of 90 chars (like the spec scenario, at this test's smaller grid).
        let mut raw = String::from("# Too much.\n");
        for i in 0..30 {
            raw.push_str(&format!("{:02}{}\n", i % 100, "y".repeat(88)));
        }
        let frame = sanitize(&raw, 80, 24).expect("frame");
        assert_eq!(frame.grid.len(), 24);
        for line in &frame.grid {
            assert_eq!(line.chars().count(), 80);
        }
        assert!(frame.grid[0].starts_with("00"), "first art row kept");
        assert!(frame.grid[23].starts_with("23"), "rows beyond 24 dropped");
    }

    #[test]
    fn prose_only_reply_stands_still() {
        assert!(sanitize("The forest grows quiet as dusk settles.", COLS, ROWS).is_none());
    }

    #[test]
    fn empty_reply_stands_still() {
        assert!(sanitize("", COLS, ROWS).is_none());
        assert!(sanitize("   \n  \n", COLS, ROWS).is_none());
    }

    #[test]
    fn chronicle_without_art_stands_still() {
        assert!(sanitize("# A quiet day.", COLS, ROWS).is_none());
    }

    #[test]
    fn long_chronicle_is_capped_at_200_chars() {
        let long = format!("# {}", "z".repeat(500));
        let frame = sanitize_ok(&format!("{long}\n..T..\n"));
        assert_eq!(frame.chronicle.chars().count(), MAX_CHRONICLE_CHARS);
        assert!(frame.chronicle.starts_with("zzz"));
    }

    #[test]
    fn only_the_first_chronicle_line_is_taken() {
        let raw = "# First.\n.....\n# Second.\n~~~~~\n";
        let frame = sanitize_ok(raw);
        assert_eq!(frame.chronicle, "First.");
        // Later '#' lines are grid art (e.g. kingdom walls), not chronicle.
        assert_eq!(frame.grid[0], ".....   ");
        assert_eq!(frame.grid[1], "# Second");
        assert_eq!(frame.grid[2], "~~~~~   ");
    }

    #[test]
    fn chronicle_found_mid_reply_still_extracts() {
        let raw = "..T..\n# The stream floods.\n~~~~\n";
        let frame = sanitize_ok(raw);
        assert_eq!(frame.chronicle, "The stream floods.");
        assert_eq!(frame.grid[0], "..T..   ");
        assert_eq!(frame.grid[1], "~~~~    ");
    }

    #[test]
    fn blank_padding_inside_the_reply_is_trimmed() {
        let raw = "# Padding.\n\n\n....T...\n\n\n~~~~\n\n";
        let frame = sanitize_ok(raw);
        // Blank padding at BOTH ENDS is trimmed; interior blank rows are art and stay.
        assert_eq!(frame.grid[0], "....T...");
        assert_eq!(frame.grid[1], " ".repeat(COLS));
        assert_eq!(frame.grid[2], " ".repeat(COLS));
        assert_eq!(frame.grid[3], "~~~~    ");
    }

    #[test]
    fn fence_with_language_marker_is_handled() {
        let raw = "```text\n# Fenced with lang.\n.~.\n```";
        let frame = sanitize_ok(raw);
        assert_eq!(frame.chronicle, "Fenced with lang.");
        assert_eq!(frame.grid[0], ".~.     ");
    }

    #[test]
    fn unclosed_fence_keeps_interior_lines() {
        let raw = "```\n# Unclosed.\n.~.\n";
        let frame = sanitize_ok(raw);
        assert_eq!(frame.chronicle, "Unclosed.");
        assert_eq!(frame.grid[0], ".~.     ");
    }

    #[test]
    fn multibyte_characters_are_truncated_by_char_not_byte() {
        let wide = "é".repeat(12); // 24 bytes, 12 chars
        let frame = sanitize_ok(&format!("# wide\n{wide}"));
        assert_eq!(frame.grid[0].chars().count(), COLS);
        assert_eq!(frame.grid[0], "é".repeat(COLS));
    }

    // ---- blocks-fence extraction (add-world-memory, task 1.1) ----

    #[test]
    fn reply_without_blocks_fence_is_untouched() {
        let raw = "# No fence.\n.~.\n";
        let (art, blocks) = extract_blocks(raw);
        assert_eq!(art, raw);
        assert!(blocks.is_empty());
    }

    #[test]
    fn blocks_fence_is_split_from_the_art_body() {
        let raw = "# New shape.\n.~.\n~~~blocks\ndoe — a roe deer\n  (o.o)\n~~~\n";
        let (art, blocks) = extract_blocks(raw);
        assert_eq!(art, "# New shape.\n.~.");
        assert_eq!(blocks, vec!["doe — a roe deer", "  (o.o)"]);
        // The fence never reaches the grid.
        let frame = sanitize(&art, COLS, ROWS).expect("art body sanitises");
        assert_eq!(frame.grid[0], ".~.     ");
        assert!(!frame.grid.iter().any(|l| l.contains("doe")));
    }

    #[test]
    fn backtick_blocks_opener_is_accepted() {
        let raw = "# Fenced flavour.\n.~.\n```blocks\nmill — stone mill\n```\n";
        let (art, blocks) = extract_blocks(raw);
        assert_eq!(art, "# Fenced flavour.\n.~.");
        assert_eq!(blocks, vec!["mill — stone mill"]);
    }

    #[test]
    fn unclosed_blocks_fence_runs_to_the_end() {
        let raw = "# Unclosed blocks.\n.~.\n~~~blocks\nwren — a small bird\n  .v.\n";
        let (art, blocks) = extract_blocks(raw);
        assert_eq!(art, "# Unclosed blocks.\n.~.");
        assert_eq!(blocks, vec!["wren — a small bird", "  .v."]);
    }

    #[test]
    fn tilde_grid_art_is_never_swallowed() {
        // A full-width tilde row (the water glyph) must stay art, not a closer or opener.
        let water = "~".repeat(COLS);
        let raw = format!("# Water.\n{water}\n{water}\n~~~blocks\ndoe — deer\n");
        let (art, blocks) = extract_blocks(&raw);
        assert!(art.contains(&water), "tilde art stays in the body: {art}");
        assert_eq!(blocks, vec!["doe — deer"]);
    }

    #[test]
    fn prose_after_the_closer_is_dropped() {
        let raw = "# After.\n.~.\n~~~blocks\ndoe — deer\n~~~\nHope you like it!";
        let (art, blocks) = extract_blocks(raw);
        assert_eq!(art, "# After.\n.~.");
        assert_eq!(blocks, vec!["doe — deer"]);
    }
}
