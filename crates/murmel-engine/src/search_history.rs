//! What the palette remembers (the maintainer's card of 2026-12-01,
//! "History file plus chats in session"): the last lines typed and run
//! (arrow up brings them back) and what was chosen lately (shown first
//! while nothing is typed, and ranked higher). The list is
//! `search-history.toml` in the settings folder, beside `recent.toml`,
//! the latest first. Only the window adds to it; a list that cannot be
//! read is an empty one.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The list's file name in the settings folder.
pub const FILE: &str = "search-history.toml";
/// The lines and the choices it keeps, each.
pub const KEEP: usize = 200;

/// The lines typed and the entries chosen, the latest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    /// Typed commands that ran (`slice z 0.3`), each once.
    #[serde(default)]
    pub lines: Vec<String>,
    /// The ids of the entries chosen (`clip.set:x`, `item:patch:outlet`,
    /// `help:clip`), each once.
    #[serde(default)]
    pub used: Vec<String>,
}

impl History {
    /// Put a typed line first.
    pub fn add_line(&mut self, line: &str) {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        self.lines.retain(|l| l != line);
        self.lines.insert(0, line.to_string());
        self.lines.truncate(KEEP);
    }

    /// Put a chosen entry first.
    pub fn add_used(&mut self, id: &str) {
        self.used.retain(|u| u != id);
        self.used.insert(0, id.to_string());
        self.used.truncate(KEEP);
    }

    /// How lately `id` was chosen, from 1 (just now) down towards 0
    /// (long ago or never).
    pub fn recency(&self, id: &str) -> f32 {
        self.used
            .iter()
            .position(|u| u == id)
            .map_or(0.0, |k| 1.0 - k as f32 / KEEP as f32)
    }
}

/// The history in `dir`; empty when there is none or it cannot be read.
pub fn load(dir: &Path) -> History {
    std::fs::read_to_string(dir.join(FILE))
        .ok()
        .and_then(|t| toml::from_str::<History>(&t).ok())
        .unwrap_or_default()
}

/// Write the history to `dir`.
pub fn save(dir: &Path, h: &History) -> Result<PathBuf, String> {
    let text = toml::to_string_pretty(h).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let p = dir.join(FILE);
    std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a line or a choice made again moves to the front
    /// instead of standing twice, each list keeps the latest KEEP, the
    /// history survives a write and a read, and a missing or broken file
    /// is an empty history. Breaks if arrow up could bring the same line
    /// twice, the file grew without end, or a damaged file stopped the
    /// window.
    #[test]
    fn latest_first_once_and_kept() {
        let mut h = History::default();
        h.add_line("slice z 0.3");
        h.add_line("view top");
        h.add_line("slice z 0.3");
        h.add_line("  ");
        assert_eq!(h.lines, ["slice z 0.3", "view top"]);
        for k in 0..KEEP + 5 {
            h.add_used(&format!("c{k}"));
        }
        assert_eq!(h.used.len(), KEEP);
        assert_eq!(h.used[0], format!("c{}", KEEP + 4));
        assert!(h.recency(&h.used[0].clone()) > h.recency(&h.used[5].clone()));
        assert_eq!(h.recency("never"), 0.0);
        let dir =
            std::env::temp_dir().join(format!("murmel-search-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load(&dir), History::default());
        save(&dir, &h).unwrap();
        assert_eq!(load(&dir), h);
        std::fs::write(dir.join(FILE), "lines = 3").unwrap();
        assert_eq!(load(&dir), History::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
