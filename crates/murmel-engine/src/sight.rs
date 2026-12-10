//! The schlieren and shadowgraph image along the line of sight through a
//! 3-D result (stage 2 of the maintainer's cards of 2026-12-09: card 6,
//! "a GPU ray march through a 3D grid while the view moves; the exact
//! image, walked cell by cell on all threads, once it rests and in
//! exports"; card 7, "parallel light along the view direction, as in a
//! Z-type schlieren system; the view goes orthographic while it is on").
//!
//! Parallel light crosses the flow along L. A ray through the image
//! point (a, b) is bent by ε = ∫ ∇⊥n dl, the part of n's gradient
//! across the light summed along the ray, and a shadowgraph shows
//! ∫ ∇⊥²n dl (straight rays: G. S. Settles, "Schlieren and Shadowgraph
//! Techniques", Springer 2001, ch. 2 and 6; L. A. Yates, "Images
//! constructed from computed flowfields", AIAA J. 31, 1993). The looks
//! of [`crate::schlieren`] then show ε as they show ∇⊥n on a plane.
//!
//! **The exact image.** In each cell c the image takes
//! w = (∇n·u, ∇n·v, ∇⊥²n) as linear: w_c at the centroid x_c (n's
//! least-squares gradient g_c and Hessian H_c, as the planes use, and
//! ∇⊥²n = tr H_c − Lᵀ H_c L) and its gradient there (H_c u, H_c v and
//! the least-squares gradient of ∇⊥²n). Along a ray x(t) = o + t L its
//! antiderivative in cell c is
//!
//!   F_c(t) = ∫_{t_c}^{t} w_c(x(s)) ds,
//!
//! and the cell adds F_c(exit) − F_c(entry). Summed over the cells, each
//! face the ray crosses takes the difference of its two cells at its own
//! depth t_f, where the ray leaves the one and enters the other:
//!
//!   Σ_c ∫ w_c dl = Σ_f sign(n_f·L) (F_owner(t_f) − F_neighbour(t_f)),
//!
//! over the faces the ray crosses, with w = 0 outside the mesh. This is
//! the sum a walk of each ray from cell to cell through their faces
//! makes (G. Marmitt and P. Slusallek, "Fast ray traversal of
//! tetrahedral and hexahedral meshes for direct volume rendering",
//! EuroVis 2006), made instead by drawing each face once into the image,
//! as a fan of triangles, with its depth at each pixel. A pixel's centre
//! on an edge or a vertex that triangles share counts for exactly one of
//! them: the point is moved by an infinitely small (ε, ε²), as in
//! H. Edelsbrunner and E. P. Mücke, "Simulation of simplicity", ACM TOG
//! 9 (1990), which is the top-left rule of rasterisation, and each edge
//! is evaluated from its lower node first, so its two triangles see the
//! same number. A ray never slips between two cells or counts one twice,
//! where a walk has to decide at every edge it grazes. The rows of the
//! image are drawn in bands on all threads.
//!
//! **Bodies.** A ray that crosses a wall between where it first enters
//! and last leaves the mesh passes a solid body in the flow: it is
//! blocked, as a model's shadow is in a photograph. The walls the light
//! enters and leaves by are windows.
//!
//! **Exposure.** The scales g_ref and s_ref of the looks are the 99th
//! percentile of |ε| and |∫ ∇⊥²n dl| over the image of the whole flow
//! seen from the same direction ([`FIT_PIXELS`] on its longer side), so
//! zooming and panning keep the picture's brightness, as a schlieren
//! system's knife edge keeps its setting.
//!
//! **The preview.** While the view moves the GPU marches each pixel's
//! ray through a regular grid of the cells' gradients and Hessians
//! ([`SightGrid`], on the grid of the slice preview,
//! [`crate::slice_preview`]); the exact image takes its place once the
//! view rests for [`REST`].

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

use murmel_mesh::field::Location;
use murmel_mesh::{Bounds, Mesh, NO_CELL, PatchRole};
use serde::Serialize;

use crate::camera::{Camera, Projection};
use crate::derive::Refusal;
use crate::field::FieldSet;
use crate::schlieren::{self, Frame, Image, Look, Source};
use crate::session::Session;
use crate::slice_preview::{Voxels, f16_bits};

/// The longer side, in pixels, of the image of the whole flow the
/// exposure is taken from.
pub const FIT_PIXELS: u32 = 320;
/// How long the view rests before the window makes the exact image.
pub const REST: Duration = Duration::from_millis(120);
/// Rows of pixels drawn together on one thread.
const BAND: usize = 8;
/// An inner face whose two cells differ by less than this part of the
/// largest cell value adds nothing (a calm free stream).
const CALM: f64 = 1e-12;

/// A view along parallel light: the light's direction, the image's right
/// and up, the world point at the image's centre, the half width and
/// half height of what it shows, and its size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Ortho {
    pub light: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub centre: [f64; 3],
    pub half: [f64; 2],
    pub size: [u32; 2],
}

impl Ortho {
    /// What `camera` sees, orthographic, in a viewport of `size` pixels.
    pub fn of_camera(camera: &Camera, size: [u32; 2]) -> Ortho {
        let size = size.map(|x| x.max(1));
        let (r, u) = camera.basis();
        let hh = camera.half_height().max(1e-300);
        let aspect = f64::from(size[0]) / f64::from(size[1]);
        Ortho {
            light: (-camera.to_eye()).into(),
            right: r.into(),
            up: u.into(),
            centre: camera.target,
            half: [hh * aspect, hh],
            size,
        }
    }

    /// The whole of box `b` seen along `light` with up `up`, `longest`
    /// pixels on the image's longer side, its pixels square.
    pub fn fit(b: &Bounds, light: [f64; 3], up: [f64; 3], longest: u32) -> Ortho {
        let f = Frame::new(light, up);
        let c = b.center();
        let (mut hu, mut hv) = (0.0_f64, 0.0_f64);
        for k in 0..8 {
            let p = [0, 1, 2].map(|i| if k >> i & 1 == 0 { b.min[i] } else { b.max[i] });
            let d = sub(p, c);
            if d.iter().all(|x| x.is_finite()) {
                hu = hu.max(dot(d, f.u).abs());
                hv = hv.max(dot(d, f.v).abs());
            }
        }
        let big = hu.max(hv).max(1e-300);
        let (hu, hv) = ((1.02 * hu).max(1e-3 * big), (1.02 * hv).max(1e-3 * big));
        let longest = f64::from(longest.max(1));
        // World units per pixel.
        let px = 2.0 * hu.max(hv) / longest;
        let size = [
            (2.0 * hu / px).ceil().clamp(1.0, longest),
            (2.0 * hv / px).ceil().clamp(1.0, longest),
        ];
        Ortho {
            light: f.light,
            right: f.u,
            up: f.v,
            centre: c,
            half: [0.5 * size[0] * px, 0.5 * size[1] * px],
            size: size.map(|s| s as u32),
        }
    }

    /// The light and the image's right and up, made orthonormal.
    fn frame(&self) -> Frame {
        Frame::new(self.light, self.up)
    }
}

/// What the line-of-sight image of one result is made of: n − 1's
/// gradient and Hessian in each cell, made once per result, its source
/// and its light.
pub struct Prepared {
    /// Names these values (images and grids are made for one).
    pub id: u64,
    pub source: Source,
    /// The content of n − 1 it was made from: the same values make the
    /// same image.
    key: u64,
    /// By cell: the gradient of n − 1 (1/m), and its Hessian, symmetric,
    /// as xx, yy, zz, xy, xz, yz (1/m²); zero where n has no value.
    g: Vec<[f64; 3]>,
    h: Vec<[f64; 6]>,
}

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prepared")
            .field("id", &self.id)
            .field("source", &self.source)
            .field("cells", &self.g.len())
            .finish_non_exhaustive()
    }
}

fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Why `mesh` has no line of sight: it has no volume cells.
pub fn volume(mesh: &Mesh) -> Result<(), Refusal> {
    if mesh.cell_count() == 0 || mesh.face_owner.is_empty() {
        return Err(Refusal::Sight(
            "the line-of-sight image needs the volume cells; this mesh is a surface".into(),
        ));
    }
    Ok(())
}

/// n − 1 for `image` on `mesh`: what it is made from, where it is, its
/// values (and on the boundary faces), and their content key.
type Values = (Source, Location, Vec<f64>, Option<Vec<f64>>, u64);

