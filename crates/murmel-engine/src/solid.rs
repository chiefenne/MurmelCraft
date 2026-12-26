//! What the solver takes as solid (the maintainer's card of 2026-12-26:
//! "Heal step and a slice of inside/distance"): a plane through a surface
//! model that shows where a point counts as inside, or how far it is from
//! the wall.
//!
//! Both come from `mesh_query`, the crate FoehnCraft cuts its meshes with,
//! so the picture is what a run sees, also on a broken surface. A point is
//! solid where the generalised winding number is above one half
//! (A. Jacobson, L. Kavan and O. Sorkine-Hornung, "Robust inside-outside
//! segmentation using generalized winding numbers", ACM Transactions on
//! Graphics 32(4), 2013; the fast sum of G. Barill et al., "Fast winding
//! numbers for soups and clouds", ACM Transactions on Graphics 37(4),
//! 2018). On a sound surface that number is 1 inside and 0 outside. Next
//! to a hole it lies between, inside a second shell it is 2, inside a shell
//! wound inward it is -1: such places are drawn as doubtful.
//!
//! The plane is a grid of [`ACROSS`] cells along its longer side. The
//! signed distance at the grid's points places the wall inside a cell by
//! linear interpolation; the doubt is judged per point.

use std::sync::{Arc, Mutex, PoisonError};

use murmel_mesh::{Mesh, MeshError, NO_CELL, par};
use serde::{Deserialize, Serialize};

use crate::Session;
use crate::surface::Surface;
use crate::theme::Tokens;

/// The grid's cells along the longer side of the plane.
pub const ACROSS: usize = 200;
/// How far the winding number may be from 1 (solid) or 0 (open) before a
/// place is doubtful. The fast sum is within 0.005 of the exact one.
pub const DOUBT: f64 = 0.2;
/// How opaque the model is drawn around its slice at most.
pub const AROUND: f32 = 0.12;
/// The colour map of the distance: one for ranges around zero.
const MAP: &str = "rainbow_uniform";
/// About so many contour lines between the wall and the end of the range.
const CONTOURS: f64 = 5.0;

/// What the plane shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Show {
    /// Solid, open and doubtful places.
    #[default]
    Inside,
    /// The signed distance to the surface, negative inside the solid.
    Distance,
}

/// The plane: across axis `axis` (0 to 2) at the coordinate `at`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SolidPlane {
    pub axis: usize,
    pub at: f64,
    pub show: Show,
}

/// What was found on the plane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct SolidFigures {
    /// The solid area of the plane.
    pub solid_area: f64,
    /// The share of the solid and open places that are doubtful.
    pub doubtful: f64,
    /// The largest distance to the surface inside the solid.
    pub deepest: f64,
    /// The end of the colour range of the distance, on both sides of 0,
    /// and the step of its contour lines.
    pub range: f64,
    pub step: f64,
}

/// The plane as the view draws it: made once for a surface.
#[derive(Clone, Debug)]
pub struct SolidDraw {
    pub plane: SolidPlane,
    pub figures: SolidFigures,
    /// The surface it is of.
    surface: u64,
    grid: Arc<Grid>,
}

impl PartialEq for SolidDraw {
    fn eq(&self, o: &Self) -> bool {
        self.plane == o.plane && self.surface == o.surface
    }
}

/// The two numbers at the points of the plane, `n[0] + 1` by `n[1] + 1`,
/// the first of the plane's two axes fastest.
#[derive(Debug)]
struct Grid {
    axes: [usize; 2],
    lo: [f64; 2],
    side: f64,
    n: [usize; 2],
    winding: Vec<f64>,
    distance: Vec<f64>,
}

/// A surface ready for queries, with the mark of the mesh it is of.
type Kept = Option<(u64, Arc<mesh_query::Surface>)>;

/// The search tree of the last surface asked, shared by the copies of a
/// session.
#[derive(Clone, Debug, Default)]
pub struct Slot(Arc<Mutex<Kept>>);

fn err(message: impl Into<String>) -> MeshError {
    MeshError::new("PREP012", message)
}

impl Grid {
    fn point(&self, plane: &SolidPlane, i: usize, j: usize) -> [f64; 3] {
        let mut p = [0.0; 3];
        p[plane.axis] = plane.at;
        p[self.axes[0]] = self.lo[0] + i as f64 * self.side;
        p[self.axes[1]] = self.lo[1] + j as f64 * self.side;
        p
    }

