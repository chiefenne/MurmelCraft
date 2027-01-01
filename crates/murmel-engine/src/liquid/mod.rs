//! The liquid of a two-phase result (`liquid.set`; the maintainer's cards
//! of 2027-01-01): one closed surface from the liquid's share of each
//! cell, as a volume-of-fluid solver writes it (`volume_fraction`).
//!
//! An iso-surface of one half loses liquid thinner than about three
//! cells: a thread one cell thick keeps a tenth of its volume. Here the
//! level follows the liquid instead, so every stretch of it encloses the
//! volume the cells hold:
//!
//! 1. [`net`]: the cells near the surface, of any shape, with their
//!    tetrahedra (those iso-surfaces are cut through, [`crate::tets`]);
//! 2. [`level`]: the corners' values are the mean of the cells about
//!    them, and the level is raised and lowered from place to place until
//!    a window of about three cells holds as much inside the surface as
//!    its cells say; liquid that hangs together in the result is kept
//!    together;
//! 3. [`shell`]: marching tetrahedra, closed with lids where the liquid
//!    touches the boundary of the mesh; the bumps of the cells' size
//!    evened out; each shell brought to its volume.
//!
//! The volume stated is that of the drawn surface, by the divergence
//! theorem, beside the sum of the cells' liquid.
//!
//! Related published work: surfaces that keep each material's volume in
//! its cells (J. C. Anderson, C. Garth, M. A. Duchaineau, K. I. Joy,
//! "Smooth, volume-accurate material interface reconstruction", IEEE
//! Transactions on Visualization and Computer Graphics 16, 2010);
//! marching tetrahedra (A. Doi, A. Koide, IEICE Transactions E74, 1991);
//! the umbrella operator (L. Kobbelt et al., SIGGRAPH 1998). The level
//! that follows the liquid is our own. The patent search of 2027-01-01 is
//! in docs/liquid.md.

mod level;
mod net;
mod shell;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use murmel_mesh::Mesh;
use serde::{Deserialize, Serialize};

use crate::extract::IsoColor;
use crate::field::{Component, FieldChoice, FieldSet, FieldValues};
use shell::{Corner, Shell};

/// The id of the liquid among the items.
pub const LIQUID: &str = "liquid";

/// How the liquid is drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Liquid {
    /// The field with the liquid's share of each cell.
    pub field: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// One colour, or the field on the colour bar.
    #[serde(default)]
    pub color: IsoColor,
    /// Liquid thinner than the cells in a colour of its own.
    #[serde(default)]
    pub thin: bool,
}

fn yes() -> bool {
    true
}

impl Liquid {
    pub fn new(field: impl Into<String>) -> Liquid {
        Liquid {
            field: field.into(),
            enabled: true,
            color: IsoColor::Solid,
            thin: false,
        }
    }

    /// The values the surface is made from.
    pub fn choice(&self) -> FieldChoice {
        FieldChoice {
            name: self.field.clone(),
            component: Component::Magnitude,
        }
    }
}

/// Why a field is not the liquid's share of the cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// No field of this name, or none that looks like a share at all.
    None,
    /// It has several components.
    Vector,
    /// It is not a share: values below 0 or above 1.
    Range,
}

/// Whether a name says "the liquid's share of a cell": FoehnCraft's
/// `volume_fraction`, OpenFOAM's `alpha.water`.
fn says_liquid(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "volume_fraction",
        "liquid_fraction",
        "liquid_volume_fraction",
        "vof",
    ]
    .contains(&n.as_str())
        || ["alpha.water", "alpha.liquid", "alpha.oil", "alpha1"].contains(&n.as_str())
}

/// The field of `set` that holds the liquid's share, if one says so.
pub fn find_field(mesh: &Mesh, set: &FieldSet) -> Option<String> {
    set.names()
        .into_iter()
        .filter(|n| says_liquid(n))
        .find(|n| check(mesh, set, n).is_ok())
        .map(str::to_string)
}

/// Whether field `name` can be the liquid's share of the cells.
pub fn check(mesh: &Mesh, set: &FieldSet, name: &str) -> Result<(), Problem> {
    let f = set.get(name).ok_or(Problem::None)?;
    if f.components != 1 {
        return Err(Problem::Vector);
    }
    let choice = Liquid::new(name).choice();
    // (a solver's share runs over by rounding)
    match set.range_of(mesh, &choice) {
        Some((lo, hi)) if lo >= -0.01 && hi <= 1.01 => Ok(()),
        _ => Err(Problem::Range),
    }
}

/// The surface of the liquid, in the mesh's units.
#[derive(Debug, Default)]
pub struct Body {
    shell: Shell,
    /// Its normals, one for each corner of each triangle.
    normals: Vec<[[f32; 3]; 3]>,
    /// Whether each triangle lies on liquid thinner than the cells.
    thin: Vec<bool>,
    pub facts: Facts,
}

/// What the liquid holds and how well the surface keeps it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Facts {
    /// The sum of the cells' liquid.
    pub volume: f64,
    /// What the drawn surface encloses.
    pub drawn: f64,
    /// Liquid too thinly spread to be drawn anywhere.
    pub mist: f64,
    /// The pieces that do not touch each other, and the gas bubbles in
    /// them.
    pub pieces: usize,
    pub bubbles: usize,
    /// The share of the liquid that is thinner than the cells: no cell
    /// within two of it is filled to nine tenths.
    pub thin: f64,
}

/// A cell this full shows that the liquid about it is thicker than one.
const FULL: f64 = 0.9;

