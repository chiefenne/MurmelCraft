//! Patch colours by name (the maintainer's ask of 2026-11-30: "when these
//! colours are already available from the definitions of the surface,
//! use these colours; if not, assign some default colours").
//!
//! A patch keeps its colour from the surface model it was named on to
//! the volume mesh made of it, by its name: the window remembers the
//! colour of every patch of a surface model, and every colour you set on
//! a patch (`display.set_color`), in `patch-colors.toml` in the settings
//! folder, and the surface file carries its patches' colours
//! (`FieldData/patch_colors`, [`murmel_mesh::surface_file`]). When a mesh
//! opens, each of its patches takes the colour its surface file gives
//! it, else the one remembered for its name, else the next colour of the
//! patch palette that none of the others took ([`assign`]).
//!
//! Only a session with [`crate::Session::remember_colors`] (the window)
//! reads and writes the file; scripts and agents keep the colours for
//! the session only. A file that cannot be read is an empty one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use murmel_mesh::Mesh;
use serde::{Deserialize, Serialize};

use crate::display::Item;
use crate::theme::{Rgb, Tokens};

/// The file's name in the settings folder.
pub const FILE: &str = "patch-colors.toml";

/// The most names the file keeps; beyond, the oldest go first.
pub const KEEP: usize = 2000;

/// The colours remembered, by patch name, and the order they came in
/// (the latest last), so the oldest go first when there are too many.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    #[serde(default)]
    pub colors: BTreeMap<String, Rgb>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    order: Vec<String>,
}

impl Memory {
    pub fn get(&self, name: &str) -> Option<Rgb> {
        self.colors.get(name).copied()
    }

    pub fn len(&self) -> usize {
        self.colors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }

    /// Remember `color` for `name`; returns whether anything changed.
    pub fn set(&mut self, name: &str, color: Rgb) -> bool {
        if self.get(name) == Some(color) {
            return false;
        }
        self.colors.insert(name.to_string(), color);
        self.order.retain(|n| n != name);
        self.order.push(name.to_string());
        while self.colors.len() > KEEP {
            let Some(old) = self.order.first().cloned() else {
                break;
            };
            self.order.remove(0);
            self.colors.remove(&old);
        }
        true
    }

    /// Forget `name`; returns whether it was remembered.
    pub fn forget(&mut self, name: &str) -> bool {
        self.order.retain(|n| n != name);
        self.colors.remove(name).is_some()
    }

    pub fn clear(&mut self) {
        self.colors.clear();
        self.order.clear();
    }
}

/// The colours remembered in `dir`; empty when there is no file or it
/// cannot be read.
pub fn load(dir: &Path) -> Memory {
    std::fs::read_to_string(dir.join(FILE))
        .ok()
        .and_then(|t| toml::from_str::<Memory>(&t).ok())
        .map(|mut m| {
            // Names the order lost (a file edited by hand) count as old.
            let known: BTreeSet<String> = m.order.iter().cloned().collect();
            let mut order: Vec<String> = m
                .colors
                .keys()
                .filter(|n| !known.contains(*n))
                .cloned()
                .collect();
            order.extend(m.order.into_iter().filter(|n| m.colors.contains_key(n)));
            m.order = order;
            m
        })
        .unwrap_or_default()
}

