//! The prototype's colours, read from `tokens.toml` (no colour literal in
//! the code, as in MurmelCraft).

use std::collections::HashMap;

use egui::Color32;

pub struct Tokens {
    map: HashMap<String, Vec<Color32>>,
}

fn hex(s: &str) -> Option<Color32> {
    let h = s.strip_prefix('#')?;
    let n = u32::from_str_radix(h, 16).ok()?;
    (h.len() == 6).then(|| Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

impl Tokens {
    pub fn load() -> Self {
        let mut map: HashMap<String, Vec<Color32>> = HashMap::new();
        let mut key = String::new();
        for line in include_str!("../tokens.toml").lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let values = match line.split_once('=') {
                Some((k, v)) if !k.contains('"') => {
                    key = k.trim().to_string();
                    v
                }
                _ => line,
            };
            let colours = values.split('"').skip(1).step_by(2).filter_map(hex);
            map.entry(key.clone()).or_default().extend(colours);
        }
        Self { map }
    }

    /// The colour of a key; the first of a list.
    pub fn c(&self, key: &str) -> Color32 {
        self.list(key).first().copied().unwrap_or(Color32::PLACEHOLDER)
    }

    pub fn list(&self, key: &str) -> &[Color32] {
        self.map.get(key).map_or(&[], Vec::as_slice)
    }

    /// Entry `i` of a list, round and round.
    pub fn nth(&self, key: &str, i: usize) -> Color32 {
        let l = self.list(key);
        if l.is_empty() { Color32::PLACEHOLDER } else { l[i % l.len()] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_the_window_uses_is_in_the_file() {
        let t = Tokens::load();
        for key in [
            "bg",
            "panel",
            "text",
            "text_dim",
            "accent",
            "problem",
            "ok",
            "curve",
            "curve_corner",
            "grid",
            "edge_one",
            "tie_follow",
            "tie_straight",
            "tie_free",
            "dir_i",
            "dir_j",
            "dim",
            "select",
            "tie_wall",
            "plane",
            "halo",
        ] {
            assert_eq!(t.list(key).len(), 1, "{key}");
        }
        assert_eq!(t.list("block").len(), 12);
        assert_eq!(t.c("bg"), Color32::from_rgb(0x16, 0x18, 0x1B));
    }
}