fn values(mesh: &Mesh, set: &FieldSet, image: &Image) -> Result<Values, Refusal> {
    let src = schlieren::source(set, image)?;
    let (location, n, boundary) = schlieren::index(mesh, set, &src)?;
    let mut key = Fnv::default();
    key.put(match location {
        Location::Cell => 1,
        Location::Point => 2,
        Location::Boundary => 3,
    });
    key.put(n.len() as u64);
    for x in &n {
        key.put(x.to_bits());
    }
    if let Some(b) = &boundary {
        key.put(b.len() as u64);
        for x in b {
            key.put(x.to_bits());
        }
    }
    Ok((src, location, n, boundary, key.0))
}

/// FNV-1a, 64 bits, a word at a time.
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn put(&mut self, x: u64) {
        self.0 ^= x;
        self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

/// The gradients and Hessians of n − 1 for `image` on `mesh`.
pub fn prepare(mesh: &Mesh, set: &FieldSet, image: &Image) -> Result<Prepared, Refusal> {
    volume(mesh)?;
    let (source, location, n, boundary, key) = values(mesh, set, image)?;
    Ok(prepared_of(
        mesh,
        set,
        source,
        location,
        &n,
        boundary.as_deref(),
        key,
    ))
}

fn prepared_of(
    mesh: &Mesh,
    set: &FieldSet,
    source: Source,
    location: Location,
    n: &[f64],
    boundary: Option<&[f64]>,
    key: u64,
) -> Prepared {
    let _phase = murmel_mesh::profile::span("sight.prepare");
    let g = schlieren::gradient(mesh, set, location, n, boundary);
    let h = schlieren::hessian(mesh, set, &g);
    let ok = |x: &[f64]| x.iter().all(|v| v.is_finite());
    let h = h
        .iter()
        .map(|m| {
            let s = [
                m[0][0],
                m[1][1],
                m[2][2],
                0.5 * (m[0][1] + m[1][0]),
                0.5 * (m[0][2] + m[2][0]),
                0.5 * (m[1][2] + m[2][1]),
            ];
            if ok(&s) { s } else { [0.0; 6] }
        })
        .collect();
    let g = g
        .into_iter()
        .map(|x| if ok(&x) { x } else { [0.0; 3] })
        .collect();
    Prepared {
        id: next_id(),
        source,
        key,
        g,
        h,
    }
}

/// The raw line-of-sight image: by pixel, rows from the top, ε along the
/// image's right and up (radians), ∫ ∇⊥²n dl (1/m), and 1 where the ray
/// crosses the flow, 0 where it misses the mesh, −1 where a body blocks
/// it.
#[derive(Clone, PartialEq)]
pub struct Raw {
    /// Names this image (a renderer uploads each once).
    pub id: u64,
    pub size: [u32; 2],
    pub texels: Vec<[f32; 4]>,
}

impl std::fmt::Debug for Raw {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Raw")
            .field("id", &self.id)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// What a band's pixel has gathered: the sums of w, the length inside
/// the mesh, and the boundary crossings (the first and last, whether
/// they are walls, and how many walls).
#[derive(Clone, Copy)]
struct Acc {
    e: [f64; 3],
    len: f64,
    first: f64,
    last: f64,
    walls: u32,
    first_wall: bool,
    last_wall: bool,
}

const EMPTY: Acc = Acc {
    e: [0.0; 3],
    len: 0.0,
    first: f64::INFINITY,
    last: f64::NEG_INFINITY,
    walls: 0,
    first_wall: false,
    last_wall: false,
};

/// An edge of a triangle in the image, evaluated from its lower node, so
/// the two triangles that share it see the same number at a pixel.
#[derive(Clone, Copy)]
struct Edge {
    p: [f64; 2],
    d: [f64; 2],
    /// +1 when the triangle runs along it from its lower node, −1 back.
    s: f64,
    /// Whether a point on it is inside: it lies inside once moved by
    /// (ε, ε²).
    on: bool,
}

impl Edge {
    fn new(ia: u64, a: [f64; 3], ib: u64, b: [f64; 3]) -> Edge {
        let (p, q, s) = if ia < ib { (a, b, 1.0) } else { (b, a, -1.0) };
        let d = [q[0] - p[0], q[1] - p[1]];
        // The triangle's own direction along it.
        let (dx, dy) = (s * d[0], s * d[1]);
        Edge {
            p: [p[0], p[1]],
            d,
            s,
            on: dy < 0.0 || (dy == 0.0 && dx > 0.0),
        }
    }

    /// How far inside (x, y) is, when it is.
    #[inline]
    fn inside(&self, x: f64, y: f64) -> Option<f64> {
        let e = self.s * (self.d[0] * (y - self.p[1]) - self.d[1] * (x - self.p[0]));
        if e > 0.0 || (e == 0.0 && self.on) {
            Some(e)
        } else {
            None
        }
    }
}

/// One cell of a face, as a ray through the face sees it: the cell's
/// centroid in the image (pixel x and y, depth), w there, and w's
/// change per pixel right, per pixel down and per unit of depth (its
/// linear reconstruction, from the cell's gradient).
#[derive(Clone, Copy)]
struct Side {
    at: [f64; 3],
    w: [f64; 3],
    dx: [f64; 3],
    dy: [f64; 3],
    dt: [f64; 3],
}

impl Side {
    /// ∫ w along the ray through pixel (x, y), from the centroid's depth
    /// to depth `t`.
    #[inline]
    fn integral(&self, x: f64, y: f64, t: f64) -> [f64; 3] {
        let (a, b, s) = (x - self.at[0], y - self.at[1], t - self.at[2]);
        std::array::from_fn(|k| {
            (self.w[k] + a * self.dx[k] + b * self.dy[k] + 0.5 * s * self.dt[k]) * s
        })
    }
}

/// What a face adds: its owner's integral less its neighbour's, and on
/// the boundary whether it is a wall.
#[derive(Clone, Copy)]
struct Adds {
    owner: Side,
    neighbour: Option<Side>,
    boundary: Option<bool>,
}

/// A band of rows `r0..r1` of an image `w` pixels wide.
struct Band<'a> {
    r0: usize,
    r1: usize,
    w: usize,
    acc: &'a mut [Acc],
}

impl Band<'_> {
    /// Draw triangle `p` (pixel x, y and depth; nodes `id`) with what its
    /// face adds.
    #[inline]
    fn triangle(&mut self, id: [u64; 3], p: [[f64; 3]; 3], adds: &Adds) {
        let area =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if !(area.is_finite() && area != 0.0) {
            return;
        }
        // Turned so its inside is where the edges are positive; the sign
        // is whether the ray leaves the face's owner through it.
        let (sign, o) = if area > 0.0 {
            (1.0, [0, 1, 2])
        } else {
            (-1.0, [0, 2, 1])
        };
        let v = o.map(|k| p[k]);
        let ids = o.map(|k| id[k]);
        let area = area.abs();
        let (mut x0, mut x1, mut y0, mut y1) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        for q in &v {
            x0 = x0.min(q[0]);
            x1 = x1.max(q[0]);
            y0 = y0.min(q[1]);
            y1 = y1.max(q[1]);
        }
        // The pixels whose centres lie in its box, within the band.
        let j0 = (y0 - 0.5).ceil().max(self.r0 as f64);
        let j1 = (y1 - 0.5).floor().min((self.r1 - 1) as f64);
        let i0 = (x0 - 0.5).ceil().max(0.0);
        let i1 = (x1 - 0.5).floor().min((self.w - 1) as f64);
        if !(j0 <= j1 && i0 <= i1) {
            return;
        }
        let edges = [0, 1, 2].map(|k| Edge::new(ids[k], v[k], ids[(k + 1) % 3], v[(k + 1) % 3]));
        let t = [v[0][2] / area, v[1][2] / area, v[2][2] / area];
        let w = self.w;
        for j in j0 as usize..=j1 as usize {
            let y = j as f64 + 0.5;
            let row = (j - self.r0) * w;
            for i in i0 as usize..=i1 as usize {
                let x = i as f64 + 0.5;
                let Some(e0) = edges[0].inside(x, y) else {
                    continue;
                };
                let Some(e1) = edges[1].inside(x, y) else {
                    continue;
                };
                let Some(e2) = edges[2].inside(x, y) else {
                    continue;
                };
                // Edge k is across from node k + 2.
                let depth = e1 * t[0] + e2 * t[1] + e0 * t[2];
                let mut f = adds.owner.integral(x, y, depth);
                if let Some(n) = &adds.neighbour {
                    let g = n.integral(x, y, depth);
                    f = [f[0] - g[0], f[1] - g[1], f[2] - g[2]];
                }
                let a = &mut self.acc[row + i];
                a.e[0] += sign * f[0];
                a.e[1] += sign * f[1];
                a.e[2] += sign * f[2];
                if let Some(wall) = adds.boundary {
                    a.len += sign * depth;
                    if depth < a.first {
                        a.first = depth;
                        a.first_wall = wall;
                    }
                    if depth > a.last {
                        a.last = depth;
                        a.last_wall = wall;
                    }
                    a.walls += u32::from(wall);
                }
            }
        }
    }
}

