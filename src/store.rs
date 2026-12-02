//! Frame store: immutable numbered frames, the HEAD pointer, revert, and the fork guard.
//!
//! Layout per openspec/project.md: `worlds/<name>/history/NNNNNN.txt` (append-only, 1-based,
//! zero-padded to 6 digits) with line 1 as a `#`-prefixed chronicle sentence and the remaining
//! lines as the frame grid; `worlds/<name>/HEAD` names the current frame.

use anyhow::{bail, Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Directory holding all worlds, relative to the working directory.
pub const WORLDS_DIR: &str = "worlds";

/// How many chronicle lines accompany a tick's request.
pub const CHRONICLE_WINDOW: u32 = 5;

#[derive(Debug, Clone)]
pub struct Frame {
    pub number: u32,
    /// Chronicle text without the leading `#`; `Some("")` when the frame has none.
    pub chronicle: Option<String>,
    /// The frame grid, one entry per line.
    pub grid: Vec<String>,
}

impl Frame {
    /// The chronicle sentence for display, or a placeholder when missing.
    pub fn chronicle_or_placeholder(&self) -> &str {
        self.chronicle
            .as_deref()
            .filter(|c| !c.is_empty())
            .unwrap_or("(no chronicle)")
    }
}

/// Path of the worlds root for a given working directory.
pub fn worlds_root() -> PathBuf {
    PathBuf::from(WORLDS_DIR)
}

/// Directory of a single world under `root`.
pub fn world_dir(root: &Path, name: &str) -> PathBuf {
    root.join(name)
}

/// Resolve and validate the world directory without touching anything.
pub fn ensure_world(root: &Path, name: &str) -> Result<PathBuf> {
    let dir = world_dir(root, name);
    if !dir.is_dir() {
        bail!(
            "world \"{name}\" not found: no directory at {}",
            dir.display()
        );
    }
    Ok(dir)
}

/// Path of frame number `n` inside a world directory.
pub fn frame_path(dir: &Path, n: u32) -> PathBuf {
    dir.join("history").join(format!("{n:06}.txt"))
}

/// All existing frame numbers, sorted ascending. Non-frame files are ignored.
pub fn list_frames(dir: &Path) -> Result<Vec<u32>> {
    let history = dir.join("history");
    if !history.is_dir() {
        return Ok(Vec::new());
    }
    let entries =
        fs_err_list(&history).with_context(|| format!("reading {}", history.display()))?;
    let mut nums = Vec::new();
    for name in entries {
        let Some(stem) = name.strip_suffix(".txt") else {
            continue;
        };
        if !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(n) = stem.parse::<u32>() {
                nums.push(n);
            }
        }
    }
    nums.sort_unstable();
    Ok(nums)
}

fn fs_err_list(dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    Ok(names)
}

/// The current frame: the number in `HEAD` when present, otherwise the highest existing
/// frame number, otherwise 0.
pub fn head_number(dir: &Path) -> Result<u32> {
    let head_file = dir.join("HEAD");
    if head_file.exists() {
        let raw = std::fs::read_to_string(&head_file)
            .with_context(|| format!("reading HEAD file {}", head_file.display()))?;
        let trimmed = raw.trim();
        return trimmed.parse::<u32>().with_context(|| {
            format!(
                "HEAD file {} does not contain a valid frame number (found {trimmed:?})",
                head_file.display()
            )
        });
    }
    Ok(list_frames(dir)?.last().copied().unwrap_or(0))
}

/// Load frame `n`, parsing the chronicle line and grid.
pub fn load_frame(dir: &Path, n: u32) -> Result<Frame> {
    let path = frame_path(dir, n);
    let raw = std::fs::read_to_string(&path)
        .with_context(|| format!("reading frame {n:06} ({})", path.display()))?;
    Ok(parse_frame_file(n, &raw))
}

