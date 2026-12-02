//! The world lexicon: model-authored named shapes ("blocks") for semantic memory.
//!
//! The model may append a `~~~blocks` fence to a reply (see `sanitize::extract_blocks`);
//! this module parses those entries, enforces the size bounds, upserts them into a capped
//! registry persisted at `worlds/<name>/lexicon.toml`, and renders the KNOWN SHAPES legend
//! injected into ordinary prompts. The lexicon is advisory memory: nothing here ever
//! assembles a grid — the model still draws every pixel.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Registry cap; eviction is least-recently-updated (design.md decision 3).
pub const MAX_BLOCKS: usize = 24;
pub const MAX_NAME_CHARS: usize = 24;
pub const MAX_DESCRIPTION_CHARS: usize = 120;
pub const MAX_STENCIL_ROWS: usize = 8;
pub const MAX_STENCIL_COLS: usize = 24;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub stencil: Vec<String>,
    /// Frame number where the block was first registered.
    pub first_seen: u32,
    /// Frame number of the most recent (re)definition — the eviction order key.
    pub last_updated: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Lexicon {
    #[serde(default, rename = "block")]
    pub blocks: Vec<Block>,
}

/// Where a world's lexicon lives.
pub fn path(world_dir: &Path) -> PathBuf {
    world_dir.join("lexicon.toml")
}

/// Load the lexicon; a missing file is an empty registry, a corrupt one is an error
/// (callers decide the tolerant path — tick.rs warns, renames aside, and continues).
pub fn load(world_dir: &Path) -> Result<Lexicon> {
    let path = path(world_dir);
    if !path.exists() {
        return Ok(Lexicon::default());
    }
    let raw =
        fs::read_to_string(&path).with_context(|| format!("reading \"{}\"", path.display()))?;
    toml::from_str(&raw).with_context(|| format!("parsing \"{}\"", path.display()))
}

/// Persist the lexicon (mutable runtime data, unlike immutable frames).
pub fn save(world_dir: &Path, lexicon: &Lexicon) -> Result<()> {
    let path = path(world_dir);
    let raw = toml::to_string_pretty(lexicon).context("serialising lexicon")?;
    fs::write(&path, raw).with_context(|| format!("writing \"{}\"", path.display()))
}

/// Parse the lines of a blocks fence into valid blocks. Header lines start at column 0
/// (`name — description`); indented lines are that entry's stencil rows. Entries that
/// violate a bound are skipped silently — the grid is the contract, this is a bonus.
pub fn parse_section(lines: &[&str], frame: u32) -> Vec<Block> {
    let mut blocks = Vec::new();
    // Accumulated entry: (name, description, stencil rows).
    let mut current: Option<(String, String, Vec<String>)> = None;

    for raw_line in lines {
        let line = raw_line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some((_, _, stencil)) = current.as_mut() {
                let row: String = line.trim_start().chars().collect();
                if !row.trim().is_empty() {
                    stencil.push(row);
                }
            }
            continue;
        }
        if let Some((name, description, stencil)) = current.take() {
            if let Some(block) = build_block(name, description, stencil, frame) {
                blocks.push(block);
            }
        }
        let (name, description) = split_header(line);
        current = Some((name, description, Vec::new()));
    }
    if let Some((name, description, stencil)) = current.take() {
        if let Some(block) = build_block(name, description, stencil, frame) {
            blocks.push(block);
        }
    }
    blocks
}

/// Tolerant header split: the name is everything before the first dash separator
/// (em-dash, `--`, or colon); a bare name line has an empty description. Prose lines
/// without a separator become invalid names downstream and are skipped.
fn split_header(line: &str) -> (String, String) {
    for separator in ["—", "--", ":"] {
        if let Some(idx) = line.find(separator) {
            return (
                line[..idx].trim().to_string(),
                line[idx + separator.len()..].trim().to_string(),
            );
        }
    }
    (line.trim().to_string(), String::new())
}

