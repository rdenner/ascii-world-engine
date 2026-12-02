//! Test-only helpers: self-cleaning temp directories and throwaway worlds.
//!
//! Compiled only under `cargo test`; never part of the shipped binary.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A unique directory under the system temp dir, removed on drop (also on panic unwinding).
pub(crate) struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub(crate) fn new(tag: &str) -> TempDir {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("ascii-we-test-{}-{tag}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// A minimal theme.toml usable by every world-based test.
pub(crate) const TEST_THEME: &str = r#"
system_prompt = "test system prompt"
interval_mins = 1
genesis = "draw the beginning"
"#;

/// A world directory inside a unique temp worlds root.
pub(crate) struct TestWorld {
    pub root: TempDir,
    pub name: String,
}

impl TestWorld {
    pub(crate) fn new(tag: &str) -> TestWorld {
        Self::with_theme(tag, TEST_THEME)
    }

    pub(crate) fn with_theme(tag: &str, theme_toml: &str) -> TestWorld {
        let root = TempDir::new(tag);
        let name = "testworld".to_string();
        let dir = root.path.join(&name);
        std::fs::create_dir_all(&dir).expect("create world dir");
        std::fs::write(dir.join("theme.toml"), theme_toml).expect("write theme.toml");
        TestWorld { root, name }
    }

    pub(crate) fn worlds_root(&self) -> &std::path::Path {
        &self.root.path
    }

    pub(crate) fn dir(&self) -> PathBuf {
        self.root.path.join(&self.name)
    }
}