/// Whether distinct face `f` of `mesh` is a wall on the boundary.
fn is_wall(mesh: &Mesh, f: usize) -> bool {
    mesh.face_boundary
        .get(f)
        .filter(|&&b| b != NO_CELL)
        .and_then(|&b| mesh.boundary_patch.get(b as usize))
        .and_then(|&p| mesh.patches.get(p as usize))
        .is_some_and(|p| p.role == PatchRole::Wall)
}

/// The exact line-of-sight image of `p` on `mesh` (with the cells of
/// `set`) in view `o`; `None` when `cancel` is set before it is done.
///
/// Each cell's w = (g·u, g·v, ∇⊥²n) is taken as linear in the cell
/// (its value at the centroid and its gradient: H u, H v and the
/// least-squares gradient of ∇⊥²n), so the image is smooth across the
/// cells as the planes' images are; a ray adds the integral of that
/// over its chord in each cell, found from the faces alone: with F_c(t)
/// = ∫ w_c along the ray to depth t, a cell adds F_c(exit) − F_c(entry),
/// and each face, where the ray leaves one cell for the next, adds
/// F_owner(t) − F_neighbour(t) with the sign of its facing.
pub fn raw(
    mesh: &Mesh,
    set: &FieldSet,
    p: &Prepared,
    o: &Ortho,
    cancel: &AtomicBool,
) -> Option<Raw> {
    let _phase = murmel_mesh::profile::span("sight.image");
    let (w, h) = (o.size[0].max(1) as usize, o.size[1].max(1) as usize);
    let f = o.frame();
    let (l, u, v) = (f.light, f.u, f.v);
    let cells = mesh.cell_count().min(p.g.len()).min(p.h.len());
    // What each cell adds per unit of chord.
    let cw: Vec<[f64; 3]> = murmel_mesh::par::collect(cells, 1 << 14, |r| {
        r.map(|c| {
            let (g, m) = (p.g[c], p.h[c]);
            let lhl = l[0] * l[0] * m[0]
                + l[1] * l[1] * m[1]
                + l[2] * l[2] * m[2]
                + 2.0 * (l[0] * l[1] * m[3] + l[0] * l[2] * m[4] + l[1] * l[2] * m[5]);
            let x = [dot(g, u), dot(g, v), m[0] + m[1] + m[2] - lhl];
            if x.iter().all(|x| x.is_finite()) {
                x
            } else {
                [0.0; 3]
            }
        })
        .collect()
    });
    // The gradient of ∇⊥²n, which depends on the light, fitted as the
    // engine fits every cell gradient.
    let lap: Vec<f64> = cw.iter().map(|x| x[2]).collect();
    let lap_g = set
        .cell_gradients_many(mesh, &[&lap])
        .pop()
        .unwrap_or_default();
    drop(lap);
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    let centres = set.centroids(mesh);
    // Each node in the image: pixel x and y (down), and depth.
    let (sx, sy) = (w as f64 / (2.0 * o.half[0]), h as f64 / (2.0 * o.half[1]));
    let to_image = |q: [f64; 3]| {
        let d = sub(q, o.centre);
        [
            (dot(d, u) + o.half[0]) * sx,
            (o.half[1] - dot(d, v)) * sy,
            dot(d, l),
        ]
    };
    // Cell c as its faces' rays see it.
    let side = |c: usize| -> Side {
        let m = p.h[c];
        let hx = |a: [f64; 3]| {
            [
                m[0] * a[0] + m[3] * a[1] + m[4] * a[2],
                m[3] * a[0] + m[1] * a[1] + m[5] * a[2],
                m[4] * a[0] + m[5] * a[1] + m[2] * a[2],
            ]
        };
        let zero = [0.0; 3];
        let grads = [hx(u), hx(v), lap_g.get(c).copied().unwrap_or(zero)];
        let at = centres
            .get(c)
            .copied()
            .filter(|x| x.iter().all(|v| v.is_finite()));
        let (Some(x), true) = (at, grads.iter().flatten().all(|v| v.is_finite())) else {
            return Side {
                at: centres.get(c).map_or(zero, |&x| to_image(x)),
                w: cw[c],
                dx: zero,
                dy: zero,
                dt: zero,
            };
        };
        Side {
            at: to_image(x),
            w: cw[c],
            dx: grads.map(|g| dot(g, u) / sx),
            dy: grads.map(|g| -dot(g, v) / sy),
            dt: grads.map(|g| dot(g, l)),
        }
    };
    // A cell with no w and no gradient adds nothing to any ray.
    let biggest = cw
        .iter()
        .flat_map(|x| x.iter())
        .chain(lap_g.iter().flatten())
        .fold(0.0_f64, |a, b| a.max(b.abs()));
    let calm_of = |c: usize| {
        let t = CALM * biggest;
        let m = p.h[c];
        cw[c].iter().all(|x| x.abs() <= t)
            && m.iter().all(|x| x.abs() <= t)
            && lap_g.get(c).is_none_or(|g| g.iter().all(|x| x.abs() <= t))
    };
    let px: Vec<[f64; 3]> = murmel_mesh::par::collect(mesh.points.len(), 1 << 15, |r| {
        r.map(|i| to_image(mesh.points[i])).collect()
    });
    // The faces that add something, and the bands of rows they reach.
    let faces = mesh.distinct.len().min(mesh.face_owner.len());
    let bands = h.div_ceil(BAND);
    const SKIP: (u32, u32) = (u32::MAX, 0);
    let reach: Vec<(u32, u32)> = murmel_mesh::par::collect(faces, 1 << 14, |r| {
        r.map(|fc| {
            let owner = mesh.face_owner[fc] as usize;
            if owner >= cells {
                return SKIP;
            }
            let nb = mesh.face_neighbour.get(fc).copied().unwrap_or(NO_CELL);
            if nb != NO_CELL && (nb as usize) < cells && calm_of(owner) && calm_of(nb as usize) {
                return SKIP;
            }
            let ns = mesh.distinct.get(fc);
            if ns.len() < 3 {
                return SKIP;
            }
            let (mut x0, mut x1, mut y0, mut y1) = (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            );
            for &n in ns {
                let q = px[n as usize];
                x0 = x0.min(q[0]);
                x1 = x1.max(q[0]);
                y0 = y0.min(q[1]);
                y1 = y1.max(q[1]);
            }
            let j0 = (y0 - 0.5).ceil().max(0.0);
            let j1 = (y1 - 0.5).floor().min((h - 1) as f64);
            let i0 = (x0 - 0.5).ceil().max(0.0);
            let i1 = (x1 - 0.5).floor().min((w - 1) as f64);
            if !(j0 <= j1 && i0 <= i1) {
                return SKIP;
            }
            ((j0 as usize / BAND) as u32, (j1 as usize / BAND) as u32)
        })
        .collect()
    });
    // The faces of each band, as offsets into one list.
    let mut start = vec![0usize; bands + 1];
    for &(b0, b1) in &reach {
        if b0 != u32::MAX {
            for b in b0..=b1 {
                start[b as usize + 1] += 1;
            }
        }
    }
    for b in 0..bands {
        start[b + 1] += start[b];
    }
    let mut list = vec![0u32; start[bands]];
    let mut at = start.clone();
    for (fc, &(b0, b1)) in reach.iter().enumerate() {
        if b0 != u32::MAX {
            for b in b0..=b1 {
                list[at[b as usize]] = fc as u32;
                at[b as usize] += 1;
            }
        }
    }
    drop(reach);
    let np = mesh.points.len() as u64;
    let next = AtomicUsize::new(0);
    let parts = murmel_mesh::par::map(murmel_mesh::par::threads(), 1, |_| {
        let mut out: Vec<(usize, Vec<[f32; 4]>)> = Vec::new();
        let mut acc = vec![EMPTY; BAND * w];
        loop {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let b = next.fetch_add(1, Ordering::Relaxed);
            if b >= bands {
                break;
            }
            let (r0, r1) = (b * BAND, ((b + 1) * BAND).min(h));
            let acc = &mut acc[..(r1 - r0) * w];
            acc.fill(EMPTY);
            let mut band = Band { r0, r1, w, acc };
            for &fc in &list[start[b]..start[b + 1]] {
                let fc = fc as usize;
                let owner = mesh.face_owner[fc] as usize;
                let nb = mesh.face_neighbour.get(fc).copied().unwrap_or(NO_CELL);
                let inner = nb != NO_CELL && (nb as usize) < cells;
                let adds = Adds {
                    owner: side(owner),
                    neighbour: inner.then(|| side(nb as usize)),
                    boundary: (!inner).then(|| is_wall(mesh, fc)),
                };
                let ns = mesh.distinct.get(fc);
                if ns.len() == 3 {
                    let id = [0, 1, 2].map(|k| u64::from(ns[k]));
                    band.triangle(id, id.map(|n| px[n as usize]), &adds);
                    continue;
                }
                // A fan about the face's centre (its own node).
                let k = ns.len() as f64;
                let mut c = [0.0; 3];
                for &n in ns {
                    let q = px[n as usize];
                    c = [c[0] + q[0], c[1] + q[1], c[2] + q[2]];
                }
                let c = c.map(|x| x / k);
                let cid = np + fc as u64;
                for i in 0..ns.len() {
                    let (a, b) = (ns[i], ns[(i + 1) % ns.len()]);
                    band.triangle(
                        [cid, u64::from(a), u64::from(b)],
                        [c, px[a as usize], px[b as usize]],
                        &adds,
                    );
                }
            }
            let texels = band
                .acc
                .iter()
                .map(|a| {
                    if !(a.len > 0.0 && a.first.is_finite()) {
                        return [0.0; 4];
                    }
                    let ends = u32::from(a.first_wall) + u32::from(a.last_wall);
                    let mask = if a.walls > ends { -1.0 } else { 1.0 };
                    [a.e[0] as f32, a.e[1] as f32, a.e[2] as f32, mask]
                })
                .collect();
            out.push((b, texels));
        }
        out
    });
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    let mut texels = vec![[0.0_f32; 4]; w * h];
    for (b, part) in parts.into_iter().flatten() {
        let from = b * BAND * w;
        texels[from..from + part.len()].copy_from_slice(&part);
    }
    Some(Raw {
        id: next_id(),
        size: [w as u32, h as u32],
        texels,
    })
}

