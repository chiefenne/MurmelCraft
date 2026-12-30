//! The two sides of a surface (the maintainer's cards of 2026-12-30:
//! "the colour inside should be different as the colour outside, eg grey
//! outside, red-ish inside"): a face shows its own colour from outside
//! and the inside colour from behind, so an open or cut geometry reads
//! at a glance and a face wound the wrong way stands out.
//!
//! Outside is where a face's corners run anticlockwise. A face of a
//! volume mesh is turned so that its cell lies inside, whichever way the
//! file lists it, so a body standing in the flow shows its inside colour
//! to the flow (card 3); the faces of an STL or STEP file stay as the
//! file has them. *Swap inside and outside* exchanges the two for a
//! geometry, the mesh or one patch.
//!
//! The renderer asks the GPU which side a triangle shows (WGSL's
//! `front_facing`, the long-published two-sided material of OpenGL's
//! `glMaterial` front and back). The patent search of 2026-12-30 (Google
//! Patents; two-sided lighting, surfaces of finite element meshes, clipped
//! solids) found nothing in force on it: US20030169255A1 is abandoned,
//! CN101982837A ceased, EP0548629A2 withdrawn, US5570460A and
//! EP0740273B1 expired.

use std::collections::{BTreeMap, BTreeSet};

use murmel_mesh::Mesh;

use crate::display::{Display, Item};
use crate::theme::{Rgb, Tokens};

/// Which surfaces show an inside colour, and the choices made for single
/// ones (`display.sides`).
#[derive(Clone, Debug, PartialEq)]
pub struct Sides {
    /// The switch for all of them; on unless changed.
    pub on: bool,
    /// Whether the outside faces of a volume mesh show it too. Geometries
    /// and surface models (STL, STEP) always do.
    pub mesh: bool,
    /// The inside colours set on single items: the mesh, a patch or a
    /// geometry.
    pub inside: BTreeMap<Item, Rgb>,
    /// The items whose inside and outside are swapped.
    pub swapped: BTreeSet<Item>,
}

impl Default for Sides {
    fn default() -> Self {
        Sides {
            on: true,
            mesh: false,
            inside: BTreeMap::new(),
            swapped: BTreeSet::new(),
        }
    }
}

/// The inside colour of a vertex as the renderer takes it: sRGB, then
/// one of [`ONE_SIDED`], [`SWAPPED`] and [`TWO_SIDED`].
pub type Inside = [u8; 4];

/// The same colour from both sides.
pub const ONE_SIDED: u8 = 0;
/// The inside colour from the front, the face's own from behind.
pub const SWAPPED: u8 = 128;
/// The face's own colour from the front, the inside colour from behind.
pub const TWO_SIDED: u8 = 255;

/// No inside colour.
pub const NONE: Inside = [0, 0, 0, ONE_SIDED];

impl Sides {
    /// Whether an item can have an inside colour of its own.
    pub fn takes(item: Item) -> bool {
        matches!(
            item,
            Item::Mesh | Item::MeshSurface | Item::Patch(_) | Item::Geometry(_)
        )
    }

    /// Forget the choices for single items (another mesh opens).
    pub fn forget_items(&mut self) {
        self.inside.clear();
        self.swapped.clear();
    }

    /// Name the items again: `to` gives an item's new name, `None` when
    /// it is gone.
    pub(crate) fn rename(&mut self, to: impl Fn(Item) -> Option<Item>) {
        self.inside = std::mem::take(&mut self.inside)
            .into_iter()
            .filter_map(|(i, c)| to(i).map(|i| (i, c)))
            .collect();
        self.swapped = std::mem::take(&mut self.swapped)
            .into_iter()
            .filter_map(to)
            .collect();
    }

    /// Whether the mesh's own faces are drawn the same with `other`
    /// (`always`: they are those of an STL or STEP file or a
    /// mesh's surface, which show an inside whatever `mesh` says), so that only
    /// the geometries beside it change.
    pub(crate) fn same_mesh(&self, other: &Sides, always: bool) -> bool {
        let shows = |s: &Sides| s.on && (s.mesh || always);
        if !shows(self) && !shows(other) {
            return true;
        }
        let own = |s: &Sides| {
            let geometry = |i: &Item| matches!(i, Item::Geometry(_));
            (
                shows(s),
                s.inside
                    .iter()
                    .filter(|(i, _)| !geometry(i))
                    .map(|(i, c)| (*i, *c))
                    .collect::<Vec<_>>(),
                s.swapped
                    .iter()
                    .copied()
                    .filter(|i| !geometry(i))
                    .collect::<Vec<_>>(),
            )
        };
        own(self) == own(other)
    }
}