    fn at(&self, i: usize, j: usize) -> usize {
        j * (self.n[0] + 1) + i
    }

    /// How far the winding number at grid point `k` is from that of a sound
    /// surface, less [`DOUBT`]: above 0 the place is doubtful.
    fn doubt(&self, k: usize) -> f64 {
        let sound = if self.distance[k] < 0.0 { 1.0 } else { 0.0 };
        (self.winding[k] - sound).abs() - DOUBT
    }
}

/// A number like 1, 2 or 5 times a power of ten, at most `x`.
fn round_step(x: f64) -> f64 {
    let p = 10f64.powf(x.log10().floor());
    [5.0, 2.0, 1.0]
        .into_iter()
        .map(|m| m * p)
        .find(|s| *s <= x * (1.0 + 1e-9))
        .unwrap_or(p)
}

fn make(mesh: &Mesh, body: &mesh_query::Surface, plane: SolidPlane) -> (Grid, SolidFigures) {
    let b = mesh.bounds();
    let axes = match plane.axis {
        0 => [1, 2],
        1 => [2, 0],
        _ => [0, 1],
    };
    let ext = axes.map(|k| b.max[k] - b.min[k]);
    let longer = ext[0].max(ext[1]).max(1e-9 * b.radius());
    let side = 1.12 * longer / ACROSS as f64;
    let n = ext.map(|e| (((e + 0.12 * longer) / side).round() as usize).max(1));
    let lo = [0, 1].map(|k| {
        let middle = 0.5 * (b.min[axes[k]] + b.max[axes[k]]);
        middle - 0.5 * n[k] as f64 * side
    });
    let mut g = Grid {
        axes,
        lo,
        side,
        n,
        winding: Vec::new(),
        distance: Vec::new(),
    };
    let count = (n[0] + 1) * (n[1] + 1);
    let both: Vec<(f64, f64)> = par::collect(count, 256, |r| {
        r.map(|k| {
            let q = g.point(&plane, k % (n[0] + 1), k / (n[0] + 1));
            (body.winding_number(q), body.signed_distance(q))
        })
        .collect()
    });
    (g.winding, g.distance) = both.into_iter().unzip();
    let mut f = SolidFigures {
        solid_area: 0.0,
        doubtful: (0..count).filter(|&k| g.doubt(k) > 0.0).count() as f64 / count as f64,
        ..Default::default()
    };
    let farthest = g.distance.iter().fold(0.0f64, |m, d| m.max(d.abs()));
    f.deepest = g.distance.iter().fold(0.0f64, |m, d| m.max(-d));
    // the inside decides the range, unless it is thin
    f.range = match f.deepest {
        d if d > 0.02 * farthest => d,
        _ if f.deepest > 0.0 => 0.02 * farthest,
        _ => farthest,
    };
    f.step = if f.range > 0.0 {
        round_step(f.range / CONTOURS)
    } else {
        0.0
    };
    for j in 0..n[1] {
        for i in 0..n[0] {
            f.solid_area += area(&part(&g.cell(i, j), -1.0));
        }
    }
    (g, f)
}

/// A corner of a drawn piece: its place on the plane, its distance, its
/// winding number and how far that is past [`DOUBT`].
#[derive(Clone, Copy, Debug)]
struct Corner {
    at: [f64; 2],
    d: f64,
    w: f64,
    doubt: f64,
}

impl Corner {
    fn mix(&self, o: &Corner, t: f64) -> Corner {
        let m = |a: f64, b: f64| a + t * (b - a);
        Corner {
            at: [m(self.at[0], o.at[0]), m(self.at[1], o.at[1])],
            d: m(self.d, o.d),
            w: m(self.w, o.w),
            doubt: m(self.doubt, o.doubt),
        }
    }

    /// Whether solid turns to open between here and `o` away from the
    /// surface, in the mouth of a hole: a distance changes by no more than
    /// the way between two places, so the two together show it.
    fn leaps(&self, o: &Corner) -> bool {
        let way = (self.at[0] - o.at[0]).hypot(self.at[1] - o.at[1]);
        (self.d < 0.0) != (o.d < 0.0) && self.d.abs() + o.d.abs() > 1.01 * way
    }

    /// The wall between here and `o`: where the distance is 0, in the
    /// mouth of a hole where the winding number is one half.
    fn wall(&self, o: &Corner) -> Corner {
        let t = if self.leaps(o) {
            (0.5 - self.w) / (o.w - self.w)
        } else {
            self.d / (self.d - o.d)
        };
        Corner {
            d: 0.0,
            ..self.mix(
                o,
                if t.is_finite() {
                    t.clamp(0.0, 1.0)
                } else {
                    0.5
                },
            )
        }
    }
}