/// The scales an image is drawn to: g_ref for |ε| and s_ref for
/// |∫ ∇⊥²n dl|.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Refs {
    pub deflection: f64,
    pub laplacian: f64,
}

/// The scales of image `r`: the 99th percentile of its flow's pixels
/// ([`schlieren::reference`]).
pub fn refs_of(r: &Raw) -> Refs {
    let flow = || r.texels.iter().filter(|t| t[3] > 0.5);
    let e: Vec<f64> = flow()
        .map(|t| f64::from(t[0]).hypot(f64::from(t[1])))
        .collect();
    let s: Vec<f64> = flow().map(|t| f64::from(t[2]).abs()).collect();
    Refs {
        deflection: schlieren::reference(&e),
        laplacian: schlieren::reference(&s),
    }
}

/// The scales of the image of the whole flow seen along `light`.
pub fn refs(mesh: &Mesh, set: &FieldSet, p: &Prepared, light: [f64; 3], up: [f64; 3]) -> Refs {
    let o = Ortho::fit(&mesh.bounds(), light, up, FIT_PIXELS);
    match raw(mesh, set, p, &o, &AtomicBool::new(false)) {
        Some(r) => refs_of(&r),
        None => Refs {
            deflection: 1.0,
            laplacian: 1.0,
        },
    }
}

/// How a raw image is shown: the image's look, sensitivity and knife
/// edge angle, and its scales.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Shade {
    pub look: Look,
    pub sensitivity: f64,
    pub angle: f64,
    pub refs: Refs,
}

/// A pixel of the image as shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pixel {
    /// The ray misses the mesh: the view's background.
    Outside,
    /// A body blocks the ray: its shadow.
    Body,
    /// sRGB, 0 to 1.
    Colour([f64; 3]),
}

impl Shade {
    /// Texel `t` of a raw image as shown (the renderer's shader does the
    /// same on the GPU).
    pub fn pixel(&self, t: [f32; 4]) -> Pixel {
        if t[3] < -0.5 {
            return Pixel::Body;
        }
        if t[3] < 0.5 {
            return Pixel::Outside;
        }
        let (a, b, s) = (f64::from(t[0]), f64::from(t[1]), f64::from(t[2]));
        let k = self.sensitivity;
        let (er, sr) = (self.refs.deflection, self.refs.laplacian);
        let grey = |x: f64| Pixel::Colour([x.clamp(0.0, 1.0); 3]);
        match self.look {
            Look::Exponential => grey((-k * a.hypot(b) / er).exp()),
            Look::KnifeEdge => {
                let (sn, cs) = self.angle.to_radians().sin_cos();
                grey(0.5 + 0.5 * (k * (a * cs + b * sn) / er).tanh())
            }
            Look::Colour => {
                let m = a.hypot(b);
                let bright = 1.0 - (-k * m / er).exp();
                let (x, y) = if m > 0.0 {
                    (a / m * bright, b / m * bright)
                } else {
                    (0.0, 0.0)
                };
                Pixel::Colour(schlieren::hue_srgb(x, y))
            }
            Look::Shadowgraph => grey(0.5 - 0.5 * (k * s / sr).tanh()),
        }
    }
}

/// The preview's grid: by grid cell (x fastest), as half floats, n − 1's
/// gradient over `g_scale` and 1 in the flow (0 outside the cells'
/// boxes); its Hessian's xx, yy, zz and xy over `h_scale`; its xz and yz,
/// 1 next to a wall, and 0.
#[derive(Clone, PartialEq)]
pub struct SightGrid {
    /// Names this grid (a renderer uploads each once).
    pub id: u64,
    pub dims: [u32; 3],
    /// Where grid cell (0, 0, 0) starts and the size of a grid cell,
    /// relative to `origin`.
    pub lo: [f32; 3],
    pub side: [f32; 3],
    pub texels: [Vec<[u16; 4]>; 3],
    pub g_scale: f64,
    pub h_scale: f64,
    pub origin: [f64; 3],
    /// The prepared values it was made from.
    prepared: u64,
}

impl std::fmt::Debug for SightGrid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SightGrid")
            .field("id", &self.id)
            .field("dims", &self.dims)
            .finish_non_exhaustive()
    }
}

/// The preview grid of `p` on `voxels` of `mesh`, relative to `origin`.
pub(crate) fn grid(voxels: &Voxels, p: &Prepared, mesh: &Mesh, origin: [f64; 3]) -> SightGrid {
    let _phase = murmel_mesh::profile::span("sight.grid");
    let big = |xs: &mut dyn Iterator<Item = f64>| {
        let m = xs
            .filter(|x| x.is_finite())
            .fold(0.0_f64, |a, b| a.max(b.abs()));
        if m > 0.0 { m } else { 1.0 }
    };
    let gs = big(&mut p.g.iter().flat_map(|x| x.iter().copied()));
    let hs = big(&mut p.h.iter().flat_map(|x| x.iter().copied()));
    let d = voxels.dims;
    let n = voxels.cell.len();
    // The grid cells next to a wall: those whose centre lies in a wall
    // face's box, grown by half a grid cell.
    let mut wall = vec![false; n];
    for (b, nodes) in mesh.boundary.iter().enumerate() {
        let wall_face = mesh
            .boundary_patch
            .get(b)
            .and_then(|&k| mesh.patches.get(k as usize))
            .is_some_and(|pt| pt.role == PatchRole::Wall);
        if !wall_face {
            continue;
        }
        let (mut a, mut z) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for &i in nodes {
            if let Some(q) = mesh.points.get(i as usize) {
                for k in 0..3 {
                    a[k] = a[k].min(q[k]);
                    z[k] = z[k].max(q[k]);
                }
            }
        }
        if !(0..3).all(|k| a[k] <= z[k]) {
            continue;
        }
        let span = |k: usize| {
            let s = voxels.side[k];
            let from = ((a[k] - voxels.lo[k]) / s - 1.0).ceil().max(0.0) as usize;
            let to = ((z[k] - voxels.lo[k]) / s).floor();
            if to < 0.0 {
                return 0..0;
            }
            from..(to as usize).min(d[k] - 1) + 1
        };
        for iz in span(2) {
            for iy in span(1) {
                let row = (iz * d[1] + iy) * d[0];
                for ix in span(0) {
                    wall[row + ix] = true;
                }
            }
        }
    }
    let one = f16_bits(1.0);
    let half = |x: f64, s: f64| f16_bits((x / s) as f32);
    let cells = p.g.len().min(p.h.len());
    let texel = |i: usize| -> [[u16; 4]; 3] {
        let c = voxels.cell[i];
        let w = if wall[i] { one } else { 0 };
        if c == NO_CELL || c as usize >= cells {
            return [[0; 4], [0; 4], [0, 0, w, 0]];
        }
        let (g, m) = (p.g[c as usize], p.h[c as usize]);
        [
            [half(g[0], gs), half(g[1], gs), half(g[2], gs), one],
            [
                half(m[0], hs),
                half(m[1], hs),
                half(m[2], hs),
                half(m[3], hs),
            ],
            [half(m[4], hs), half(m[5], hs), w, 0],
        ]
    };
    let all: Vec<[[u16; 4]; 3]> = murmel_mesh::par::collect(n, 1 << 14, |r| r.map(texel).collect());
    let texels = [0, 1, 2].map(|k| all.iter().map(|t| t[k]).collect());
    SightGrid {
        id: next_id(),
        dims: d.map(|x| x as u32),
        lo: [0, 1, 2].map(|k| (voxels.lo[k] - origin[k]) as f32),
        side: voxels.side.map(|s| s as f32),
        texels,
        g_scale: gs,
        h_scale: hs,
        origin,
        prepared: p.id,
    }
}