fn parse_frame_file(n: u32, raw: &str) -> Frame {
    let mut lines = raw.lines();
    let chronicle = match lines.next() {
        Some(l) if l.starts_with('#') => Some(l[1..].trim().to_string()),
        _ => None,
    };
    Frame {
        number: n,
        chronicle,
        grid: lines.map(|l| l.to_string()).collect(),
    }
}

/// The fork-collision explanation for the frame-store spec: refuse, write nothing,
/// leave HEAD unchanged, and tell the user how to proceed.
fn fork_collision_message(dir: &Path, head: u32) -> String {
    format!(
        "fork collision: HEAD is {head:06} but frame {:06} already exists at {}. \
         The engine never overwrites or deletes frames, so nothing was written and HEAD \
         is unchanged. Resolve the fork before ticking: revert to a different frame whose \
         successor number is free, or move the old timeline's files aside yourself. \
         (Automatic fork snapshots arrive with the add-snapshot-command change.)",
        head + 1,
        frame_path(dir, head + 1).display()
    )
}

/// Refuse when ticking from `head` would overwrite a preserved later frame.
pub fn check_no_fork(dir: &Path, head: u32) -> Result<()> {
    if frame_path(dir, head + 1).exists() {
        bail!("{}", fork_collision_message(dir, head));
    }
    Ok(())
}

/// Write `HEAD` (a mutable pointer, unlike frames).
pub fn set_head(dir: &Path, n: u32) -> Result<()> {
    std::fs::write(dir.join("HEAD"), format!("{n}\n"))
        .with_context(|| format!("writing HEAD for {}", dir.display()))
}

/// Append the next frame after `head` and move HEAD to it. Existing frames are never
/// modified or deleted; a fork collision refuses the whole operation.
pub fn append_frame(dir: &Path, head: u32, chronicle: &str, grid: &[String]) -> Result<u32> {
    check_no_fork(dir, head)?;
    let n = head + 1;
    std::fs::create_dir_all(dir.join("history"))
        .with_context(|| format!("creating {}", dir.join("history").display()))?;
    let path = frame_path(dir, n);
    let mut body = String::new();
    body.push('#');
    body.push(' ');
    body.push_str(chronicle);
    body.push('\n');
    for line in grid {
        body.push_str(line);
        body.push('\n');
    }
    // create_new makes immutability airtight: this never truncates an existing frame.
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .with_context(|| {
            format!(
                "writing frame {n:06} ({}) — an existing frame is never overwritten",
                path.display()
            )
        })?;
    file.write_all(body.as_bytes())
        .with_context(|| format!("writing frame {n:06} ({})", path.display()))?;
    set_head(dir, n)?;
    Ok(n)
}

/// Non-destructive revert: move HEAD to `to` only when that frame exists.
/// Later frames remain on disk and addressable; HEAD is untouched on failure.
pub fn revert(dir: &Path, to: u32) -> Result<()> {
    let target = frame_path(dir, to);
    if !target.exists() {
        bail!(
            "cannot revert: frame {to:06} does not exist ({}) — HEAD unchanged",
            target.display()
        );
    }
    set_head(dir, to)
}