impl Grid {
    /// The four corners of grid cell `(i, j)` around it.
    fn cell(&self, i: usize, j: usize) -> [Corner; 4] {
        [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| {
            let k = self.at(i, j);
            Corner {
                at: [
                    self.lo[0] + i as f64 * self.side,
                    self.lo[1] + j as f64 * self.side,
                ],
                d: self.distance[k],
                w: self.winding[k],
                doubt: self.doubt(k),
            }
        })
    }
}

/// The corners of `p` where `keep` is positive, with those `cross` finds
/// between a kept and a dropped one (Sutherland and Hodgman).
fn clip(
    p: &[Corner],
    keep: impl Fn(&Corner) -> f64,
    cross: impl Fn(&Corner, &Corner) -> Corner,
) -> Vec<Corner> {
    let mut out = Vec::with_capacity(p.len() + 1);
    for k in 0..p.len() {
        let (a, b) = (&p[k], &p[(k + 1) % p.len()]);
        let (ka, kb) = (keep(a), keep(b));
        if ka >= 0.0 {
            out.push(*a);
        }
        if (ka > 0.0 && kb < 0.0) || (ka < 0.0 && kb > 0.0) {
            out.push(cross(a, b));
        }
    }
    out
}

/// The part of the cell `c` that is solid (`sign` -1) or open (1). The
/// corners on the other side take the doubt of this side, so that the
/// step of the winding number at the wall is none.
fn part(c: &[Corner; 4], sign: f64) -> Vec<Corner> {
    let mine = |c: &&Corner| c.d * sign > 0.0;
    let n = c.iter().filter(mine).count().max(1) as f64;
    let doubt = c.iter().filter(mine).map(|c| c.doubt).sum::<f64>() / n;
    let c = c.map(|c| match mine(&&c) {
        true => c,
        false => Corner { doubt, ..c },
    });
    clip(&c, |c| c.d * sign, Corner::wall)
}

/// The part of `p` that is doubtful (`sign` 1) or not (-1).
fn doubtful(p: &[Corner], sign: f64) -> Vec<Corner> {
    clip(
        p,
        |c| c.doubt * sign,
        |a, b| a.mix(b, (a.doubt / (a.doubt - b.doubt)).clamp(0.0, 1.0)),
    )
}

fn area(p: &[Corner]) -> f64 {
    let n = p.len();
    let twice: f64 = (0..n)
        .map(|k| {
            let (a, b) = (p[k].at, p[(k + 1) % n].at);
            a[0] * b[1] - a[1] * b[0]
        })
        .sum();
    0.5 * twice.abs()
}

/// The line where the distance is `level` in a grid cell, cut into its two
/// triangles so that no case is ambiguous.
fn contour(q: &[Corner; 4], level: f64, out: &mut Vec<[[f64; 2]; 2]>) {
    for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
        let mut ends = Vec::with_capacity(2);
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if (a.d < level) == (b.d < level) {
                continue;
            }
            if level == 0.0 {
                ends.push(a.wall(&b).at);
            } else if !a.leaps(&b) {
                ends.push(a.mix(&b, (level - a.d) / (b.d - a.d)).at);
            }
        }
        if let [a, b] = ends[..] {
            out.push([a, b]);
        }
    }
}