impl Display {
    /// Whether the open mesh's own faces show an inside colour.
    pub fn mesh_two_sided(&self) -> bool {
        self.sides.on && (self.sides.mesh || self.surface_model)
    }

    /// The inside colour of `item`: its own, a patch's else the mesh's,
    /// else the colour of every geometry's inside.
    pub fn inside_color(&self, tokens: &Tokens, item: Item) -> Rgb {
        let set = |i: Item| self.sides.inside.get(&i).copied();
        set(item)
            .or_else(|| match item {
                Item::Patch(_) => set(Item::Mesh),
                _ => None,
            })
            .unwrap_or(tokens.mesh.field.geometry_inside)
    }

    /// Whether the inside and outside of `item` are swapped; a patch
    /// swapped in a mesh swapped as a whole is back as it was.
    pub fn is_swapped(&self, item: Item) -> bool {
        let has = |i: Item| self.sides.swapped.contains(&i);
        match item {
            Item::Patch(_) => has(item) != has(Item::Mesh),
            _ => has(item),
        }
    }

    /// What the renderer takes for the faces of `item` (`picked`: with
    /// the selection's colour mixed in as into the outside).
    fn inside(&self, tokens: &Tokens, item: Item, picked: bool) -> Inside {
        let c = self.inside_color(tokens, item);
        let c = if picked {
            let mix = tokens.mesh.selection_mix.clamp(0.0, 1.0);
            let sel = tokens.mesh.selection;
            Rgb(std::array::from_fn(|k| {
                (f32::from(c.0[k]) * (1.0 - mix) + f32::from(sel.0[k]) * mix).round() as u8
            }))
        } else {
            c
        };
        let side = if self.is_swapped(item) {
            SWAPPED
        } else {
            TWO_SIDED
        };
        [c.0[0], c.0[1], c.0[2], side]
    }

    /// The inside of a boundary face on patch `p` of the open mesh.
    pub(crate) fn patch_inside(&self, tokens: &Tokens, p: u32, picked: bool) -> Inside {
        if self.mesh_two_sided() {
            self.inside(tokens, Item::Patch(p), picked)
        } else {
            NONE
        }
    }

    /// Whether added geometry `k` shows an inside colour. Scenery stands
    /// round the model and is mostly seen from within, so it does only
    /// with a colour or a swap of its own.
    pub fn geometry_two_sided(&self, k: usize) -> bool {
        let item = Item::Geometry(k as u32);
        self.sides.on
            && self.added.get(k).is_some_and(|g| {
                !g.scenery
                    || self.sides.inside.contains_key(&item)
                    || self.sides.swapped.contains(&item)
            })
    }

    /// The inside of the faces of added geometry `k`.
    pub(crate) fn geometry_inside(&self, tokens: &Tokens, k: usize, picked: bool) -> Inside {
        if self.geometry_two_sided(k) {
            self.inside(tokens, Item::Geometry(k as u32), picked)
        } else {
            NONE
        }
    }
}

/// Whether the polygon with corners `pts` and normal `n` is wound so that
/// its front looks into the cell whose nodes have their mean at `cell`.
pub(crate) fn looks_in(pts: &[[f64; 3]], n: [f64; 3], cell: [f64; 3]) -> bool {
    let k = pts.len().max(1) as f64;
    let mut along = 0.0;
    for d in 0..3 {
        let mean = pts.iter().map(|p| p[d]).sum::<f64>() / k;
        along += n[d] * (mean - cell[d]);
    }
    along < 0.0
}