/// Every world directory under `root` with its current HEAD number, sorted by name.
pub fn list_worlds(root: &Path) -> Result<Vec<(String, u32)>> {
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let mut worlds = Vec::new();
    for entry in std::fs::read_dir(root).with_context(|| format!("reading {}", root.display()))? {
        let path = entry
            .with_context(|| format!("reading {}", root.display()))?
            .path();
        if !path.is_dir() {
            continue;
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let head =
            head_number(&path).with_context(|| format!("resolving HEAD for world \"{name}\""))?;
        worlds.push((name, head));
    }
    worlds.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(worlds)
}

/// Chronicles of the last `count` frames up to `head` (oldest first), skipping empty ones.
pub fn recent_chronicles(dir: &Path, head: u32, count: u32) -> Result<Vec<String>> {
    let first = head.saturating_sub(count.saturating_sub(1)).max(1);
    let mut out = Vec::new();
    for n in first..=head {
        if let Ok(frame) = load_frame(dir, n) {
            if let Some(chronicle) = frame.chronicle {
                if !chronicle.is_empty() {
                    out.push(chronicle);
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    fn grid(rows: usize, cols: usize, fill: char) -> Vec<String> {
        vec![fill.to_string().repeat(cols); rows]
    }

    fn write_frame_file(dir: &Path, n: u32, chronicle: &str, grid: &[String]) {
        std::fs::create_dir_all(dir.join("history")).unwrap();
        let mut body = format!("# {chronicle}\n");
        for line in grid {
            body.push_str(line);
            body.push('\n');
        }
        std::fs::write(frame_path(dir, n), body).unwrap();
    }

    #[test]
    fn fresh_world_head_is_zero() {
        let dir = TempDir::new("fresh");
        assert_eq!(head_number(&dir.path).unwrap(), 0);
        assert!(list_frames(&dir.path).unwrap().is_empty());
    }

    #[test]
    fn highest_frame_is_head_when_no_head_file() {
        let dir = TempDir::new("no-head");
        write_frame_file(&dir.path, 1, "one", &grid(2, 4, '.'));
        write_frame_file(&dir.path, 3, "three", &grid(2, 4, '.'));
        write_frame_file(&dir.path, 2, "two", &grid(2, 4, '.'));
        assert_eq!(list_frames(&dir.path).unwrap(), vec![1, 2, 3]);
        assert_eq!(head_number(&dir.path).unwrap(), 3);
    }

    #[test]
    fn head_file_wins_over_higher_frames() {
        let dir = TempDir::new("head-wins");
        for n in 1..=5 {
            write_frame_file(&dir.path, n, "c", &grid(1, 3, 'x'));
        }
        set_head(&dir.path, 2).unwrap();
        assert_eq!(head_number(&dir.path).unwrap(), 2);
    }

    #[test]
    fn unparsable_head_is_a_clear_error() {
        let dir = TempDir::new("bad-head");
        std::fs::write(dir.path.join("HEAD"), "not-a-number\n").unwrap();
        let err = head_number(&dir.path).expect_err("unparsable HEAD must fail");
        assert!(format!("{err:#}").contains("valid frame number"));
    }

    #[test]
    fn frame_roundtrip_parses_chronicle_and_grid() {
        let dir = TempDir::new("roundtrip");
        let g = grid(3, 5, '~');
        write_frame_file(&dir.path, 7, "the stream rises", &g);
        let frame = load_frame(&dir.path, 7).unwrap();
        assert_eq!(frame.number, 7);
        assert_eq!(frame.chronicle.as_deref(), Some("the stream rises"));
        assert_eq!(frame.grid, g);
        assert_eq!(frame.chronicle_or_placeholder(), "the stream rises");
    }

    #[test]
    fn missing_frame_error_names_path() {
        let dir = TempDir::new("missing-frame");
        let err = load_frame(&dir.path, 4).expect_err("missing frame must fail");
        assert!(format!("{err:#}").contains("000004.txt"));
    }

    #[test]
    fn append_advances_and_leaves_old_frames_byte_identical() {
        let dir = TempDir::new("append");
        write_frame_file(&dir.path, 41, "before", &grid(2, 10, '.'));
        let before = std::fs::read(frame_path(&dir.path, 41)).unwrap();

        let n = append_frame(&dir.path, 41, "after", &grid(2, 10, '~')).unwrap();
        assert_eq!(n, 42);
        assert_eq!(head_number(&dir.path).unwrap(), 42);

        let after = std::fs::read(frame_path(&dir.path, 41)).unwrap();
        assert_eq!(before, after, "existing frame must be byte-identical");

        let written = load_frame(&dir.path, 42).unwrap();
        assert_eq!(written.chronicle.as_deref(), Some("after"));
        assert_eq!(written.grid, grid(2, 10, '~'));
    }

    #[test]
    fn append_refuses_fork_collision_and_writes_nothing() {
        let dir = TempDir::new("fork");
        write_frame_file(&dir.path, 87, "old timeline", &grid(1, 4, '.'));
        write_frame_file(&dir.path, 88, "preserved future", &grid(1, 4, '.'));
        set_head(&dir.path, 87).unwrap();
        let preserved = std::fs::read(frame_path(&dir.path, 88)).unwrap();

        let err = append_frame(&dir.path, 87, "new", &grid(1, 4, '~'))
            .expect_err("fork collision must refuse");
        let rendered = format!("{err:#}");
        assert!(rendered.contains("fork collision"), "error: {rendered}");
        assert!(rendered.contains("never overwrites"), "error: {rendered}");

        assert_eq!(head_number(&dir.path).unwrap(), 87, "HEAD unchanged");
        assert_eq!(
            std::fs::read(frame_path(&dir.path, 88)).unwrap(),
            preserved,
            "preserved frame byte-identical"
        );
        assert!(!frame_path(&dir.path, 89).exists(), "nothing new written");
    }

    #[test]
    fn revert_moves_head_and_keeps_later_frames() {
        let dir = TempDir::new("revert");
        for n in 1..=142u32 {
            write_frame_file(&dir.path, n, "c", &grid(1, 2, 'x'));
        }
        revert(&dir.path, 87).unwrap();
        assert_eq!(head_number(&dir.path).unwrap(), 87);
        for n in 88..=142u32 {
            assert!(frame_path(&dir.path, n).exists(), "frame {n} kept");
        }
    }

    #[test]
    fn revert_to_missing_frame_fails_and_head_unchanged() {
        let dir = TempDir::new("revert-missing");
        write_frame_file(&dir.path, 1, "c", &grid(1, 2, 'x'));
        set_head(&dir.path, 1).unwrap();
        let err = revert(&dir.path, 99).expect_err("missing frame must fail");
        assert!(format!("{err:#}").contains("000099.txt"));
        assert!(format!("{err:#}").contains("HEAD unchanged"));
        assert_eq!(head_number(&dir.path).unwrap(), 1);
    }

    #[test]
    fn list_worlds_lists_directories_with_heads_sorted() {
        let root = TempDir::new("worlds-list");
        for (name, head) in [("kingdoms", 17u32), ("forest", 144u32)] {
            let dir = root.path.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            for n in 1..=head {
                write_frame_file(&dir, n, "c", &grid(1, 2, 'x'));
            }
        }
        std::fs::write(root.path.join("a-file.txt"), "not a world").unwrap();

        let worlds = list_worlds(&root.path).unwrap();
        assert_eq!(
            worlds,
            vec![("forest".to_string(), 144), ("kingdoms".to_string(), 17)]
        );
    }

    #[test]
    fn recent_chronicles_takes_the_last_window() {
        let dir = TempDir::new("recent");
        for n in 1..=7u32 {
            write_frame_file(&dir.path, n, &format!("c{n}"), &grid(1, 2, 'x'));
        }
        let recent = recent_chronicles(&dir.path, 7, 5).unwrap();
        assert_eq!(recent, vec!["c3", "c4", "c5", "c6", "c7"]);
    }

    #[test]
    fn recent_chronicles_window_stops_at_frame_one() {
        let dir = TempDir::new("recent-short");
        write_frame_file(&dir.path, 1, "c1", &grid(1, 2, 'x'));
        write_frame_file(&dir.path, 2, "c2", &grid(1, 2, 'x'));
        let recent = recent_chronicles(&dir.path, 2, 5).unwrap();
        assert_eq!(recent, vec!["c1", "c2"]);
    }

    #[test]
    fn check_no_fork_allows_free_successor() {
        let dir = TempDir::new("fork-free");
        write_frame_file(&dir.path, 87, "old timeline", &grid(1, 4, '.'));
        set_head(&dir.path, 87).unwrap();
        assert!(check_no_fork(&dir.path, 87).is_ok());
    }
}