/// Draw the plane into `s`: its pieces in the colours of what it shows,
/// the wall as a thick line and, for the distance, contour lines.
pub(crate) fn append(s: &mut Surface, tokens: &Tokens, display: &crate::Display) {
    let Some(draw) = &display.solid else {
        return;
    };
    let (g, plane, f) = (&*draw.grid, &draw.plane, &draw.figures);
    let t = &tokens.mesh.field;
    let map = crate::colormap::get(MAP);
    let shade = |d: f64| match map {
        Some(m) if f.range > 0.0 => m.sample(0.5 + 0.5 * d / f.range, false).linear(),
        _ => t.none.linear(),
    };
    let origin = s.origin;
    let place = |p: [f64; 2]| {
        let mut x = [0.0; 3];
        x[plane.axis] = plane.at;
        x[g.axes[0]] = p[0];
        x[g.axes[1]] = p[1];
        [0, 1, 2].map(|k| (x[k] - origin[k]) as f32)
    };
    let mut normal = [0.0f32; 3];
    normal[plane.axis] = 1.0;
    let mut wall = Vec::new();
    let mut lines = Vec::new();
    for j in 0..g.n[1] {
        for i in 0..g.n[0] {
            let cell = g.cell(i, j);
            for (sign, plain) in [(-1.0, t.solid_inside), (1.0, t.solid_open)] {
                let whole = part(&cell, sign);
                let pieces = match plane.show {
                    Show::Distance => vec![(whole, plain)],
                    Show::Inside => vec![
                        (doubtful(&whole, -1.0), plain),
                        (doubtful(&whole, 1.0), t.solid_doubt),
                    ],
                };
                for (p, ink) in pieces.into_iter().filter(|(p, _)| p.len() > 2) {
                    let ink = ink.linear();
                    let first = s.positions.len() as u32;
                    for c in &p {
                        s.positions.push(place(c.at));
                        s.normals.push(normal);
                        s.colors.push(match plane.show {
                            Show::Inside => ink,
                            Show::Distance => shade(c.d),
                        });
                        s.values.push([0.0; 4]);
                    }
                    for k in 1..p.len() as u32 - 1 {
                        s.indices.extend([first, first + k, first + k + 1]);
                        s.tri_cell.push(NO_CELL);
                        s.tri_face.push(NO_CELL);
                    }
                }
            }
            contour(&cell, 0.0, &mut wall);
            if plane.show == Show::Distance && f.step > 0.0 {
                let (a, b) = cell
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(a, b), c| (a.min(c.d), b.max(c.d)));
                let (a, b) = (a.max(-f.range), b.min(f.range));
                let first = (a / f.step).ceil() as i64;
                let last = (b / f.step).floor() as i64;
                for k in (first..=last).filter(|&k| k != 0) {
                    contour(&cell, k as f64 * f.step, &mut lines);
                }
            }
        }
    }
    let ink = t.line.linear();
    for l in &wall {
        s.thick_positions.extend(l.map(place));
        s.thick_colors.extend([ink; 2]);
    }
    for l in &lines {
        s.stream_positions.extend(l.map(place));
        s.stream_colors.extend([ink; 2]);
    }
}

impl Session {
    /// The search tree of `mesh`, whose triangles have the mark `mark`.
    fn solid_body(&self, mesh: &Mesh, mark: u64) -> Result<Arc<mesh_query::Surface>, MeshError> {
        let lock = || {
            let slot = &self.solid_slot.0;
            slot.lock().unwrap_or_else(PoisonError::into_inner)
        };
        if let Some((k, body)) = &*lock()
            && *k == mark
        {
            return Ok(body.clone());
        }
        let b = &mesh.boundary;
        let mut triangles = Vec::with_capacity(b.len());
        for f in 0..b.len() {
            let &[a, c, d] = b.get(f) else {
                return Err(err("the slice of solid and distance needs triangles"));
            };
            triangles.push([a, c, d]);
        }
        let body = Arc::new(mesh_query::Surface::indexed(
            mesh.points.clone(),
            triangles,
            par::threads(),
        ));
        *lock() = Some((mark, body.clone()));
        Ok(body)
    }

    /// Show the plane `show` across `axis` at the coordinate `at` (the
    /// middle of the model when left out).
    pub fn solid_set(
        &mut self,
        axis: usize,
        at: Option<f64>,
        show: Show,
    ) -> Result<Arc<SolidDraw>, MeshError> {
        let mesh = self.surface_model()?.clone();
        let b = mesh.bounds();
        let axis = axis.min(2);
        let at = at.unwrap_or(0.5 * (b.min[axis] + b.max[axis]));
        if !at.is_finite() {
            return Err(err("the place of the slice is not a number"));
        }
        let draw = self.solid_draw(&mesh, SolidPlane { axis, at, show })?;
        self.display.solid = Some(draw.clone());
        self.redraw();
        Ok(draw)
    }

    /// Take the plane away. True when there was one.
    pub fn solid_clear(&mut self) -> bool {
        let was = self.display.solid.take().is_some();
        if was {
            self.redraw();
        }
        was
    }

    fn solid_draw(&self, mesh: &Mesh, plane: SolidPlane) -> Result<Arc<SolidDraw>, MeshError> {
        let surface = crate::heal::surface_mark(mesh);
        if let Some(d) = &self.display.solid
            && d.surface == surface
            && d.plane.axis == plane.axis
            && d.plane.at == plane.at
        {
            return Ok(Arc::new(SolidDraw {
                plane,
                ..(**d).clone()
            }));
        }
        let body = self.solid_body(mesh, surface)?;
        let (grid, figures) = make(mesh, &body, plane);
        Ok(Arc::new(SolidDraw {
            plane,
            figures,
            surface,
            grid: Arc::new(grid),
        }))
    }