fn build_block(
    name: String,
    description: String,
    stencil: Vec<String>,
    frame: u32,
) -> Option<Block> {
    if !is_valid_name(&name) {
        return None;
    }
    if description.chars().count() > MAX_DESCRIPTION_CHARS {
        return None;
    }
    if stencil.len() > MAX_STENCIL_ROWS {
        return None;
    }
    if stencil
        .iter()
        .any(|row| row.chars().count() > MAX_STENCIL_COLS)
    {
        return None;
    }
    Some(Block {
        name,
        description,
        stencil,
        first_seen: frame,
        last_updated: frame,
    })
}

fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

impl Lexicon {
    /// Merge parsed blocks: an existing name keeps its `first_seen` and takes the new
    /// definition; new names append; the cap evicts least-recently-updated blocks.
    pub fn upsert(&mut self, incoming: Vec<Block>) {
        for block in incoming {
            if let Some(existing) = self.blocks.iter_mut().find(|b| b.name == block.name) {
                existing.description = block.description;
                existing.stencil = block.stencil;
                existing.last_updated = block.last_updated;
            } else {
                self.blocks.push(block);
            }
        }
        while self.blocks.len() > MAX_BLOCKS {
            let stalest = self
                .blocks
                .iter()
                .enumerate()
                .min_by_key(|(_, b)| b.last_updated)
                .map(|(i, _)| i)
                .expect("non-empty while over cap");
            self.blocks.remove(stalest);
        }
    }
}