/// What the renderer draws of the line-of-sight image in one frame.
#[derive(Clone, Debug)]
pub struct SightDraw {
    pub ortho: Ortho,
    /// `None` until the first scales are known: nothing is drawn yet.
    pub shade: Option<Shade>,
    /// The exact image, when it was made for this very view.
    pub image: Option<Arc<Raw>>,
    /// The preview's grid, drawn while there is no exact image.
    pub grid: Option<Arc<SightGrid>>,
    /// The linear colour of a body's shadow.
    pub body: [f32; 3],
    /// Work is under way: the window draws again soon.
    pub pending: bool,
}

impl SightDraw {
    /// What a renderer is asked to draw, as a key that changes when the
    /// picture does.
    pub fn key(&self) -> String {
        format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}",
            self.ortho,
            self.shade,
            self.image.as_ref().map(|i| i.id),
            self.grid.as_ref().map(|g| g.id),
            self.body
        )
    }
}

/// Where the line-of-sight image's work is kept between frames and
/// threads: its prepared values, grid, scales and last exact image, and
/// the jobs making them. Clones share it.
#[derive(Clone, Default)]
pub struct SightSlot(Arc<Mutex<Slot>>);

impl std::fmt::Debug for SightSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SightSlot")
    }
}

/// The field set and source prepared values were last found to fit.
struct Fit {
    mesh: Weak<Mesh>,
    fields: Weak<FieldSet>,
    source: Option<String>,
}

impl Fit {
    fn holds(&self, mesh: &Arc<Mesh>, fields: &Arc<FieldSet>, source: &Option<String>) -> bool {
        std::ptr::eq(self.mesh.as_ptr(), Arc::as_ptr(mesh))
            && std::ptr::eq(self.fields.as_ptr(), Arc::as_ptr(fields))
            && self.source == *source
    }
}

/// An exact image being made, and the flag that stops it.
struct Job {
    prepared: u64,
    ortho: Ortho,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct Slot {
    prepared: Option<Arc<Prepared>>,
    fit: Option<Fit>,
    preparing: bool,
    /// Why the values of the field set last tried could not be prepared.
    problem: Option<Refusal>,
    grid: Option<Arc<SightGrid>>,
    gridding: bool,
    /// The scales by prepared values and light, the latest last.
    refs: Vec<(u64, [f64; 3], Refs)>,
    reffing: bool,
    image: Option<(u64, Ortho, Arc<Raw>)>,
    job: Option<Job>,
    /// The view of the last frame and since when it has not changed.
    still: Option<(Ortho, Instant)>,
}

impl Slot {
    fn refs_for(&self, prepared: u64, light: [f64; 3]) -> Option<Refs> {
        self.refs
            .iter()
            .rev()
            .find(|(p, l, _)| *p == prepared && *l == light)
            .map(|x| x.2)
    }

    fn keep_refs(&mut self, prepared: u64, light: [f64; 3], r: Refs) {
        self.refs
            .retain(|(p, l, _)| !(*p == prepared && *l == light));
        self.refs.push((prepared, light, r));
        if self.refs.len() > 64 {
            self.refs.remove(0);
        }
    }

    /// The scales to draw with now: this light's, else the latest of
    /// these values (while the view turns).
    fn refs_now(&self, prepared: u64, light: [f64; 3]) -> Option<Refs> {
        self.refs_for(prepared, light).or_else(|| {
            self.refs
                .iter()
                .rev()
                .find(|(p, _, _)| *p == prepared)
                .map(|x| x.2)
        })
    }
}

impl SightSlot {
    fn lock(&self) -> std::sync::MutexGuard<'_, Slot> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Forget everything (a new mesh).
    pub(crate) fn clear(&self) {
        let mut s = self.lock();
        if let Some(j) = &s.job {
            j.cancel.store(true, Ordering::Relaxed);
        }
        *s = Slot::default();
    }
}

/// Prepare `image`'s values on `mesh` from `fields` into `slot`: kept as
/// they are when n − 1 has not changed (another field was made).
fn prepare_into(slot: &SightSlot, mesh: &Arc<Mesh>, fields: &Arc<FieldSet>, image: &Image) {
    let fit = Fit {
        mesh: Arc::downgrade(mesh),
        fields: Arc::downgrade(fields),
        source: image.source.clone(),
    };
    let found = volume(mesh).and_then(|()| values(mesh, fields, image));
    let (source, location, n, boundary, key) = match found {
        Ok(v) => v,
        Err(e) => {
            let mut s = slot.lock();
            s.problem = Some(e);
            s.fit = Some(fit);
            s.preparing = false;
            return;
        }
    };
    let same = slot.lock().prepared.as_ref().is_some_and(|p| p.key == key);
    let made =
        (!same).then(|| prepared_of(mesh, fields, source, location, &n, boundary.as_deref(), key));
    let mut s = slot.lock();
    if let Some(p) = made {
        s.prepared = Some(Arc::new(p));
        s.grid = None;
        s.image = None;
    }
    s.problem = None;
    s.fit = Some(fit);
    s.preparing = false;
}

impl Session {
    /// Whether the line-of-sight image shows: the schlieren image shows,
    /// along the line of sight, on a mesh with its volume.
    pub fn sight_shown(&self) -> bool {
        self.display.sight_shown()
            && self
                .mesh
                .as_ref()
                .is_some_and(|m| m.overview.is_none() && m.mesh.cell_count() > 0)
    }

    /// Keep the view orthographic while the line-of-sight image shows
    /// (card 7), and give it back its projection once it no longer does.
    pub(crate) fn settle_sight(&mut self) {
        let shown = self.sight_shown();
        let Some(x) = &mut self.display.schlieren else {
            return;
        };
        if shown {
            if x.projection_before.is_none() {
                x.projection_before = Some(self.camera.projection);
            }
            self.camera.projection = Projection::Orthographic;
        } else if let Some(p) = x.projection_before.take() {
            self.camera.projection = p;
        }
    }

    /// Why the line-of-sight image cannot be made, if it cannot.
    pub fn sight_problem(&self) -> Option<Refusal> {
        let m = self.mesh.as_ref()?;
        if m.overview.is_some() {
            return Some(Refusal::Sight(
                "the line-of-sight image needs the whole volume; this mesh is open as an overview (open a region of it)".into(),
            ));
        }
        if let Err(e) = volume(&m.mesh) {
            return Some(e);
        }
        self.sight.lock().problem.clone()
    }