/// Write the colours to `dir`.
pub fn save(dir: &Path, memory: &Memory) -> Result<PathBuf, String> {
    let text = toml::to_string_pretty(memory).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let p = dir.join(FILE);
    std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

/// The metadata key under which a mesh read from a surface file holds
/// its patches' colours: `#RRGGBB` per patch in patch order, separated
/// by commas, empty for a patch without one.
pub const METADATA_KEY: &str = murmel_mesh::surface_file::COLORS_KEY;

/// The colours `mesh`'s file gives its patches, by patch number.
pub fn file_colors(mesh: &Mesh) -> Vec<Option<Rgb>> {
    let list = mesh.metadata.get(METADATA_KEY);
    (0..mesh.patches.len())
        .map(|i| {
            list.and_then(|l| l.split(',').nth(i))
                .and_then(|c| Rgb::parse(c.trim()))
        })
        .collect()
}

/// The metadata value of [`METADATA_KEY`] for `colors`, by patch number.
pub fn metadata_value(colors: &[Rgb]) -> String {
    colors.iter().map(|c| c.hex()).collect::<Vec<_>>().join(",")
}

/// The colour each patch of `mesh` starts from: its file's, else the one
/// `memory` has for its name, else the next colour of the patch palette
/// that none of those took (the whole palette again once each is taken).
/// Without colours from the file or the memory, patch `i` takes the
/// palette's colour `i`, as it always has; the one patch of a surface
/// model starts in the geometries' grey (the maintainer's card of
/// 2026-12-30), as there is nothing to tell it from.
pub fn assign(mesh: &Mesh, tokens: &Tokens, memory: &Memory) -> BTreeMap<Item, Rgb> {
    let file = file_colors(mesh);
    let known: Vec<Option<Rgb>> = mesh
        .patches
        .iter()
        .enumerate()
        .map(|(i, p)| {
            file.get(i)
                .copied()
                .flatten()
                .or_else(|| memory.get(&p.name))
        })
        .collect();
    let known = match known[..] {
        [None] if mesh.cell_count() == 0 => vec![Some(tokens.mesh.field.geometry)],
        _ => known,
    };
    fill(&known, &tokens.mesh.patch)
        .into_iter()
        .enumerate()
        .map(|(i, c)| (Item::Patch(i as u32), c))
        .collect()
}

/// `known` with each gap filled by the next palette colour the known
/// ones did not take.
fn fill(known: &[Option<Rgb>], palette: &[Rgb]) -> Vec<Rgb> {
    let taken: Vec<Rgb> = known.iter().flatten().copied().collect();
    let free: Vec<Rgb> = palette
        .iter()
        .copied()
        .filter(|c| !taken.contains(c))
        .collect();
    let free = if free.is_empty() {
        palette.to_vec()
    } else {
        free
    };
    let mut k = 0;
    known
        .iter()
        .map(|c| {
            c.unwrap_or_else(|| {
                let c = free
                    .get(k % free.len().max(1))
                    .copied()
                    .unwrap_or(Rgb([128; 3]));
                k += 1;
                c
            })
        })
        .collect()
}

/// Give the patches of `mesh` that `colors` has no colour for (new
/// patches of a surface model) the next free palette colours.
pub fn fill_new(colors: &mut BTreeMap<Item, Rgb>, mesh: &Mesh, tokens: &Tokens, memory: &Memory) {
    let known: Vec<Option<Rgb>> = mesh
        .patches
        .iter()
        .enumerate()
        .map(|(i, p)| {
            colors
                .get(&Item::Patch(i as u32))
                .copied()
                .or_else(|| memory.get(&p.name))
        })
        .collect();
    if known.iter().all(Option::is_some) {
        return;
    }
    for (i, c) in fill(&known, &tokens.mesh.patch).into_iter().enumerate() {
        colors.entry(Item::Patch(i as u32)).or_insert(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use murmel_mesh::{Patch, PatchRole};

    fn mesh(names: &[&str]) -> Mesh {
        let mut m = Mesh::default();
        m.patches = names
            .iter()
            .map(|n| Patch::new(*n, PatchRole::Unspecified))
            .collect();
        m
    }

    /// Invariant: without colours from the file or the memory, patch i
    /// takes the palette's colour i (as before name colours); a name
    /// remembered keeps its colour wherever the patch is, and the others
    /// take the palette colours it did not take.
    #[test]
    fn names_keep_their_colours_and_the_rest_take_free_palette_colours() {
        let t = Tokens::builtin().unwrap();
        let m = mesh(&["inlet", "outlet", "wall"]);
        let plain = assign(&m, &t, &Memory::default());
        for i in 0..3u32 {
            assert_eq!(plain[&Item::Patch(i)], t.patch_color(i as usize));
        }
        let mut mem = Memory::default();
        // "wall" was patch 0 of the surface model.
        assert!(mem.set("wall", t.patch_color(0)));
        assert!(!mem.set("wall", t.patch_color(0)));
        let a = assign(&m, &t, &mem);
        assert_eq!(a[&Item::Patch(2)], t.patch_color(0));
        assert_eq!(a[&Item::Patch(0)], t.patch_color(1));
        assert_eq!(a[&Item::Patch(1)], t.patch_color(2));
        // The surface file's colour wins over the memory.
        let mut m2 = m.clone();
        m2.metadata.insert(METADATA_KEY.into(), ",,#112233".into());
        assert_eq!(
            assign(&m2, &t, &mem)[&Item::Patch(2)],
            Rgb([0x11, 0x22, 0x33])
        );
    }

    /// Invariant: the file keeps the colours and their order through a
    /// write and a read, and the oldest names go first beyond KEEP.
    #[test]
    fn memory_round_trips_and_drops_the_oldest() {
        let dir = std::env::temp_dir().join(format!("murmel-patch-colors-{}", std::process::id()));
        let mut mem = Memory::default();
        mem.set("a", Rgb([1, 2, 3]));
        mem.set("b", Rgb([4, 5, 6]));
        save(&dir, &mem).unwrap();
        assert_eq!(load(&dir), mem);
        assert!(mem.forget("a"));
        assert!(!mem.forget("a"));
        assert_eq!(mem.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
        let mut big = Memory::default();
        for k in 0..=KEEP {
            big.set(&format!("p{k}"), Rgb([0, 0, 0]));
        }
        assert_eq!(big.len(), KEEP);
        assert!(big.get("p0").is_none());
        assert!(big.get(&format!("p{KEEP}")).is_some());
    }
}