    /// Make the plane again when the surface is another one than it was
    /// made for (a repair, its undo); none on a model it cannot show.
    pub(crate) fn solid_follow(&mut self) {
        let Some(draw) = self.display.solid.clone() else {
            return;
        };
        let mesh = self.surface_model().ok().cloned();
        self.display.solid = mesh.and_then(|m| self.solid_draw(&m, draw.plane).ok());
    }
}

#[cfg(test)]
mod tests {
    use mesh_features::fixtures;

    use super::*;

    fn open(name: &str) -> Session {
        let (_, (p, t)) = (fixtures::all().into_iter())
            .find(|(n, _)| *n == name)
            .unwrap();
        let path = std::env::temp_dir().join(format!("solid-{name}-{}.stl", std::process::id()));
        std::fs::write(&path, fixtures::ascii_stl("body", &p, &t)).unwrap();
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open(&path).unwrap();
        std::fs::remove_file(&path).ok();
        s
    }

    fn area_of(s: &Session) -> f64 {
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        (b.max[0] - b.min[0]) * (b.max[1] - b.min[1])
    }

    /// Invariant: a cavity wound like the outside counts as solid and is
    /// drawn as doubtful, as FoehnCraft takes it (winding number 2); after
    /// the safe repairs the slice, made again by itself, has the cavity
    /// open and nothing doubtful; the undo brings the first picture back.
    /// Breaks if the slice keeps the old surface or judges a cavity by
    /// another rule than the shared crate.
    #[test]
    fn a_wrong_cavity_is_doubtful_until_it_is_repaired() {
        let mut s = open("box-with-wrong-cavity");
        let whole = area_of(&s);
        let d = s.solid_set(2, None, Show::Inside).unwrap();
        assert!((d.figures.solid_area / whole - 1.0).abs() < 1e-3);
        assert!(d.figures.doubtful > 0.01, "{:?}", d.figures);
        s.heal_repair(&crate::heal::Repairs::Safe).unwrap();
        let after = s.display.solid.as_ref().unwrap().figures;
        assert_eq!(after.doubtful, 0.0);
        assert!(after.solid_area < 0.99 * whole, "{after:?}");
        let e = s.patch_editor().unwrap();
        let table = e.table.clone();
        e.undo().unwrap();
        s.show_patches(&table);
        let back = s.display.solid.as_ref().unwrap().figures;
        assert_eq!(back, d.figures);
    }

    /// Invariant: the slice's faces cover its whole rectangle once, solid
    /// and open together, whatever it shows, and the model around it is
    /// see-through while it shows and as before without it. Breaks if a
    /// cell cut by the wall loses a piece or draws one twice.
    #[test]
    fn the_pieces_cover_the_plane() {
        let mut s = open("box-with-wrong-cavity");
        let look = s.display.geometry_look();
        let faces = s.mesh.as_ref().unwrap().surface.indices.len();
        for show in [Show::Inside, Show::Distance] {
            let d = s.solid_set(0, None, show).unwrap();
            let g = &d.grid;
            let whole = g.side * g.side * (g.n[0] * g.n[1]) as f64;
            let m = &s.mesh.as_ref().unwrap().surface;
            let mut sum = 0.0;
            for t in m.indices[faces..].chunks(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|k| glam::Vec3::from(m.positions[t[k] as usize]).as_dvec3());
                sum += 0.5 * (b - a).cross(c - a).length();
            }
            assert!((sum / whole - 1.0).abs() < 1e-4, "{sum} {whole}");
            assert!(s.display.see_through());
        }
        assert!(s.solid_clear());
        assert_eq!(s.display.geometry_look(), look);
        assert_eq!(s.mesh.as_ref().unwrap().surface.indices.len(), faces);
    }

    /// Invariant: contour steps are 1, 2 or 5 times a power of ten and
    /// never above what was asked. Breaks if the rounding turns upward.
    #[test]
    fn steps_are_round() {
        for (x, want) in [(0.7, 0.5), (1.0, 1.0), (3.9e-3, 2e-3), (99.0, 50.0)] {
            assert!((round_step(x) / want - 1.0).abs() < 1e-9, "{x}");
        }
    }
}