    /// What the window draws of the line-of-sight image in a viewport of
    /// `size` pixels this frame; `None` while it does not show. Starts
    /// on threads of their own what it needs: the cells' values, the
    /// preview's grid, the scales and, once the view has rested for
    /// [`REST`], the exact image.
    pub fn sight_drawn(&self, size: [u32; 2]) -> Option<SightDraw> {
        if !self.sight_shown() {
            return None;
        }
        let m = self.mesh.as_ref()?;
        let x = self.display.schlieren.as_ref()?;
        let ortho = Ortho::of_camera(&self.camera, size);
        let now = Instant::now();
        let slot = &self.sight;
        let mut s = slot.lock();
        let fits = s
            .fit
            .as_ref()
            .is_some_and(|f| f.holds(&m.mesh, &m.fields, &x.image.source));
        if !fits && !s.preparing {
            s.preparing = true;
            let (slot, mesh, fields, image) = (
                slot.clone(),
                m.mesh.clone(),
                m.fields.clone(),
                x.image.clone(),
            );
            std::thread::spawn(move || prepare_into(&slot, &mesh, &fields, &image));
        }
        let mut pending = s.preparing;
        let prepared = s.prepared.clone().filter(|_| s.problem.is_none());
        let Some(p) = prepared else {
            return Some(SightDraw {
                ortho,
                shade: None,
                image: None,
                grid: None,
                body: self.sight_body(),
                pending,
            });
        };
        // The preview's grid.
        let grid = s.grid.clone().filter(|g| g.prepared == p.id);
        if grid.is_none() && !s.gridding {
            s.gridding = true;
            let (slot, mesh, fields, p) =
                (slot.clone(), m.mesh.clone(), m.fields.clone(), p.clone());
            let origin = m.surface.origin;
            std::thread::spawn(move || {
                let g = crate::sight::grid(fields.voxels(&mesh), &p, &mesh, origin);
                let mut s = slot.lock();
                if s.prepared.as_ref().is_some_and(|q| q.id == g.prepared) {
                    s.grid = Some(Arc::new(g));
                }
                s.gridding = false;
            });
        }
        pending |= s.gridding;
        // The first scales are wanted at once; later ones come with the
        // exact image.
        if s.refs_now(p.id, ortho.light).is_none() && !s.reffing {
            s.reffing = true;
            let (slot, mesh, fields, p) =
                (slot.clone(), m.mesh.clone(), m.fields.clone(), p.clone());
            let (light, up) = (ortho.light, ortho.up);
            std::thread::spawn(move || {
                let r = refs(&mesh, &fields, &p, light, up);
                let mut s = slot.lock();
                s.keep_refs(p.id, light, r);
                s.reffing = false;
            });
        }
        pending |= s.reffing;
        // The exact image once the view rests.
        let exact = s
            .image
            .as_ref()
            .filter(|(id, o, _)| *id == p.id && *o == ortho)
            .map(|x| x.2.clone());
        if exact.is_none() {
            pending = true;
            let since = match s.still {
                Some((o, t)) if o == ortho => t,
                _ => {
                    s.still = Some((ortho, now));
                    now
                }
            };
            let running = s
                .job
                .as_ref()
                .is_some_and(|j| j.prepared == p.id && j.ortho == ortho);
            if !running {
                if let Some(j) = s.job.take() {
                    j.cancel.store(true, Ordering::Relaxed);
                }
                if now.duration_since(since) >= REST {
                    let cancel = Arc::new(AtomicBool::new(false));
                    s.job = Some(Job {
                        prepared: p.id,
                        ortho,
                        cancel: cancel.clone(),
                    });
                    let (slot, mesh, fields, p) =
                        (slot.clone(), m.mesh.clone(), m.fields.clone(), p.clone());
                    std::thread::spawn(move || {
                        let known = slot.lock().refs_for(p.id, ortho.light);
                        if known.is_none() {
                            let r = refs(&mesh, &fields, &p, ortho.light, ortho.up);
                            slot.lock().keep_refs(p.id, ortho.light, r);
                        }
                        let image = raw(&mesh, &fields, &p, &ortho, &cancel);
                        let mut s = slot.lock();
                        if s.job
                            .as_ref()
                            .is_some_and(|j| Arc::ptr_eq(&j.cancel, &cancel))
                        {
                            s.job = None;
                        }
                        if let Some(r) = image
                            && s.prepared.as_ref().is_some_and(|q| q.id == p.id)
                        {
                            s.image = Some((p.id, ortho, Arc::new(r)));
                        }
                    });
                }
            }
        }
        let shade = s.refs_now(p.id, ortho.light).map(|refs| Shade {
            look: x.image.look,
            sensitivity: x.image.sensitivity,
            angle: x.image.angle,
            refs,
        });
        Some(SightDraw {
            ortho,
            shade,
            image: exact,
            grid,
            body: self.sight_body(),
            pending,
        })
    }

    /// The exact line-of-sight image of the view in `size` pixels, made
    /// here (pictures, movies, tests), with its scales.
    pub fn sight_exact(&self, size: [u32; 2]) -> Result<SightDraw, Refusal> {
        let (Some(m), Some(x)) = (&self.mesh, &self.display.schlieren) else {
            return Err(Refusal::NotDerived(schlieren::FIELD.into()));
        };
        if let Some(e) = self
            .sight_problem()
            .filter(|_| m.overview.is_some() || volume(&m.mesh).is_err())
        {
            return Err(e);
        }
        let slot = &self.sight;
        let fits = slot
            .lock()
            .fit
            .as_ref()
            .is_some_and(|f| f.holds(&m.mesh, &m.fields, &x.image.source));
        if !fits {
            prepare_into(slot, &m.mesh, &m.fields, &x.image);
        }
        let p = {
            let s = slot.lock();
            if let Some(e) = &s.problem {
                return Err(e.clone());
            }
            s.prepared.clone()
        };
        let Some(p) = p else {
            return Err(Refusal::Sight(
                "the line-of-sight image could not be made".into(),
            ));
        };
        let ortho = Ortho::of_camera(&self.camera, size);
        let known = slot.lock().refs_for(p.id, ortho.light);
        let r = match known {
            Some(r) => r,
            None => {
                let r = refs(&m.mesh, &m.fields, &p, ortho.light, ortho.up);
                slot.lock().keep_refs(p.id, ortho.light, r);
                r
            }
        };
        let cached = slot
            .lock()
            .image
            .as_ref()
            .filter(|(id, o, _)| *id == p.id && *o == ortho)
            .map(|x| x.2.clone());
        let image = match cached {
            Some(i) => i,
            None => {
                let i = Arc::new(
                    raw(&m.mesh, &m.fields, &p, &ortho, &AtomicBool::new(false))
                        .ok_or_else(|| Refusal::Sight("stopped".into()))?,
                );
                slot.lock().image = Some((p.id, ortho, i.clone()));
                i
            }
        };
        Ok(SightDraw {
            ortho,
            shade: Some(Shade {
                look: x.image.look,
                sensitivity: x.image.sensitivity,
                angle: x.image.angle,
                refs: r,
            }),
            image: Some(image),
            grid: None,
            body: self.sight_body(),
            pending: false,
        })
    }

    /// The preview grid of the line-of-sight image, made here (tests,
    /// the benchmark).
    pub fn sight_grid_now(&self) -> Result<Arc<SightGrid>, Refusal> {
        let draw = self.sight_exact([1, 1])?;
        drop(draw);
        let m = self.mesh.as_ref().ok_or(Refusal::NoFields)?;
        let p = self
            .sight
            .lock()
            .prepared
            .clone()
            .ok_or(Refusal::NoFields)?;
        let g = Arc::new(grid(
            m.fields.voxels(&m.mesh),
            &p,
            &m.mesh,
            m.surface.origin,
        ));
        let mut s = self.sight.lock();
        s.grid = Some(g.clone());
        Ok(g)
    }

    /// The linear colour of a body's shadow in the image.
    fn sight_body(&self) -> [f32; 3] {
        self.tokens.mesh.field.schlieren_body.linear()
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use murmel_mesh::field::{Field, Results};

    /// The polyhedral honeycomb of the benchmarks (truncated octahedra
    /// filling the unit cube) with a density in its cells.
    fn honeycomb(n: usize, rho: impl Fn([f64; 3]) -> f64) -> (Mesh, FieldSet) {
        let mesh = murmel_mesh::synth::honeycomb(n);
        let set0 = FieldSet::new(Results::default());
        let values = (0..mesh.cell_count())
            .map(|c| rho(set0.centroid(&mesh, c)))
            .collect();
        let set = FieldSet::new(Results {
            fields: vec![Field {
                name: "density".into(),
                unit: Some("kg/m3".into()),
                location: Location::Cell,
                components: 1,
                values,
            }],
            ..Default::default()
        });
        (mesh, set)
    }

    fn along(light: [f64; 3], up: [f64; 3]) -> Image {
        Image {
            light,
            up,
            ..Image::default()
        }
    }

    /// The length of the chord of the line x(t) = o + t L in convex
    /// cell `c`.
    fn chord(mesh: &Mesh, c: usize, o: [f64; 3], l: [f64; 3]) -> f64 {
        let (t0, t1) = span(mesh, c, o, l);
        (t1 - t0).max(0.0)
    }

    /// Where the line x(t) = o + t L enters and leaves convex cell `c`:
    /// its faces' planes clipped one by one (the plain way the face sum
    /// stands in for); t1 ≤ t0 when it misses the cell.
    fn span(mesh: &Mesh, c: usize, o: [f64; 3], l: [f64; 3]) -> (f64, f64) {
        let centre = {
            let mut x = [0.0; 3];
            let mut k = 0.0;
            for f in mesh.cell(c) {
                for &n in f.nodes {
                    let p = mesh.points[n as usize];
                    x = [x[0] + p[0], x[1] + p[1], x[2] + p[2]];
                    k += 1.0;
                }
            }
            x.map(|v| v / k)
        };
        let (mut t0, mut t1) = (f64::NEG_INFINITY, f64::INFINITY);
        for f in mesh.cell(c) {
            let pts: Vec<[f64; 3]> = f.nodes.iter().map(|&n| mesh.points[n as usize]).collect();
            // Newell's normal, turned outward.
            let mut nrm = [0.0; 3];
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                nrm[0] += (a[1] - b[1]) * (a[2] + b[2]);
                nrm[1] += (a[2] - b[2]) * (a[0] + b[0]);
                nrm[2] += (a[0] - b[0]) * (a[1] + b[1]);
            }
            let p0 = pts[0];
            if dot(nrm, sub(centre, p0)) > 0.0 {
                nrm = nrm.map(|x| -x);
            }
            let (num, den) = (dot(nrm, sub(p0, o)), dot(nrm, l));
            if den.abs() < 1e-15 {
                if num < 0.0 {
                    return (0.0, 0.0);
                }
                continue;
            }
            let t = num / den;
            if den > 0.0 {
                t1 = t1.min(t);
            } else {
                t0 = t0.max(t);
            }
        }
        (t0, t1)
    }