/// Whether the boundary of `mesh`, which has no cells to tell (an
/// overview), encloses a negative volume: every face is wound with its
/// front inwards.
pub(crate) fn inside_out(mesh: &Mesh) -> bool {
    let o = mesh.bounds().center();
    let at = |i: u32| -> [f64; 3] {
        let p = mesh.points.get(i as usize).copied().unwrap_or(o);
        [p[0] - o[0], p[1] - o[1], p[2] - o[2]]
    };
    let mut six = 0.0;
    for f in mesh.boundary.iter() {
        for k in 1..f.len().saturating_sub(1) {
            let (a, b, c) = (at(f[0]), at(f[k]), at(f[k + 1]));
            six += a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]);
        }
    }
    six < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::Surface;
    use murmel_mesh::{NO_CELL, Polygons};

    fn channel() -> Mesh {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/channel/foehncraft.vtu");
        murmel_mesh::read(&p).unwrap()
    }

    /// The boundary triangles of `s` whose front looks into their cell,
    /// and how many have an inside colour.
    fn wrong(mesh: &Mesh, s: &Surface) -> (usize, usize) {
        let (mut bad, mut two) = (0, 0);
        for (t, tri) in s.indices.as_chunks::<3>().0.iter().enumerate() {
            let side = s.inside.get(tri[0] as usize).map_or(ONE_SIDED, |i| i[3]);
            if side == ONE_SIDED || s.tri_cell[t] == NO_CELL {
                continue;
            }
            two += 1;
            let p = tri.map(|i| s.positions[i as usize].map(f64::from));
            let (a, b) = (
                [0, 1, 2].map(|k| p[1][k] - p[0][k]),
                [0, 1, 2].map(|k| p[2][k] - p[0][k]),
            );
            let n = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            let c = crate::surface::cell_mean(mesh, s.tri_cell[t] as usize);
            let c = [0, 1, 2].map(|k| c[k] - s.origin[k]);
            bad += usize::from(looks_in(&p, n, c));
        }
        (bad, two)
    }

    /// Invariant: with the inside colour on, every boundary triangle of a
    /// volume mesh has its front outside its cell, also where the file
    /// winds the face the other way, whole and cut flat; the section of
    /// the cut stays one-sided; off, no buffer is made. A lost turn
    /// paints outside faces red in some files only, which no picture of
    /// our own fixtures shows.
    #[test]
    fn faces_of_a_mesh_are_turned_out_of_their_cells() {
        let mut mesh = channel();
        let t = Tokens::builtin().unwrap();
        // every second boundary face wound the other way
        let mut turned = Polygons::new();
        for (i, f) in mesh.boundary.iter().enumerate() {
            let mut f = f.to_vec();
            if i % 2 == 0 {
                f.reverse();
            }
            turned.push(f);
        }
        mesh.boundary = turned;
        let mut d = Display::default();
        assert!(Surface::build(&mesh, &t, &d).inside.is_empty());
        d.sides.mesh = true;
        let s = Surface::build(&mesh, &t, &d);
        let (bad, two) = wrong(&mesh, &s);
        assert!(bad == 0 && two == s.triangles(), "{bad} wrong of {two}");
        let b = mesh.bounds();
        d.clips = vec![crate::clip::Clip {
            targets: Default::default(),
            origin: b.center(),
            normal: [0.0, 0.0, 1.0],
            mode: crate::clip::ClipMode::Flat,
            enabled: true,
        }];
        let s = Surface::build(&mesh, &t, &d);
        let (bad, two) = wrong(&mesh, &s);
        assert!(bad == 0 && two > 0 && two < s.triangles(), "{bad} of {two}");
    }

    /// Invariant: an overview, which has no cells, is turned as a whole
    /// when its boundary encloses a negative volume; a surface model is
    /// left as its file has it. Only `inside_out` tells them, and no
    /// overview fixture is wound inwards.
    #[test]
    fn an_overview_wound_inwards_is_turned_as_a_whole() {
        let mut mesh = channel();
        assert!(!inside_out(&mesh));
        let mut turned = Polygons::new();
        for f in mesh.boundary.iter() {
            turned.push(f.iter().rev().copied());
        }
        mesh.boundary = turned;
        assert!(inside_out(&mesh));
    }

    /// Invariant: an item that goes takes its inside colour and swap
    /// along and the ones after it keep theirs under their new number; a
    /// patch swapped in a swapped mesh is back as it was; scenery is
    /// one-sided until it gets a colour. The tools' test sets them but
    /// removes nothing.
    #[test]
    fn choices_follow_their_items() {
        let t = Tokens::builtin().unwrap();
        let mut d = Display::default();
        for _ in 0..3 {
            let shape = crate::geometry::shape_of(&channel(), std::path::Path::new("a.vtu"));
            d.added
                .push(crate::geometry::Added::new("a.vtu".into(), shape));
        }
        let red = Rgb([200, 1, 2]);
        d.sides.inside.insert(Item::Geometry(2), red);
        d.sides.swapped.insert(Item::Geometry(1));
        d.remove_added(0);
        assert_eq!(d.inside_color(&t, Item::Geometry(1)), red);
        assert!(d.is_swapped(Item::Geometry(0)) && !d.is_swapped(Item::Geometry(1)));
        d.added[0].scenery = true;
        assert!(d.geometry_two_sided(0));
        d.sides.swapped.clear();
        assert!(!d.geometry_two_sided(0) && d.geometry_two_sided(1));
        d.sides.swapped.insert(Item::Mesh);
        assert!(d.is_swapped(Item::Patch(3)));
        d.sides.swapped.insert(Item::Patch(3));
        assert!(!d.is_swapped(Item::Patch(3)));
    }
}