/// The KNOWN SHAPES prompt section, or `None` when the lexicon is empty. The legend
/// carries identity, not position: shapes may move, drift, and grow freely.
pub fn format_legend(lexicon: &Lexicon) -> Option<String> {
    if lexicon.blocks.is_empty() {
        return None;
    }
    let mut legend = String::from(
        "KNOWN SHAPES (already part of the scene — keep them, move them, grow them; \
         do not list them again):\n",
    );
    for block in &lexicon.blocks {
        legend.push_str(&format!("- {}", block.name));
        if !block.description.is_empty() {
            legend.push_str(&format!(" — {}", block.description));
        }
        legend.push('\n');
        for row in &block.stencil {
            legend.push_str("  ");
            legend.push_str(row);
            legend.push('\n');
        }
    }
    Some(legend)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_header_with_stencil() {
        let lines = ["doe — a roe deer at the treeline", "  /\\_/\\", "  (o.o)"];
        let blocks = parse_section(&lines, 7);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].name, "doe");
        assert_eq!(blocks[0].description, "a roe deer at the treeline");
        assert_eq!(blocks[0].stencil, vec!["/\\_/\\", "(o.o)"]);
        assert_eq!(blocks[0].first_seen, 7);
        assert_eq!(blocks[0].last_updated, 7);
    }

    #[test]
    fn tolerant_dash_variants_and_bare_names() {
        let lines = ["mill: stone mill", "wren -- tiny bird", "stream"];
        let blocks = parse_section(&lines, 1);
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0].description, "stone mill");
        assert_eq!(blocks[1].description, "tiny bird");
        assert_eq!(blocks[2].description, "");
        assert!(blocks[2].stencil.is_empty());
    }

    #[test]
    fn malformed_entries_are_skipped() {
        let lines = [
            "the doe bounds across the clearing", // prose: space in name -> skip
            "",                                   // blank
            "mill — the old stone mill at the river bend where the water turns",
            "  too wide", // fine (8 chars)
        ];
        let blocks = parse_section(&lines, 2);
        // Only the mill survives; the prose header and blank line are gone.
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].name, "mill");
    }

    #[test]
    fn size_bounds_are_enforced() {
        let long_name = "x".repeat(MAX_NAME_CHARS + 1);
        let long_description = format!("{} and more", "d".repeat(MAX_DESCRIPTION_CHARS));
        let long_header = format!("ok — {long_description}");
        assert!(parse_section(&[long_name.as_str()], 1).is_empty());
        assert!(
            parse_section(&[long_header.as_str()], 1).is_empty(),
            "overlong description rejects the entry"
        );
    }

    #[test]
    fn stencil_rows_beyond_the_cap_reject_the_entry() {
        let mut lines = vec!["tall — too tall".to_string()];
        for i in 0..MAX_STENCIL_ROWS + 1 {
            lines.push(format!("  row{i}"));
        }
        assert!(parse_section(&lines.iter().map(String::as_str).collect::<Vec<_>>(), 1).is_empty());

        let mut wide = vec!["wide — too wide".to_string()];
        wide.push(format!("  {}", "w".repeat(MAX_STENCIL_COLS + 1)));
        assert!(parse_section(&wide.iter().map(String::as_str).collect::<Vec<_>>(), 1).is_empty());

        // Exactly at the bounds is accepted.
        let mut exact = vec!["exact — at the bounds".to_string()];
        for _ in 0..MAX_STENCIL_ROWS {
            exact.push(format!("  {}", "x".repeat(MAX_STENCIL_COLS)));
        }
        let blocks = parse_section(&exact.iter().map(String::as_str).collect::<Vec<_>>(), 1);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].stencil.len(), MAX_STENCIL_ROWS);
    }

    #[test]
    fn upsert_updates_existing_and_appends_new() {
        let mut lex = Lexicon::default();
        let first = parse_section(&["doe — old description", "  old"], 3);
        lex.upsert(first);
        let second = parse_section(&["doe — new description", "  new"], 9);
        lex.upsert(second);
        assert_eq!(lex.blocks.len(), 1);
        assert_eq!(lex.blocks[0].description, "new description");
        assert_eq!(lex.blocks[0].stencil, vec!["new"]);
        assert_eq!(lex.blocks[0].first_seen, 3, "first_seen survives an update");
        assert_eq!(lex.blocks[0].last_updated, 9);

        lex.upsert(parse_section(&["mill — the mill"], 9));
        assert_eq!(lex.blocks.len(), 2);
    }

    #[test]
    fn cap_evicts_the_least_recently_updated() {
        let mut lex = Lexicon::default();
        for i in 0..MAX_BLOCKS as u32 {
            let name = format!("block{i}");
            lex.upsert(parse_section(&[name.as_str()], i + 1));
        }
        assert_eq!(lex.blocks.len(), MAX_BLOCKS);
        // block0 was updated at frame 1 — the stalest. Touch it, then overflow: block1
        // (updated at frame 2) becomes the eviction target instead.
        lex.upsert(parse_section(&["block0 — refreshed"], 100));
        lex.upsert(parse_section(&["blockX — one too many"], 101));
        assert_eq!(lex.blocks.len(), MAX_BLOCKS);
        assert!(lex.blocks.iter().any(|b| b.name == "block0"));
        assert!(!lex.blocks.iter().any(|b| b.name == "block1"));
    }

    #[test]
    fn save_and_load_round_trip() {
        let temp = crate::testing::TempDir::new("lexicon-round-trip");
        let dir = temp.path.join("w");
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(
            load(&dir).unwrap(),
            Lexicon::default(),
            "missing file is empty"
        );

        let mut lex = Lexicon::default();
        lex.upsert(parse_section(&["doe — a roe deer", "  (o.o)"], 4));
        save(&dir, &lex).unwrap();
        let loaded = load(&dir).unwrap();
        assert_eq!(loaded, lex);

        std::fs::write(path(&dir), "not toml [[[").unwrap();
        assert!(load(&dir).is_err(), "corrupt lexicon is an error");
    }

    #[test]
    fn legend_appears_only_when_blocks_exist() {
        assert_eq!(format_legend(&Lexicon::default()), None);
        let mut lex = Lexicon::default();
        lex.upsert(parse_section(&["doe — a roe deer", "  (o.o)"], 4));
        let legend = format_legend(&lex).expect("legend for a non-empty lexicon");
        assert!(legend.starts_with("KNOWN SHAPES"));
        assert!(legend.contains("- doe — a roe deer"));
        assert!(legend.contains("  (o.o)"));
    }
}