    /// Invariant: each pixel of the exact image is Σ_c ∫ w_c over the
    /// chord of each cell its ray crosses, w_c linear in the cell (its
    /// centroid's value and gradient: H u, H v and the fitted gradient of
    /// ∇⊥²n), the chord found by clipping the ray with each cell's face
    /// planes, for a tilted light through a polyhedral mesh; the rays
    /// that miss the mesh are 0 and those that cross it 1. Breaks when a
    /// face's sign or depth is wrong, a pixel on a shared edge counts
    /// twice or not at all, a fan triangle is left out, or a cell's
    /// gradient is taken about another point than its centroid; no other
    /// test integrates cell by cell.
    #[test]
    fn the_face_sum_is_the_sum_of_chords() {
        let (mesh, set) = honeycomb(4, |x| {
            1.0 + 0.3 * x[0] - 0.2 * x[1] * x[1]
                + 0.5 * x[2] * x[0]
                + 0.4 * (3.0 * x[1]).sin() * x[2]
        });
        let light = [0.31, -0.42, -0.85];
        let p = prepare(&mesh, &set, &along(light, [0.0, 0.0, 1.0])).unwrap();
        let o = Ortho::fit(&mesh.bounds(), light, [0.0, 0.0, 1.0], 48);
        let r = raw(&mesh, &set, &p, &o, &AtomicBool::new(false)).unwrap();
        let f = o.frame();
        let l = f.light;
        // Each cell's w and its gradient, as the image takes them.
        let hx = |m: [f64; 6], a: [f64; 3]| {
            [
                m[0] * a[0] + m[3] * a[1] + m[4] * a[2],
                m[3] * a[0] + m[1] * a[1] + m[5] * a[2],
                m[4] * a[0] + m[5] * a[1] + m[2] * a[2],
            ]
        };
        let lap: Vec<f64> =
            p.h.iter()
                .map(|&m| m[0] + m[1] + m[2] - dot(l, hx(m, l)))
                .collect();
        let lap_g = set.cell_gradients_many(&mesh, &[&lap]).pop().unwrap();
        let [w, h] = o.size.map(|x| x as usize);
        let mut wants = Vec::with_capacity(w * h);
        for j in 0..h {
            for i in 0..w {
                let a = (i as f64 + 0.5) / w as f64 * 2.0 * o.half[0] - o.half[0];
                let b = o.half[1] - (j as f64 + 0.5) / h as f64 * 2.0 * o.half[1];
                let start = [0, 1, 2].map(|k| o.centre[k] + a * f.u[k] + b * f.v[k]);
                let mut want = [0.0; 3];
                let mut len = 0.0;
                for c in 0..mesh.cell_count() {
                    let (t0, t1) = span(&mesh, c, start, l);
                    if t1 <= t0 {
                        continue;
                    }
                    let mid = [0, 1, 2].map(|k| start[k] + 0.5 * (t0 + t1) * l[k]);
                    let d = sub(mid, set.centroid(&mesh, c));
                    let (g, m) = (p.g[c], p.h[c]);
                    let at = [
                        dot(g, f.u) + dot(hx(m, f.u), d),
                        dot(g, f.v) + dot(hx(m, f.v), d),
                        lap[c] + dot(lap_g[c], d),
                    ];
                    for k in 0..3 {
                        want[k] += at[k] * (t1 - t0);
                    }
                    len += t1 - t0;
                }
                wants.push((want, len));
            }
        }
        let peak = |k: usize| wants.iter().fold(0.0_f64, |m, (x, _)| m.max(x[k].abs()));
        let tol = [peak(0), peak(1), peak(2)].map(|p| 1e-5 * p);
        assert!(tol.iter().all(|&t| t > 0.0));
        let mut crossed = 0;
        for (n, (want, len)) in wants.iter().enumerate() {
            let t = r.texels[n];
            for k in 0..3 {
                assert!(
                    (f64::from(t[k]) - want[k]).abs() < tol[k],
                    "pixel {n}, {k}: {t:?} != {want:?}"
                );
            }
            assert_eq!(t[3], if *len > 1e-9 { 1.0 } else { 0.0 }, "pixel {n}");
            crossed += usize::from(*len > 1e-9);
        }
        assert!(crossed > w * h / 3, "{crossed} of {}", w * h);
    }

    /// Invariant: a density linear in space bends every ray by its
    /// gradient across the light times the ray's length in the mesh, and
    /// its Laplacian is zero; seen along -z, with up +y, ε is
    /// (g·u, g·v) K ℓ. The light lines up with a third of the
    /// honeycomb's faces (edge-on) and its jagged boundary gives every
    /// ray its own length. Breaks when ε's components swap or turn sign
    /// with the image's right and up, or an edge-on face adds to a
    /// pixel; the chords test uses a light that never lines up with
    /// faces.
    #[test]
    fn a_linear_density_bends_by_its_gradient_times_the_depth() {
        let grad = [0.4, -0.7, 0.9];
        let (mesh, set) = honeycomb(5, |x| 1.2 + dot(grad, x));
        let light = [0.0, 0.0, -1.0];
        let up = [0.0, 1.0, 0.0];
        let p = prepare(&mesh, &set, &along(light, up)).unwrap();
        let o = Ortho::fit(&mesh.bounds(), light, up, 40);
        let r = raw(&mesh, &set, &p, &o, &AtomicBool::new(false)).unwrap();
        let f = o.frame();
        assert!(f.u[0] > 0.99 && f.v[1] > 0.99, "right +x, up +y");
        let k = schlieren::K_AIR;
        let [w, h] = o.size.map(|x| x as usize);
        let mut inside = 0;
        for j in 0..h {
            for i in 0..w {
                let a = (i as f64 + 0.5) / w as f64 * 2.0 * o.half[0] - o.half[0];
                let b = o.half[1] - (j as f64 + 0.5) / h as f64 * 2.0 * o.half[1];
                let start = [0, 1, 2].map(|q| o.centre[q] + a * f.u[q] + b * f.v[q]);
                let len: f64 = (0..mesh.cell_count())
                    .map(|c| chord(&mesh, c, start, f.light))
                    .sum();
                let t = r.texels[j * w + i];
                if len < 1e-9 {
                    assert_eq!(t[3], 0.0, "pixel {i},{j}");
                    continue;
                }
                inside += 1;
                let tol = 1e-4 * k * len;
                assert!(
                    (f64::from(t[0]) - grad[0] * k * len).abs() < tol,
                    "{t:?} {len}"
                );
                assert!(
                    (f64::from(t[1]) - grad[1] * k * len).abs() < tol,
                    "{t:?} {len}"
                );
                assert!(f64::from(t[2]).abs() < 1e-6, "{t:?}");
            }
        }
        assert!(inside > w * h / 3, "{inside} of {}", w * h);
    }