impl Body {
    /// The surface of the liquid `share` (by cell) in `mesh`.
    fn of(mesh: &Mesh, share: &[f64]) -> Body {
        let volume: Vec<f64> = murmel_mesh::par::collect(mesh.cell_count(), 1 << 12, |r| {
            r.map(|c| crate::inspect::cell_volume(mesh, c)).collect()
        });
        let alpha: Vec<f64> = (0..mesh.cell_count())
            .map(|c| net::clean(share.get(c).copied().unwrap_or(0.0)))
            .collect();
        let held = |c: usize| {
            let a = share.get(c).copied().unwrap_or(0.0);
            if a.is_finite() { a * volume[c] } else { 0.0 }
        };
        let total: f64 = (0..mesh.cell_count()).map(held).sum();
        let net = net::Net::of(mesh, &alpha);
        let (psi, filled) = level::find(&net);
        let mut inside = vec![false; mesh.cell_count()];
        net.cell_id.iter().for_each(|&c| inside[c as usize] = true);
        let mut s = Shell::cut(mesh, &net, &psi, |c| {
            alpha[c as usize] == 1.0 && !inside[c as usize]
        });
        s.part();
        let (want, lost) = shell::wanted(&net, &s, &filled, 3);
        let mut size = vec![0.0; s.points.len()];
        for (t, &c) in s.tris.iter().zip(&s.cell) {
            let h = volume[c as usize].cbrt();
            t.iter().for_each(|&i| size[i as usize] = h);
        }
        s.even(&want, &size);
        let volumes = s.volumes();
        let thin_cell = thin_cells(&net);
        let thin_liquid: f64 = thin_cell
            .iter()
            .zip(net.alpha.iter().zip(&net.volume))
            .filter(|(t, _)| **t)
            .map(|(_, (a, v))| a * v)
            .sum();
        let mut is_thin = vec![false; mesh.cell_count()];
        for (&c, &t) in net.cell_id.iter().zip(&thin_cell) {
            is_thin[c as usize] = t;
        }
        let drawn = volumes.iter().sum();
        Body {
            normals: s.shading(),
            thin: s.cell.iter().map(|&c| is_thin[c as usize]).collect(),
            facts: Facts {
                volume: total,
                drawn,
                mist: lost,
                pieces: volumes.iter().filter(|&&v| v > 0.0).count(),
                bubbles: volumes.iter().filter(|&&v| v < 0.0).count(),
                thin: if total > 0.0 {
                    thin_liquid / total
                } else {
                    0.0
                },
            },
            shell: s,
        }
    }

    /// The triangles: the cell each lies in, its corners and their
    /// normals, and whether the liquid is thin there.
    pub(crate) fn triangles(&self) -> impl Iterator<Item = Triangle<'_>> {
        (0..self.shell.tris.len()).map(|k| Triangle { body: self, k })
    }

    pub fn triangle_count(&self) -> usize {
        self.shell.tris.len()
    }

    /// The values of `f` at the surface's points, between the corners of
    /// the tetrahedra they were cut from.
    pub(crate) fn values(&self, mesh: &Mesh, fields: &FieldSet, f: &FieldValues) -> Vec<f64> {
        let at = |i: u32| match self.shell.corners.corner(i) {
            Corner::Node(n) => crate::tets::node_value(f, n),
            Corner::Cell(c) => crate::tets::cell_value(f, c as usize),
            Corner::Face(u) => {
                let ring = mesh.face_nodes(u as usize);
                let fc = crate::tets::face_centre(mesh, ring);
                crate::tets::face_value(mesh, Some(fields), f, u, ring, fc)
            }
        };
        murmel_mesh::par::collect(self.shell.source.len(), 1 << 12, |r| {
            r.map(|i| {
                let s = self.shell.source[i];
                let a = at(s.a);
                if s.a == s.b {
                    a
                } else {
                    a + s.t * (at(s.b) - a)
                }
            })
            .collect()
        })
    }
}

/// One triangle of a [`Body`].
pub(crate) struct Triangle<'a> {
    body: &'a Body,
    k: usize,
}

impl Triangle<'_> {
    pub fn cell(&self) -> u32 {
        self.body.shell.cell[self.k]
    }

    pub fn corners(&self) -> [u32; 3] {
        self.body.shell.tris[self.k]
    }

    pub fn place(&self, i: u32) -> [f64; 3] {
        self.body.shell.points[i as usize]
    }

    pub fn normal(&self, corner: usize) -> [f64; 3] {
        self.body.normals[self.k][corner].map(f64::from)
    }

    pub fn thin(&self) -> bool {
        self.body.thin[self.k]
    }
}

/// The cells of the net whose liquid is thinner than the cells (an empty
/// one: the liquid beside it, whose surface may bulge into it).
fn thin_cells(net: &net::Net) -> Vec<bool> {
    let mut thick: Vec<bool> = net.alpha.iter().map(|&a| a >= FULL).collect();
    for _ in 0..2 {
        let node: Vec<bool> = (0..net.points.len())
            .map(|p| net.node_cells.get(p).iter().any(|&c| thick[c as usize]))
            .collect();
        thick = (0..net.cells())
            .map(|c| net.cell_nodes.get(c).iter().any(|&p| node[p as usize]))
            .collect();
    }
    thick.iter().map(|t| !t).collect()
}

/// The surface of the liquid `liquid` says, made once for the values of
/// its field.
pub fn body(mesh: &Mesh, fields: &FieldSet, liquid: &Liquid) -> Option<Arc<Body>> {
    let values = fields.values_cached(mesh, &liquid.choice())?;
    if values.cell.len() != mesh.cell_count() || mesh.cell_count() == 0 {
        return None;
    }
    Some(
        values
            .liquid
            .get_or_init(|| {
                let _span = murmel_mesh::profile::span("extract.liquid");
                Arc::new(Body::of(mesh, &values.cell))
            })
            .clone(),
    )
}