    /// Invariant: a Gaussian blob of density bends rays as its closed
    /// form says, ε = −2 A K x/s² √π s exp(−r²/s²) towards its centre,
    /// within a few per cent of the largest bend on a mesh of 12³ cells.
    /// Breaks when the gradients' least squares or the integral lose a
    /// factor; the linear test has no curvature.
    #[test]
    fn a_gaussian_blob_bends_as_its_closed_form_says() {
        let (a, s) = (0.5, 0.18);
        let c = [0.5, 0.5, 0.5];
        let blob = move |x: [f64; 3]| {
            let r2 = (0..3).map(|k| (x[k] - c[k]).powi(2)).sum::<f64>();
            1.0 + a * (-r2 / (s * s)).exp()
        };
        let (mesh, set) = honeycomb(14, blob);
        let light = [0.0, 0.0, -1.0];
        let up = [0.0, 1.0, 0.0];
        let p = prepare(&mesh, &set, &along(light, up)).unwrap();
        let o = Ortho::fit(&mesh.bounds(), light, up, 64);
        let r = raw(&mesh, &set, &p, &o, &AtomicBool::new(false)).unwrap();
        let k = schlieren::K_AIR;
        let peak = 2.0 * a * k / s * std::f64::consts::PI.sqrt() * (-0.5_f64).exp() / 2f64.sqrt();
        let [w, h] = o.size.map(|x| x as usize);
        let mut worst: f64 = 0.0;
        for j in 0..h {
            for i in 0..w {
                let t = r.texels[j * w + i];
                if t[3] < 0.5 {
                    continue;
                }
                let x = o.centre[0] - o.half[0] + (i as f64 + 0.5) / w as f64 * 2.0 * o.half[0];
                let y = o.centre[1] + o.half[1] - (j as f64 + 0.5) / h as f64 * 2.0 * o.half[1];
                let (dx, dy) = (x - c[0], y - c[1]);
                if dx.abs() > 0.4 || dy.abs() > 0.4 {
                    continue;
                }
                let e = -2.0 * a * k / (s * s)
                    * std::f64::consts::PI.sqrt()
                    * s
                    * (-(dx * dx + dy * dy) / (s * s)).exp();
                worst = worst
                    .max((f64::from(t[0]) - e * dx).abs())
                    .max((f64::from(t[1]) - e * dy).abs());
            }
        }
        assert!(worst < 0.08 * peak, "worst {worst:e}, peak {peak:e}");
    }

    /// Invariant: a ray that crosses a wall between where it enters and
    /// leaves the mesh is blocked (−1), and the walls it enters and
    /// leaves by are windows: through the honeycomb, whose top and bottom
    /// are walls, light along z crosses the walls only at its ends.
    /// Breaks when the first or last crossing is taken for a body, or
    /// a body's walls are not counted.
    #[test]
    fn bodies_block_the_light_and_windows_do_not() {
        let (mesh, set) = honeycomb(4, |x| 1.0 + x[0]);
        // The honeycomb's bottom and top are walls (z min, z max).
        let light = [0.0, 0.0, -1.0];
        let up = [0.0, 1.0, 0.0];
        let p = prepare(&mesh, &set, &along(light, up)).unwrap();
        let o = Ortho::fit(&mesh.bounds(), light, up, 32);
        let r = raw(&mesh, &set, &p, &o, &AtomicBool::new(false)).unwrap();
        assert!(r.texels.iter().any(|t| t[3] > 0.5));
        assert!(
            r.texels.iter().all(|t| t[3] > -0.5),
            "a window was taken for a body"
        );
        // A box of two cubes in a row with a hole between them that is
        // walled: the ray through both crosses walls inside.
        let mesh = two_cubes_with_a_gap();
        let set = FieldSet::new(Results {
            fields: vec![Field {
                name: "density".into(),
                unit: None,
                location: Location::Cell,
                components: 1,
                values: vec![1.0, 1.1],
            }],
            ..Default::default()
        });
        let p = prepare(&mesh, &set, &along([1.0, 0.0, 0.0], [0.0, 0.0, 1.0])).unwrap();
        let o = Ortho::fit(&mesh.bounds(), [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 8);
        let r = raw(&mesh, &set, &p, &o, &AtomicBool::new(false)).unwrap();
        assert!(
            r.texels.iter().any(|t| t[3] < -0.5),
            "the body let light through"
        );
        let p = prepare(&mesh, &set, &along([0.0, 0.0, -1.0], [0.0, 1.0, 0.0])).unwrap();
        let o = Ortho::fit(&mesh.bounds(), [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 8);
        let r = raw(&mesh, &set, &p, &o, &AtomicBool::new(false)).unwrap();
        assert!(
            r.texels.iter().all(|t| t[3] > -0.5),
            "side by side, nothing blocks"
        );
    }

    /// Two unit cubes along x, at 0..1 and 2..3: hexahedra whose faces
    /// toward the gap are walls, the others inlets.
    fn two_cubes_with_a_gap() -> Mesh {
        use murmel_mesh::{CellKind, Patch, Polygons};
        let mut points = Vec::new();
        for x0 in [0.0, 2.0] {
            for k in 0..8 {
                points.push([
                    x0 + f64::from(k & 1),
                    f64::from(k >> 1 & 1),
                    f64::from(k >> 2 & 1),
                ]);
            }
        }
        // Outward faces of a hexahedron with corners numbered by bits
        // (x, y, z): -x, +x, -y, +y, -z, +z.
        let hex = [
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ];
        let mut distinct = Polygons::new();
        let mut boundary = Polygons::new();
        let mut boundary_patch = Vec::new();
        let mut cell_faces = vec![0u32];
        let (mut face_owner, mut face_neighbour) = (Vec::new(), Vec::new());
        let (mut cell_face_id, mut cell_face_flip) = (Vec::new(), Vec::new());
        let (mut boundary_owner, mut boundary_face_id, mut face_boundary) =
            (Vec::new(), Vec::new(), Vec::new());
        for c in 0..2u32 {
            for (k, f) in hex.iter().enumerate() {
                let nodes = f.map(|i| i + 8 * c);
                let id = distinct.len() as u32;
                distinct.push(nodes);
                boundary.push(nodes);
                // The faces toward the gap: +x of the first, -x of the
                // second.
                let wall = (c == 0 && k == 1) || (c == 1 && k == 0);
                boundary_patch.push(u32::from(wall));
                boundary_owner.push(c);
                boundary_face_id.push(id);
                face_boundary.push(id);
                face_owner.push(c);
                face_neighbour.push(NO_CELL);
                cell_face_id.push(id);
                cell_face_flip.push(false);
            }
            cell_faces.push(cell_face_id.len() as u32);
        }
        let mut m = Mesh::default();
        m.points = points;
        m.unique_faces = distinct.len();
        m.distinct = distinct;
        m.cell_faces = cell_faces;
        m.cell_zone = vec![0, 0];
        m.cell_kind = vec![CellKind::Hexahedron; 2];
        m.boundary = boundary;
        m.boundary_owner = boundary_owner;
        m.cell_face_id = cell_face_id;
        m.cell_face_flip = cell_face_flip;
        m.face_owner = face_owner;
        m.face_neighbour = face_neighbour;
        m.boundary_face_id = boundary_face_id;
        m.face_boundary = face_boundary;
        m.zones = vec!["fluid".into()];
        m.set_patches(
            vec![
                Patch::new("inlet", PatchRole::Inlet),
                Patch::new("body", PatchRole::Wall),
            ],
            boundary_patch,
        );
        m
    }

    /// Invariant: zooming and panning keep the exposure, and the looks
    /// show calm flow as the planes do (white, grey, grey, dark), a
    /// body black and a ray that misses nothing at all. Breaks when the
    /// scales are taken from the pixels in view, or a look's calm value
    /// drifts from stage 1's.
    #[test]
    fn looks_of_calm_flow_bodies_and_misses() {
        let fixed = Refs {
            deflection: 2.0,
            laplacian: 3.0,
        };
        let shade = |look| Shade {
            look,
            sensitivity: 3.0,
            angle: 0.0,
            refs: fixed,
        };
        let calm = [0.0, 0.0, 0.0, 1.0];
        assert_eq!(
            shade(Look::Exponential).pixel(calm),
            Pixel::Colour([1.0; 3])
        );
        assert_eq!(shade(Look::KnifeEdge).pixel(calm), Pixel::Colour([0.5; 3]));
        assert_eq!(
            shade(Look::Shadowgraph).pixel(calm),
            Pixel::Colour([0.5; 3])
        );
        assert_eq!(
            shade(Look::Colour).pixel(calm),
            Pixel::Colour(schlieren::hue_srgb(0.0, 0.0))
        );
        assert_eq!(
            shade(Look::Exponential).pixel([1.0, 0.0, 0.0, -1.0]),
            Pixel::Body
        );
        assert_eq!(
            shade(Look::Exponential).pixel([1.0, 0.0, 0.0, 0.0]),
            Pixel::Outside
        );
        // A bend to the right is bright across a vertical knife edge.
        let Pixel::Colour(c) = shade(Look::KnifeEdge).pixel([2.0, 0.0, 0.0, 1.0]) else {
            panic!()
        };
        assert!(c[0] > 0.99);
        // Zoom: the exposure belongs to the light, not to what is seen.
        let (mesh, set) = honeycomb(4, |x| 1.0 + 0.3 * (6.0 * x[0]).sin());
        let light = [0.0, -1.0, 0.0];
        let up = [0.0, 0.0, 1.0];
        let p = prepare(&mesh, &set, &along(light, up)).unwrap();
        let whole = refs(&mesh, &set, &p, light, up);
        assert!(whole.deflection > 0.0 && whole.laplacian > 0.0);
        assert!(refs(&mesh, &set, &p, light, [1.0, 0.0, 0.0]).deflection > 0.0);
    }
}
