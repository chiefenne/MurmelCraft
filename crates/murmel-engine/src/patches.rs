//! The boundary patches of a surface model (an STL or a MurmelCraft
//! surface file opened as a mesh without cells): which patch each facet
//! belongs to, and the edits of the patch editor behind the `patch.*`
//! tools (the plan "interactive boundary patch picking", phase P2).
//!
//! The model is the one of KoflCraft's patch map (`koflcraft.patch-map`
//! 1.0, KoflCraft `docs/m2-stl.md`, "Boundary patches"): a table of
//! patches (name, role, the STL solid name it came from) and the index of
//! one patch per facet, in the file's order. Every facet always has
//! exactly one patch, and a patch with no facets is dropped. The names
//! are FoehnCraft boundary names: 1 to 64 ASCII letters, digits, `_` or
//! `-` (KoflCraft FC-04), so a patch keeps its name through the mesher
//! and the solver.
//!
//! The selections are exact predicates on the facets in file
//! coordinates, or a flood fill over the facets' shared edges; nothing
//! is sampled. The plane pick is the coplanar flood fill of KoflCraft's
//! `patch.detect_ports` (our own code, mirrored): from a seed facet
//! across shared edges to facets whose normal is within an angle of the
//! SEED's normal and whose corners lie on the seed's plane. Comparing
//! with the seed rather than the neighbour keeps a finely tessellated
//! cylinder from creeping into a flat cap, the failure of region growing
//! by the angle between neighbours (on segmenting a surface by normal
//! deviation: Botsch, Kobbelt, Pauly, Alliez and Lévy, *Polygon Mesh
//! Processing*, 2010).
//!
//! Facet normals and areas come from Newell's method (Sutherland,
//! Sproull and Schumacker, "A characterization of ten hidden-surface
//! algorithms", 1974), so a polygon of a volume mesh's boundary reads the
//! same as its triangles would. The nearest facet to a point uses the
//! closest point on a triangle by the Voronoi regions of its features
//! (Ericson, *Real-Time Collision Detection*, 2005, section 5.1.5).
//!
//! The editor keeps its own undo history (the maintainer's card 4 of
//! 2026-11-29): the session's journal undoes the camera and the display,
//! never the files or the model, so patch edits are stepped back with
//! `patch.undo` instead.

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::DVec3;
use murmel_mesh::step::Resolution;
use murmel_mesh::{Mesh, MeshError, Patch, PatchRole};
use serde::{Deserialize, Serialize};

/// The format and version of KoflCraft's patch map.
pub const PATCH_MAP_FORMAT: &str = "koflcraft.patch-map";
pub const PATCH_MAP_VERSION: &str = "1.0";
/// The version of a map of a STEP file at another resolution than the
/// normal one.
pub const PATCH_MAP_VERSION_RESOLUTION: &str = "1.2";
/// The longest patch name (KoflCraft FC-04).
pub const MAX_NAME_LEN: usize = 64;
/// The default largest angle between a facet's normal and the seed's in
/// a plane pick (KoflCraft `detect_ports`, `planar_angle_deg`).
pub const PLANE_ANGLE_DEG: f64 = 1.0;
/// The largest plane angle a plane pick takes.
pub const MAX_PLANE_ANGLE_DEG: f64 = 30.0;
/// How far a corner may lie from the seed's plane, relative to the
/// longest side of the model's box (KoflCraft `detect_ports`).
pub const RELATIVE_SEED_TOLERANCE: f64 = 1e-5;
/// How far a corner may lie from a plane given by a point and a normal,
/// relative to the longest side of the model's box (KoflCraft
/// `patch.select_plane`).
pub const RELATIVE_PLANE_TOLERANCE: f64 = 1e-6;
/// The patch cleared facets go back to (`patch.clear`).
pub const UNASSIGNED: &str = "unassigned";
/// The name and role `patch.rest` gives by default.
pub const REST_NAME: &str = "walls";
/// The most undo steps kept, and the most bytes their tables may take
/// together (the oldest go first; the last step always stays).
pub const MAX_UNDO: usize = 200;
pub const MAX_UNDO_BYTES: usize = 128 << 20;

fn err(code: &'static str, message: impl Into<String>) -> MeshError {
    MeshError::new(code, message)
}

/// A patch of the table.
pub fn patch(name: &str, role: PatchRole) -> Patch {
    Patch::new(name, role)
}

// ---- names --------------------------------------------------------------

/// Check that `name` is a FoehnCraft boundary name: 1 to 64 ASCII
/// letters, digits, `_` or `-` (PATCH003).
pub fn check_name(name: &str) -> Result<(), MeshError> {
    let ok = !name.is_empty()
        && name.len() <= MAX_NAME_LEN
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if ok {
        Ok(())
    } else {
        Err(err(
            "PATCH003",
            format!(
                "patch name {name:?} must be 1 to {MAX_NAME_LEN} ASCII letters, digits, `_` or `-`"
            ),
        ))
    }
}

/// The role a name suggests, as KoflCraft reads it: `inlet`, `outlet`,
/// `wall`, `symmetry` or `interface` anywhere in the lower-case name,
/// else unspecified.
pub fn role_from_name(name: &str) -> PatchRole {
    PatchRole::guess(name)
}

/// The name a new patch of `role` gets by default: `inlet`, `inlet_2`,
/// `outlet`, `symmetry`, `walls`, `interface`, `patch`, the first one no
/// patch of `patches` has.
pub fn next_name(patches: &[Patch], role: PatchRole) -> String {
    let base = match role {
        PatchRole::Inlet => "inlet",
        PatchRole::Outlet => "outlet",
        PatchRole::Symmetry => "symmetry",
        PatchRole::Wall => REST_NAME,
        PatchRole::Interface => "interface",
        PatchRole::Unspecified => "patch",
    };
    let taken = |n: &str| patches.iter().any(|p| p.name == n);
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|k| format!("{base}_{k}"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| base.to_string())
}

// ---- facet geometry -----------------------------------------------------

/// The geometry of the facets (the boundary polygons) of a mesh and
/// their adjacency across shared edges.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facets {
    /// Unit normal by Newell's method (zero for a degenerate facet).
    pub normals: Vec<DVec3>,
    pub areas: Vec<f64>,
    pub centroids: Vec<DVec3>,
    /// The facets sharing an edge with facet `f` are
    /// `adjacent[start[f]..start[f + 1]]` (more than one across an edge
    /// that more than two facets share).
    start: Vec<u32>,
    adjacent: Vec<u32>,
    /// The longest side of the box of the facets' corners.
    pub extent: f64,
}

impl Facets {
    pub fn of(mesh: &Mesh) -> Facets {
        let n = mesh.boundary.len();
        let p = |i: u32| DVec3::from(mesh.points[i as usize]);
        let mut normals = Vec::with_capacity(n);
        let mut areas = Vec::with_capacity(n);
        let mut centroids = Vec::with_capacity(n);
        let mut lo = DVec3::splat(f64::INFINITY);
        let mut hi = DVec3::splat(f64::NEG_INFINITY);
        // Every edge as (smaller point, larger point, facet).
        let mut edges: Vec<(u32, u32, u32)> = Vec::with_capacity(3 * n);
        for (f, nodes) in mesh.boundary.iter().enumerate() {
            let mut newell = DVec3::ZERO;
            let mut sum = DVec3::ZERO;
            for (k, &a) in nodes.iter().enumerate() {
                let b = nodes[(k + 1) % nodes.len()];
                newell += p(a).cross(p(b));
                sum += p(a);
                lo = lo.min(p(a));
                hi = hi.max(p(a));
                if a != b {
                    edges.push((a.min(b), a.max(b), f as u32));
                }
            }
            let len = newell.length();
            areas.push(0.5 * len);
            normals.push(if len > 0.0 { newell / len } else { DVec3::ZERO });
            centroids.push(sum / nodes.len().max(1) as f64);
        }
        edges.sort_unstable();
        let mut count = vec![0u32; n + 1];
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        let mut i = 0;
        while i < edges.len() {
            let mut j = i + 1;
            while j < edges.len() && edges[j].0 == edges[i].0 && edges[j].1 == edges[i].1 {
                j += 1;
            }
            for a in i..j {
                for b in i..j {
                    let (fa, fb) = (edges[a].2, edges[b].2);
                    if fa != fb {
                        pairs.push((fa, fb));
                    }
                }
            }
            i = j;
        }
        pairs.sort_unstable();
        pairs.dedup();
        for &(a, _) in &pairs {
            count[a as usize + 1] += 1;
        }
        for k in 0..n {
            count[k + 1] += count[k];
        }
        let adjacent = pairs.iter().map(|&(_, b)| b).collect();
        let extent = if n == 0 { 0.0 } else { (hi - lo).max_element() };
        Facets {
            normals,
            areas,
            centroids,
            start: count,
            adjacent,
            extent,
        }
    }

    pub fn len(&self) -> usize {
        self.normals.len()
    }

    pub fn is_empty(&self) -> bool {
        self.normals.is_empty()
    }

    /// The facets sharing an edge with facet `f`.
    pub fn neighbours(&self, f: usize) -> &[u32] {
        &self.adjacent[self.start[f] as usize..self.start[f + 1] as usize]
    }
}

fn corners<'a>(mesh: &'a Mesh, f: usize) -> impl Iterator<Item = DVec3> + 'a {
    mesh.boundary
        .get(f)
        .iter()
        .map(|&i| DVec3::from(mesh.points[i as usize]))
}

/// The cosine below which an angle exceeds `deg`, with a few ulps of
/// slack so that coplanar facets compare as parallel (as KoflCraft).
fn cos_limit(deg: f64) -> f64 {
    deg.to_radians().clamp(0.0, std::f64::consts::PI).cos() - 64.0 * f64::EPSILON
}

/// How a plane pick finds its facets.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PlaneRule {
    /// Largest angle between a facet's normal and the seed's, degrees.
    pub angle_deg: f64,
    /// Largest distance of a corner from the seed's plane, in model
    /// units (`RELATIVE_SEED_TOLERANCE` of the extent when not given).
    pub tolerance: f64,
    /// Only facets connected to the seed across edges of facets taken
    /// (on: the flat face clicked; off: every facet of that plane).
    pub connected: bool,
}

impl PlaneRule {
    /// The rule with the defaults for what is not given; PATCH007 for an
    /// angle outside 0 to 30 degrees or a negative tolerance.
    pub fn new(
        facets: &Facets,
        angle_deg: Option<f64>,
        tolerance: Option<f64>,
        connected: Option<bool>,
    ) -> Result<PlaneRule, MeshError> {
        let angle_deg = angle_deg.unwrap_or(PLANE_ANGLE_DEG);
        if !angle_deg.is_finite() || !(0.0..=MAX_PLANE_ANGLE_DEG).contains(&angle_deg) {
            return Err(err(
                "PATCH007",
                format!("angle_deg must be from 0 to {MAX_PLANE_ANGLE_DEG}"),
            ));
        }
        let tolerance = match tolerance {
            Some(t) if t.is_finite() && t >= 0.0 => t,
            Some(_) => {
                return Err(err("PATCH007", "tolerance must be finite and not negative"));
            }
            None => RELATIVE_SEED_TOLERANCE * facets.extent,
        };
        Ok(PlaneRule {
            angle_deg,
            tolerance,
            connected: connected.unwrap_or(true),
        })
    }
}

/// The plane pick from `seed`: the facets whose normal is within the
/// rule's angle of the seed's and whose corners lie on the seed's plane,
/// connected to the seed across shared edges unless the rule says
/// otherwise; only facets `allowed` (the seed included) are taken.
/// Sorted, the seed among them; empty when the seed is not allowed or
/// degenerate.
pub fn plane_fill(
    mesh: &Mesh,
    facets: &Facets,
    seed: usize,
    rule: &PlaneRule,
    allowed: &[bool],
) -> Vec<usize> {
    let normal = facets.normals[seed];
    if !allowed[seed] || normal == DVec3::ZERO {
        return Vec::new();
    }
    let origin = corners(mesh, seed).next().unwrap_or(DVec3::ZERO);
    let cos = cos_limit(rule.angle_deg);
    let on = |f: usize| {
        allowed[f]
            && facets.normals[f].dot(normal) >= cos
            && corners(mesh, f).all(|v| (v - origin).dot(normal).abs() <= rule.tolerance)
    };
    if !rule.connected {
        return (0..facets.len()).filter(|&f| f == seed || on(f)).collect();
    }
    let mut taken = vec![false; facets.len()];
    taken[seed] = true;
    let mut members = vec![seed];
    let mut stack = vec![seed];
    while let Some(f) = stack.pop() {
        for &m in facets.neighbours(f) {
            let m = m as usize;
            if !taken[m] && on(m) {
                taken[m] = true;
                members.push(m);
                stack.push(m);
            }
        }
    }
    members.sort_unstable();
    members
}

/// The default feature angle of a smooth grow, degrees: an edge where
/// two facets turn more than this stops it (KoflCraft `patch.grow`).
pub const GROW_ANGLE_DEG: f64 = 30.0;
/// The largest feature angle a smooth grow takes, degrees.
pub const MAX_GROW_ANGLE_DEG: f64 = 180.0;
/// The default largest angle of a pick by normal, degrees.
pub const NORMAL_ANGLE_DEG: f64 = 10.0;

/// How a smooth grow finds its facets.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GrowRule {
    /// Largest angle between the normals of two facets sharing an edge,
    /// degrees: the grow crosses gentler edges and stops at sharper ones.
    pub feature_angle_deg: f64,
}

impl GrowRule {
    /// The rule with the default for what is not given; PATCH007 for an
    /// angle outside 0 to 180 degrees.
    pub fn new(feature_angle_deg: Option<f64>) -> Result<GrowRule, MeshError> {
        Ok(GrowRule {
            feature_angle_deg: angle_in(
                "feature_angle_deg",
                feature_angle_deg.unwrap_or(GROW_ANGLE_DEG),
            )?,
        })
    }
}

/// The smooth grow from `seed` (region growing by feature angle, as
/// KoflCraft `patch.grow`; Botsch et al., *Polygon Mesh Processing*,
/// 2010, on segmenting a surface at its feature edges): across every
/// shared edge whose two facets' normals differ by at most the rule's
/// feature angle, so the walk follows a curved wall and stops at a
/// sharp rim. Neighbours are compared with each other, so a fine pipe
/// (5.6 degrees per edge at 64 segments) is taken whole. Only facets
/// `allowed` (the seed included) are taken; the tool leaves out the
/// patches already named (the maintainer's card of 2026-11-29). Sorted, the seed
/// among them; empty when the seed is not allowed or degenerate.
pub fn grow(facets: &Facets, seed: usize, rule: &GrowRule, allowed: &[bool]) -> Vec<usize> {
    let normal = facets.normals[seed];
    if !allowed[seed] || normal == DVec3::ZERO {
        return Vec::new();
    }
    let edge = cos_limit(rule.feature_angle_deg);
    let mut taken = vec![false; facets.len()];
    taken[seed] = true;
    let mut members = vec![seed];
    let mut stack = vec![seed];
    while let Some(f) = stack.pop() {
        let nf = facets.normals[f];
        for &m in facets.neighbours(f) {
            let m = m as usize;
            let nm = facets.normals[m];
            if !taken[m] && allowed[m] && nm != DVec3::ZERO && nf.dot(nm) >= edge {
                taken[m] = true;
                members.push(m);
                stack.push(m);
            }
        }
    }
    members.sort_unstable();
    members
}

/// The default brush radius, screen pixels, and its limits in the window.
pub const BRUSH_PX: f64 = 12.0;
pub const MIN_BRUSH_PX: f64 = 1.0;
pub const MAX_BRUSH_PX: f64 = 200.0;

/// The settings of the window's pick tools, kept as your defaults
/// (`[defaults.patches]`, [`crate::defaults::Kind::Patches`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PickSettings {
    /// The smooth grow's feature angle, degrees.
    pub feature_angle_deg: f64,
    /// The largest angle of a pick by normal, degrees.
    pub normal_angle_deg: f64,
    /// The brush radius, screen pixels.
    pub brush_px: f64,
}

impl Default for PickSettings {
    fn default() -> Self {
        PickSettings {
            feature_angle_deg: GROW_ANGLE_DEG,
            normal_angle_deg: NORMAL_ANGLE_DEG,
            brush_px: BRUSH_PX,
        }
    }
}

impl PickSettings {
    /// The settings your defaults give (built-in values for the rest).
    pub fn from_defaults(d: &crate::defaults::Defaults) -> PickSettings {
        let mut p = PickSettings::default();
        let k = crate::defaults::Kind::Patches;
        let num = |key: &str| d.get(k, key).and_then(|v| v.as_f64());
        if let Some(v) = num("feature_angle_deg") {
            p.feature_angle_deg = v;
        }
        if let Some(v) = num("normal_angle_deg") {
            p.normal_angle_deg = v;
        }
        if let Some(v) = num("brush_px") {
            p.brush_px = v;
        }
        p
    }
}

/// `a` when it is an angle from 0 to 180 degrees, else PATCH007.
fn angle_in(name: &str, a: f64) -> Result<f64, MeshError> {
    if a.is_finite() && (0.0..=MAX_GROW_ANGLE_DEG).contains(&a) {
        Ok(a)
    } else {
        Err(err(
            "PATCH007",
            format!("{name} must be from 0 to {MAX_GROW_ANGLE_DEG} degrees"),
        ))
    }
}

/// The pick by normal (KoflCraft `patch.select_normal`): the facets whose
/// normal is within `max_angle_deg` of `direction` (made unit), among
/// those `allowed`; from a seed, only those connected to it across
/// shared edges of facets taken. Sorted; PATCH007 for a direction that
/// is zero or not finite, or an angle outside 0 to 180 degrees.
pub fn by_normal(
    facets: &Facets,
    direction: [f64; 3],
    max_angle_deg: Option<f64>,
    seed: Option<usize>,
    allowed: &[bool],
) -> Result<Vec<usize>, MeshError> {
    let d = DVec3::from(direction);
    if !d.is_finite() || d.length() < 1e-300 {
        return Err(err("PATCH007", "the direction must be finite and not zero"));
    }
    let d = d.normalize();
    let cos = cos_limit(angle_in(
        "max_angle_deg",
        max_angle_deg.unwrap_or(NORMAL_ANGLE_DEG),
    )?);
    let on = |f: usize| {
        allowed[f] && facets.normals[f] != DVec3::ZERO && facets.normals[f].dot(d) >= cos
    };
    let Some(seed) = seed else {
        return Ok((0..facets.len()).filter(|&f| on(f)).collect());
    };
    if !on(seed) {
        return Ok(Vec::new());
    }
    let mut taken = vec![false; facets.len()];
    taken[seed] = true;
    let mut members = vec![seed];
    let mut stack = vec![seed];
    while let Some(f) = stack.pop() {
        for &m in facets.neighbours(f) {
            let m = m as usize;
            if !taken[m] && on(m) {
                taken[m] = true;
                members.push(m);
                stack.push(m);
            }
        }
    }
    members.sort_unstable();
    Ok(members)
}

/// The facets whose centroid lies in the axis-aligned box `[lo, hi]`, or
/// with `all_corners` every corner (KoflCraft `patch.select_box`), among
/// those `allowed`. Sorted; PATCH007 for a box that is not finite or
/// whose `lo` is above its `hi`.
pub fn in_box(
    mesh: &Mesh,
    facets: &Facets,
    lo: [f64; 3],
    hi: [f64; 3],
    all_corners: bool,
    allowed: &[bool],
) -> Result<Vec<usize>, MeshError> {
    let (lo, hi) = (DVec3::from(lo), DVec3::from(hi));
    if !lo.is_finite() || !hi.is_finite() || lo.cmpgt(hi).any() {
        return Err(err(
            "PATCH007",
            "the box needs finite corners with min at or below max on every axis",
        ));
    }
    let inside = |p: DVec3| p.cmpge(lo).all() && p.cmple(hi).all();
    Ok((0..facets.len())
        .filter(|&f| {
            allowed[f]
                && if all_corners {
                    corners(mesh, f).all(inside)
                } else {
                    inside(facets.centroids[f])
                }
        })
        .collect())
}

/// The facets with all corners within `tolerance` of the plane through
/// `point` with `normal` (made unit), among those `allowed` (KoflCraft
/// `patch.select_plane` with a point and a normal; `RELATIVE_PLANE_TOLERANCE`
/// of the extent when no tolerance is given). Sorted; PATCH007 for a
/// point or normal that is not finite, a zero normal or a negative
/// tolerance.
pub fn on_plane(
    mesh: &Mesh,
    facets: &Facets,
    point: [f64; 3],
    normal: [f64; 3],
    tolerance: Option<f64>,
    allowed: &[bool],
) -> Result<Vec<usize>, MeshError> {
    let (point, normal) = (DVec3::from(point), DVec3::from(normal));
    if !point.is_finite() || !normal.is_finite() || normal.length() == 0.0 {
        return Err(err(
            "PATCH007",
            "the plane needs a finite point and a normal that is not zero",
        ));
    }
    let tolerance = match tolerance {
        Some(t) if t.is_finite() && t >= 0.0 => t,
        Some(_) => return Err(err("PATCH007", "tolerance must be finite and not negative")),
        None => RELATIVE_PLANE_TOLERANCE * facets.extent,
    };
    let normal = normal.normalize();
    Ok((0..mesh.boundary.len())
        .filter(|&f| {
            allowed[f] && corners(mesh, f).all(|v| (v - point).dot(normal).abs() <= tolerance)
        })
        .collect())
}

/// The facet nearest to `point` (the first of equally near ones), by the
/// closest point on each of its triangles (a fan for a polygon); `None`
/// without facets.
pub fn nearest(mesh: &Mesh, point: DVec3) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for (f, nodes) in mesh.boundary.iter().enumerate() {
        let p = |i: u32| DVec3::from(mesh.points[i as usize]);
        let Some(&first) = nodes.first() else {
            continue;
        };
        let d = if nodes.len() < 3 {
            nodes
                .iter()
                .map(|&i| p(i).distance_squared(point))
                .fold(f64::INFINITY, f64::min)
        } else {
            (1..nodes.len() - 1)
                .map(|k| {
                    closest_on_triangle(point, [p(first), p(nodes[k]), p(nodes[k + 1])])
                        .distance_squared(point)
                })
                .fold(f64::INFINITY, f64::min)
        };
        if best.is_none_or(|(b, _)| d < b) {
            best = Some((d, f));
        }
    }
    best.map(|(_, f)| f)
}

/// The closest point to `p` on the triangle `[a, b, c]`, by the Voronoi
/// regions of its vertices, edges and face (Ericson 2005, 5.1.5).
pub fn closest_on_triangle(p: DVec3, [a, b, c]: [DVec3; 3]) -> DVec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return a + ab * v;
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return a + ac * w;
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return b + (c - b) * w;
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    a + ab * v + ac * w
}

// ---- the table and its edits ---------------------------------------------

/// The patches and the patch of each facet. Each patch carries an id of
/// its own that a rename keeps, so the display's items (colours, hidden
/// patches, the selection) follow a patch through every edit and undo.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub patches: Vec<Patch>,
    /// The id of each patch, never reused within an editor.
    pub ids: Vec<u64>,
    /// The index into `patches` of each facet, in the file's order.
    pub facet_patch: Arc<Vec<u32>>,
    /// The feature lines with their marks, the settings and the small
    /// features (surface file 1.1, [`crate::features`]); `None` until
    /// lines are found or a file with them is opened. They go with the
    /// patches so the panel has one undo history (card 7, 2026-12-10).
    pub features: Option<Arc<murmel_mesh::surface_file::FeatureLines>>,
    /// The choices for the flow space of a STEP model
    /// ([`crate::flow_space`]), in the same history; `None` while nothing
    /// is marked.
    pub flow: Option<Arc<crate::flow_space::Flow>>,
}

impl Table {
    fn bytes(&self) -> usize {
        4 * self.facet_patch.len()
            + 80 * self.patches.len()
            + self.features.as_ref().map_or(0, |f| f.bytes())
    }

    /// The index of the patch called `name` (PATCH002 when none is).
    pub fn index(&self, name: &str) -> Result<usize, MeshError> {
        self.patches
            .iter()
            .position(|p| p.name == name)
            .ok_or_else(|| {
                let known: Vec<&str> = self.patches.iter().map(|p| p.name.as_str()).collect();
                err(
                    "PATCH002",
                    format!("no patch {name}; the model has {}", known.join(", ")),
                )
            })
    }

    /// Facets that patches named in `within` hold (all when `None`);
    /// PATCH002 for a name no patch has.
    pub fn allowed(&self, within: Option<&[String]>) -> Result<Vec<bool>, MeshError> {
        match within {
            None => Ok(vec![true; self.facet_patch.len()]),
            Some(names) => {
                let ids: BTreeSet<u32> = names
                    .iter()
                    .map(|n| self.index(n).map(|k| k as u32))
                    .collect::<Result<_, _>>()?;
                Ok(self.facet_patch.iter().map(|p| ids.contains(p)).collect())
            }
        }
    }

    /// The number of facets of each patch.
    pub fn counts(&self) -> Vec<usize> {
        let mut c = vec![0; self.patches.len()];
        for &p in self.facet_patch.iter() {
            if let Some(n) = c.get_mut(p as usize) {
                *n += 1;
            }
        }
        c
    }

    /// Where each patch of `self` is in `other`, by id.
    pub fn moves_to(&self, other: &Table) -> Vec<Option<u32>> {
        self.ids
            .iter()
            .map(|id| other.ids.iter().position(|o| o == id).map(|k| k as u32))
            .collect()
    }

    /// Drop the patches with no facets, keeping the order of the rest;
    /// their names.
    pub(crate) fn drop_empty(&mut self) -> Vec<String> {
        let count = self.counts();
        if count.iter().all(|&n| n > 0) {
            return Vec::new();
        }
        let mut index = vec![u32::MAX; self.patches.len()];
        let mut patches = Vec::new();
        let mut ids = Vec::new();
        let mut removed = Vec::new();
        for (q, (p, id)) in self.patches.drain(..).zip(self.ids.drain(..)).enumerate() {
            if count[q] == 0 {
                removed.push(p.name);
            } else {
                index[q] = patches.len() as u32;
                patches.push(p);
                ids.push(id);
            }
        }
        self.patches = patches;
        self.ids = ids;
        self.facet_patch = Arc::new(
            self.facet_patch
                .iter()
                .map(|&q| index[q as usize])
                .collect(),
        );
        removed
    }
}

/// What an edit changed.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Change {
    /// The tool that made it.
    pub tool: String,
    pub facets_changed: usize,
    /// Patches the edit created.
    pub created: Vec<String>,
    /// Patches that no longer exist (emptied, merged, cleared or renamed).
    pub removed: Vec<String>,
}

/// The patch editor of the open surface model: the table now, and the
/// tables before each edit.
#[derive(Clone, Debug)]
pub struct Editor {
    pub table: Table,
    /// The facets' geometry, found once.
    pub facets: Arc<Facets>,
    undo: Vec<Step>,
    /// The steps an undo took back, newest last; a new edit drops them
    /// (`prepare.redo`, the maintainer's card 7 of 2026-12-10).
    redo: Vec<Step>,
    next_id: u64,
    /// The looks of the patches the last undo or redo brought back, for
    /// [`crate::Session::show_patches`] to put back on the display.
    undone: Option<Vec<Look>>,
    /// Whether the last step was an undo: the looks of the patches it
    /// removed then go with the redo step, not the undo step.
    stepped_back: bool,
    /// The table's state: a number each edit makes new, which an undo or
    /// a redo brings back with the table.
    state: u64,
    next_state: u64,
    /// The state last written to the surface file.
    saved_state: u64,
    /// The unit of the model's numbers was set since the last save
    /// ([`crate::Session::set_unit`]).
    pub(crate) unit_changed: bool,
    /// The surface file the patches were last written to, or the one
    /// the model was opened from.
    pub saved_to: Option<std::path::PathBuf>,
    /// The flow space file last written or read, with what it held.
    pub(crate) flow_saved: Option<(std::path::PathBuf, murmel_mesh::flow_space::FlowFile)>,
    /// The surface as the shared feature-line crate holds it (edges with
    /// their turn), made the first time lines are worked on
    /// ([`crate::features`]).
    pub(crate) lines_surface: Option<Arc<mesh_features::Surface>>,
    /// The facets the table is of now, while [`crate::Session::show_patches`]
    /// has not put them in place: another resolution of a STEP model.
    arriving: Option<Facetting>,
}

/// An undo step: the tool, the table before it, and the looks on the
/// display of the patches it removed.
#[derive(Clone, Debug)]
struct Step {
    tool: String,
    table: Table,
    looks: Vec<Look>,
    state: u64,
    /// The facets `table` is of, when the step cut a STEP model again
    /// ([`crate::step`]).
    facets: Option<Facetting>,
}

/// The model as one resolution of its STEP file cuts it.
#[derive(Clone, Debug)]
pub(crate) struct Facetting {
    pub mesh: Arc<Mesh>,
    pub facets: Arc<Facets>,
}

impl Facetting {
    /// About how much memory it holds.
    fn bytes(&self) -> usize {
        // facets with their points, faces and links, and their geometry
        24 * self.mesh.points.len() + 160 * self.mesh.boundary.len()
    }
}

impl Step {
    fn bytes(&self) -> usize {
        self.table.bytes() + self.facets.as_ref().map_or(0, Facetting::bytes)
    }
}

/// How a patch looked on the display: hidden, isolated, its colour (set,
/// started from, switched off).
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    id: u64,
    hidden: bool,
    isolated: bool,
    color: Option<crate::Rgb>,
    start: Option<crate::Rgb>,
    off: bool,
}

impl Editor {
    /// The editor of `mesh`'s boundary, starting from the patches it has.
    pub fn new(mesh: &Mesh) -> Editor {
        let n = mesh.patches.len();
        let mut facet_patch = mesh.boundary_patch.clone();
        facet_patch.resize(mesh.boundary.len(), 0);
        let mut table = Table {
            patches: mesh.patches.clone(),
            ids: (0..n as u64).collect(),
            facet_patch: Arc::new(facet_patch),
            features: mesh.features.clone().map(Arc::new),
            flow: None,
        };
        // A file may give a facet no patch of its own (an index past the
        // table) or name patches no facet has: every facet gets one.
        if table.facet_patch.iter().any(|&p| p as usize >= n) {
            table
                .patches
                .push(patch(UNASSIGNED, PatchRole::Unspecified));
            table.ids.push(n as u64);
            let fixed = table
                .facet_patch
                .iter()
                .map(|&p| if (p as usize) < n { p } else { n as u32 })
                .collect();
            table.facet_patch = Arc::new(fixed);
        }
        table.drop_empty();
        let mut next_id = n as u64 + 1;
        crate::flow_space::opened(mesh, &mut table, &mut next_id);
        Editor {
            table,
            facets: Arc::new(Facets::of(mesh)),
            undo: Vec::new(),
            redo: Vec::new(),
            next_id,
            undone: None,
            stepped_back: false,
            state: 0,
            next_state: 0,
            saved_state: 0,
            unit_changed: false,
            saved_to: None,
            flow_saved: None,
            lines_surface: None,
            arriving: None,
        }
    }

    /// The steps `patch.undo` can take back, newest last.
    pub fn undo_steps(&self) -> Vec<&str> {
        self.undo.iter().map(|s| s.tool.as_str()).collect()
    }

    /// The steps `prepare.redo` can take again, the next one last.
    pub fn redo_steps(&self) -> Vec<&str> {
        self.redo.iter().map(|s| s.tool.as_str()).collect()
    }

    /// The table's state: a new number for each edit, brought back by an
    /// undo or a redo with its table (a cache key for the window).
    pub fn state(&self) -> u64 {
        self.state
    }

    /// Whether the patches changed since they were last written to the
    /// surface file (or since the model opened).
    pub fn unsaved(&self) -> bool {
        self.unit_changed || self.state != self.saved_state
    }

    /// The patches as they are now were written to `path`.
    pub fn mark_saved(&mut self, path: &std::path::Path) {
        self.saved_state = self.state;
        self.unit_changed = false;
        self.saved_to = Some(path.to_path_buf());
    }

    /// Facets that patches named in `within` hold (all when `None`);
    /// PATCH002 for a name no patch has.
    pub fn allowed(&self, within: Option<&[String]>) -> Result<Vec<bool>, MeshError> {
        self.table.allowed(within)
    }

    pub(crate) fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// Make `new` the table, remembering the one before as an undo step.
    /// A patch edit on a surface with feature lines finds them again
    /// (and proposes again when a proposal ran), as KoflCraft does when
    /// it runs `edge.propose` on the new patches: borders between patches
    /// are lines.
    pub(crate) fn commit(&mut self, tool: &str, mut new: Table) {
        if !Arc::ptr_eq(&new.facet_patch, &self.table.facet_patch)
            && let (Some(f), Some(surface)) = (&new.features, &self.lines_surface)
            && let Ok(again) = crate::features::again(surface, &new.facet_patch, f)
        {
            new.features = Some(Arc::new(again));
        }
        let old = std::mem::replace(&mut self.table, new);
        self.undo.push(Step {
            tool: tool.to_string(),
            table: old,
            looks: Vec::new(),
            state: self.state,
            facets: None,
        });
        self.next_state += 1;
        self.state = self.next_state;
        self.redo.clear();
        self.undone = None;
        self.stepped_back = false;
        while self.undo.len() > MAX_UNDO
            || (self.undo.len() > 1
                && self.undo.iter().map(Step::bytes).sum::<usize>() > MAX_UNDO_BYTES)
        {
            self.undo.remove(0);
        }
    }

    /// The table as it is now is where the undo steps start: a session
    /// put it there.
    pub(crate) fn forget_steps(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.saved_state = self.state;
    }

    /// Make `new`, a table of the facets `to`, the table: a STEP model
    /// cut at another resolution. [`crate::Session::show_patches`] puts
    /// the facets in place.
    pub(crate) fn commit_facets(&mut self, tool: &str, new: Table, to: Facetting) {
        self.lines_surface = None;
        self.commit(tool, new);
        self.arriving = Some(to);
    }

    /// Move the facets `chosen` into the patch `name`, made when it is
    /// new (with `role`, else the role its name suggests); `role` given
    /// sets it on an existing patch too. Patches left empty are dropped.
    /// PATCH004 when nothing is chosen or nothing changes.
    pub fn select(
        &mut self,
        tool: &str,
        chosen: &[usize],
        name: &str,
        role: Option<PatchRole>,
    ) -> Result<Change, MeshError> {
        check_name(name)?;
        if chosen.is_empty() {
            return Err(err("PATCH004", "the selection holds no facets"));
        }
        let mut t = self.table.clone();
        let mut created = Vec::new();
        let target = match t.patches.iter().position(|p| p.name == name) {
            Some(k) => k,
            None => {
                t.patches
                    .push(patch(name, role.unwrap_or_else(|| role_from_name(name))));
                t.ids.push(self.id());
                created.push(name.to_string());
                t.patches.len() - 1
            }
        };
        let role_changed = role.is_some_and(|r| t.patches[target].role != r);
        if let Some(r) = role {
            t.patches[target].role = r;
        }
        let mut fp = (*t.facet_patch).clone();
        let mut changed = 0;
        for &f in chosen {
            if let Some(p) = fp.get_mut(f)
                && *p != target as u32
            {
                *p = target as u32;
                changed += 1;
            }
        }
        if changed == 0 && !role_changed {
            return Err(err(
                "PATCH004",
                format!("every facet selected is in patch {name} already"),
            ));
        }
        t.facet_patch = Arc::new(fp);
        let removed = t.drop_empty();
        self.commit(tool, t);
        Ok(Change {
            tool: tool.into(),
            facets_changed: changed,
            created,
            removed,
        })
    }

    /// Rename a patch; the new name must be free (PATCH003).
    pub fn rename(&mut self, from: &str, to: &str) -> Result<Change, MeshError> {
        check_name(to)?;
        let k = self.table.index(from)?;
        if from == to {
            return Err(err(
                "PATCH004",
                format!("patch {from} has this name already"),
            ));
        }
        if self.table.patches.iter().any(|p| p.name == to) {
            return Err(err(
                "PATCH003",
                format!("patch {to} exists; patch.merge joins two patches"),
            ));
        }
        let mut t = self.table.clone();
        t.patches[k].name = to.to_string();
        self.commit("patch.rename", t);
        Ok(Change {
            tool: "patch.rename".into(),
            facets_changed: 0,
            created: vec![to.into()],
            removed: vec![from.into()],
        })
    }

    /// Set the role of a patch (PATCH004 when it has it already).
    pub fn set_role(&mut self, name: &str, role: PatchRole) -> Result<Change, MeshError> {
        let k = self.table.index(name)?;
        if self.table.patches[k].role == role {
            return Err(err(
                "PATCH004",
                format!("patch {name} has the role {} already", role.name()),
            ));
        }
        let mut t = self.table.clone();
        t.patches[k].role = role;
        self.commit("patch.set_role", t);
        Ok(Change {
            tool: "patch.set_role".into(),
            ..Change::default()
        })
    }

    /// Merge `names` into one patch called `into` (one of them, or a new
    /// name; the first's when `None`) at the place of the first, with
    /// `role` or the first's. PATCH003 when `into` names a patch not
    /// merged.
    pub fn merge(
        &mut self,
        names: &[String],
        into: Option<&str>,
        role: Option<PatchRole>,
    ) -> Result<Change, MeshError> {
        let Some(first_name) = names.first() else {
            return Err(err("PATCH007", "name at least one patch to merge"));
        };
        let into = into.unwrap_or(first_name);
        check_name(into)?;
        let picked: BTreeSet<usize> = names
            .iter()
            .map(|n| self.table.index(n))
            .collect::<Result<_, _>>()?;
        if let Some((_, p)) = self
            .table
            .patches
            .iter()
            .enumerate()
            .find(|(q, p)| p.name == into && !picked.contains(q))
        {
            return Err(err(
                "PATCH003",
                format!(
                    "patch {} exists and is not merged; add it to the patches merged",
                    p.name
                ),
            ));
        }
        let first = self.table.index(first_name)?;
        let role = role.unwrap_or(self.table.patches[first].role);
        let mut t = self.table.clone();
        let changed = self
            .table
            .facet_patch
            .iter()
            .filter(|&&q| picked.contains(&(q as usize)) && q as usize != first)
            .count();
        let same = changed == 0 && t.patches[first].role == role && t.patches[first].name == into;
        if same {
            return Err(err("PATCH004", "the merge changes nothing"));
        }
        let fp: Vec<u32> = t
            .facet_patch
            .iter()
            .map(|&q| {
                if picked.contains(&(q as usize)) {
                    first as u32
                } else {
                    q
                }
            })
            .collect();
        t.facet_patch = Arc::new(fp);
        let old_name = std::mem::replace(&mut t.patches[first].name, into.to_string());
        t.patches[first].role = role;
        // A patch of several solids, or renamed, came from no one solid.
        if picked.len() > 1 || old_name != into {
            t.patches[first].source_name = None;
        }
        let mut removed = t.drop_empty();
        let mut created = Vec::new();
        if old_name != into {
            removed.push(old_name);
            created.push(into.to_string());
        }
        self.commit("patch.merge", t);
        Ok(Change {
            tool: "patch.merge".into(),
            facets_changed: changed,
            created,
            removed,
        })
    }

    /// Give the facets of the patches `names` (every patch when `None`)
    /// back to the patch `unassigned` (role unspecified), which is made
    /// when it is not there; the patches are removed.
    pub fn clear(&mut self, names: Option<&[String]>) -> Result<Change, MeshError> {
        let picked: BTreeSet<usize> = match names {
            Some(n) => n
                .iter()
                .map(|n| self.table.index(n))
                .collect::<Result<_, _>>()?,
            None => (0..self.table.patches.len()).collect(),
        };
        let rest = self.table.patches.iter().position(|p| p.name == UNASSIGNED);
        let changed = self
            .table
            .facet_patch
            .iter()
            .filter(|&&q| picked.contains(&(q as usize)) && Some(q as usize) != rest)
            .count();
        if changed == 0 {
            return Err(err(
                "PATCH004",
                format!("the facets are in patch {UNASSIGNED} already"),
            ));
        }
        let chosen: Vec<usize> = (0..self.table.facet_patch.len())
            .filter(|&f| picked.contains(&(self.table.facet_patch[f] as usize)))
            .collect();
        let mut c = self.select(
            "patch.clear",
            &chosen,
            UNASSIGNED,
            Some(PatchRole::Unspecified),
        )?;
        c.tool = "patch.clear".into();
        Ok(c)
    }

    /// Give every facet of a patch with no role yet (role unspecified,
    /// the patch `unassigned` among them), or of the patches `from`, the
    /// patch `name` with `role`: "all the rest becomes walls".
    pub fn rest(
        &mut self,
        name: &str,
        role: PatchRole,
        from: Option<&[String]>,
    ) -> Result<Change, MeshError> {
        check_name(name)?;
        let picked: BTreeSet<usize> = match from {
            Some(n) => n
                .iter()
                .map(|n| self.table.index(n))
                .collect::<Result<_, _>>()?,
            None => self
                .table
                .patches
                .iter()
                .enumerate()
                .filter(|(_, p)| p.role == PatchRole::Unspecified && p.name != name)
                .map(|(q, _)| q)
                .collect(),
        };
        let chosen: Vec<usize> = (0..self.table.facet_patch.len())
            .filter(|&f| picked.contains(&(self.table.facet_patch[f] as usize)))
            .collect();
        if chosen.is_empty() {
            return Err(err(
                "PATCH004",
                "no facet is left without a role; every patch has one",
            ));
        }
        self.select("patch.rest", &chosen, name, Some(role))
    }

    /// Take a table read from a file (`patch.load`) as an undo step. The
    /// table must have one patch per facet; empty patches are dropped.
    pub fn load(
        &mut self,
        patches: Vec<Patch>,
        facet_patch: Vec<u32>,
    ) -> Result<Change, MeshError> {
        check_table(&patches, &facet_patch, self.table.facet_patch.len())?;
        // A patch of the same name keeps its id, so its colour stays.
        let ids = patches
            .iter()
            .map(|p| {
                self.table
                    .patches
                    .iter()
                    .position(|o| o.name == p.name)
                    .map(|k| self.table.ids[k])
            })
            .collect::<Vec<_>>();
        let ids = ids
            .into_iter()
            .map(|i| i.unwrap_or_else(|| self.id()))
            .collect();
        let changed = facet_patch
            .iter()
            .zip(self.table.facet_patch.iter())
            .filter(|&(&n, &o)| patches[n as usize].name != self.table.patches[o as usize].name)
            .count();
        let created = patches
            .iter()
            .filter(|p| self.table.index(&p.name).is_err())
            .map(|p| p.name.clone())
            .collect();
        let removed = self
            .table
            .patches
            .iter()
            .filter(|o| !patches.iter().any(|p| p.name == o.name))
            .map(|o| o.name.clone())
            .collect();
        let mut t = Table {
            patches,
            ids,
            facet_patch: Arc::new(facet_patch),
            features: self.table.features.clone(),
            flow: self.table.flow.clone(),
        };
        t.drop_empty();
        self.commit("patch.load", t);
        Ok(Change {
            tool: "patch.load".into(),
            facets_changed: changed,
            created,
            removed,
        })
    }

    /// Step back the last edit: the tool it was (PATCH006 when there is
    /// none).
    pub fn undo(&mut self) -> Result<String, MeshError> {
        let Some(step) = self.undo.pop() else {
            return Err(err("PATCH006", "there is no patch edit to undo"));
        };
        self.redo.push(Step {
            tool: step.tool.clone(),
            table: std::mem::replace(&mut self.table, step.table),
            looks: Vec::new(),
            state: std::mem::replace(&mut self.state, step.state),
            facets: None,
        });
        self.arriving = step.facets;
        self.undone = Some(step.looks);
        self.stepped_back = true;
        Ok(step.tool)
    }

    /// Take the last undone edit again: the tool it was (PATCH009 when
    /// there is none).
    pub fn redo(&mut self) -> Result<String, MeshError> {
        let Some(step) = self.redo.pop() else {
            return Err(err("PATCH009", "there is no undone patch edit to redo"));
        };
        self.undo.push(Step {
            tool: step.tool.clone(),
            table: std::mem::replace(&mut self.table, step.table),
            looks: Vec::new(),
            state: std::mem::replace(&mut self.state, step.state),
            facets: None,
        });
        self.arriving = step.facets;
        self.undone = Some(step.looks);
        self.stepped_back = false;
        Ok(step.tool)
    }
}

/// Check a table read from a file: as many entries as facets, every
/// index a patch, names valid and unique (PATCH001, PATCH003).
pub fn check_table(patches: &[Patch], facet_patch: &[u32], facets: usize) -> Result<(), MeshError> {
    if facet_patch.len() != facets {
        return Err(err(
            "PATCH001",
            format!(
                "the model has {facets} facets; the patches give {}",
                facet_patch.len()
            ),
        ));
    }
    let mut names = BTreeSet::new();
    for p in patches {
        check_name(&p.name)?;
        if !names.insert(p.name.as_str()) {
            return Err(err(
                "PATCH001",
                format!("patch {} is defined twice", p.name),
            ));
        }
    }
    if let Some((f, &p)) = facet_patch
        .iter()
        .enumerate()
        .find(|&(_, &p)| p as usize >= patches.len())
    {
        return Err(err(
            "PATCH001",
            format!(
                "facet {f} has patch index {p}; there are {} patches",
                patches.len()
            ),
        ));
    }
    Ok(())
}

// ---- the editor in the session --------------------------------------------

/// Where a selection starts: a facet by its index in the file, the facet
/// nearest a point, or the facet under a screen point (as `inspect.at`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Seed {
    Facet(usize),
    Point([f64; 3]),
    Ndc([f64; 2]),
}

/// Whether `mesh` is a surface model the editor can change: boundary
/// facets and no volume cells (an STL or a surface file; not the
/// overview of a blocked file, whose patches are the mesher's).
pub fn editable(m: &crate::OpenMesh) -> bool {
    m.mesh.cell_count() == 0 && m.overview.is_none() && !m.mesh.boundary.is_empty()
}

/// Put `moves[i]` in place of `Item::Patch(i)` in the display's hidden
/// and isolated items, colours (set, started from and switched off) and
/// selection, dropping the patches that
/// no longer exist.
fn remap(d: &mut crate::Display, moves: &[Option<u32>]) {
    use crate::Item;
    let to = |i: Item| match i {
        Item::Patch(p) => moves.get(p as usize).copied().flatten().map(Item::Patch),
        other => Some(other),
    };
    d.hidden = std::mem::take(&mut d.hidden)
        .into_iter()
        .filter_map(to)
        .collect();
    d.isolated = std::mem::take(&mut d.isolated)
        .into_iter()
        .filter_map(to)
        .collect();
    d.selection = std::mem::take(&mut d.selection)
        .into_iter()
        .filter_map(to)
        .collect();
    d.colors = std::mem::take(&mut d.colors)
        .into_iter()
        .filter_map(|(i, c)| to(i).map(|i| (i, c)))
        .collect();
    d.patch_colors = std::mem::take(&mut d.patch_colors)
        .into_iter()
        .filter_map(|(i, c)| to(i).map(|i| (i, c)))
        .collect();
    d.color_off = std::mem::take(&mut d.color_off)
        .into_iter()
        .filter_map(to)
        .collect();
}

impl Editor {
    /// The editor of the open model `m`, saved in the file it was read
    /// from where that keeps its patches.
    pub(crate) fn of(m: &crate::session::OpenMesh) -> Editor {
        let mut e = Editor::new(&m.mesh);
        if m.mesh.metadata.contains_key("murmelcraft_surface") {
            e.saved_to = Some(m.path.clone());
        }
        if let Some(f) = m.mesh.step.as_ref().and_then(|x| x.flow_file.as_ref()) {
            e.flow_saved = Some((m.path.clone(), (**f).clone()));
        }
        e
    }
}

impl crate::Session {
    /// The editor of the open surface model, made when it is first
    /// asked for: PATCH005 without one (no mesh, or a mesh of volume
    /// cells, whose patches are the mesher's).
    pub fn patch_editor(&mut self) -> Result<&mut Editor, MeshError> {
        let Some(m) = self.mesh.as_ref().filter(|m| editable(m)) else {
            return Err(err(
                "PATCH005",
                "patch edits need an open surface model (an STL, a STEP or a surface file); the open mesh has volume cells or no facets",
            ));
        };
        if self.patches.is_none() {
            self.patches = Some(Editor::of(m));
        }
        self.patches
            .as_mut()
            .ok_or_else(|| err("PATCH005", "no patch editor"))
    }

    /// The patches of the open mesh as the editor has them, or as the
    /// mesh gives them when it has no editor (a volume mesh, for the
    /// tools that only read): the table and the facets' geometry.
    pub fn patch_table(&self) -> Option<(Table, Arc<Facets>)> {
        let m = self.mesh.as_ref()?;
        match &self.patches {
            Some(e) => Some((e.table.clone(), e.facets.clone())),
            None => {
                let e = Editor::new(&m.mesh);
                Some((e.table, e.facets))
            }
        }
    }

    /// The facet a seed names on the open mesh, or PATCH007 (a facet
    /// past the last, a point that is not finite, a screen point over
    /// no facet).
    pub fn seed_facet(&self, seed: Seed) -> Result<usize, MeshError> {
        let Some(m) = &self.mesh else {
            return Err(err("PATCH005", "no mesh is open"));
        };
        let n = m.mesh.boundary.len();
        match seed {
            Seed::Facet(f) if f < n => Ok(f),
            Seed::Facet(f) => Err(err(
                "PATCH007",
                format!("facet {f} is not below the facet count {n}"),
            )),
            Seed::Point(p) if p.iter().all(|v| v.is_finite()) => nearest(&m.mesh, DVec3::from(p))
                .ok_or_else(|| err("PATCH007", "the model has no facets")),
            Seed::Point(_) => Err(err("PATCH007", "the point must be finite")),
            Seed::Ndc(ndc) => crate::pick::pick(&m.surface, &self.camera, ndc, self.aspect())
                .and_then(|h| m.mesh.face_boundary.get(h.face as usize).copied())
                .filter(|&b| b != murmel_mesh::NO_CELL && (b as usize) < n)
                .map(|b| b as usize)
                .ok_or_else(|| {
                    err(
                        "PATCH007",
                        "no facet of the model is under that screen point",
                    )
                }),
        }
    }

    /// The facets seen on screen whose centroid's screen point (-1..1,
    /// y up) `inside` takes: facing the camera and, with `visible_only`,
    /// not hidden behind another face (the ray through the centroid hits
    /// that facet first). The window's box and brush; sorted.
    pub fn on_screen(
        &self,
        inside: impl Fn([f64; 2]) -> bool,
        visible_only: bool,
    ) -> Result<Vec<usize>, MeshError> {
        let Some(m) = self.mesh.as_ref() else {
            return Err(err("PATCH005", "no mesh is open"));
        };
        let Some((_, facets)) = self.patch_table() else {
            return Err(err("PATCH005", "no mesh is open"));
        };
        let aspect = self.aspect();
        let project = self
            .camera
            .projector(m.surface.origin, m.surface.radius, aspect);
        let near = 1e-4 * facets.extent.max(1e-300);
        let mut out = Vec::new();
        for f in 0..facets.len() {
            let c = facets.centroids[f];
            let Some(ndc) = project(c.to_array()) else {
                continue;
            };
            if !inside(ndc) {
                continue;
            }
            let (_, dir) = self.camera.ray(ndc, aspect);
            if facets.normals[f].dot(dir) >= 0.0 {
                continue;
            }
            if visible_only {
                let hit = crate::pick::pick(&m.surface, &self.camera, ndc, aspect);
                let seen = hit.is_some_and(|h| {
                    m.mesh.face_boundary.get(h.face as usize).copied() == Some(f as u32)
                        || (DVec3::from(h.point) - c).length() <= near
                });
                if !seen {
                    continue;
                }
            }
            out.push(f);
        }
        Ok(out)
    }

    /// Show the editor's table: the open mesh takes its patches (a new
    /// model, so the surface is built again), and the display's patch
    /// items and those of the journal's steps follow each patch from
    /// `before`, the table they were made for.
    ///
    /// A patch an edit removes keeps its look (hidden, isolated, colour)
    /// in the edit's undo step, and gets it back when the edit is undone.
    pub fn show_patches(&mut self, before: &Table) {
        use crate::Item;
        let (Some(e), Some(m)) = (&mut self.patches, &mut self.mesh) else {
            return;
        };
        let moves = before.moves_to(&e.table);
        let d = &mut self.display;
        let looks: Vec<Look> = moves
            .iter()
            .enumerate()
            .filter(|(_, k)| k.is_none())
            .map(|(i, _)| {
                let item = Item::Patch(i as u32);
                Look {
                    id: before.ids[i],
                    hidden: d.hidden.contains(&item),
                    isolated: d.isolated.contains(&item),
                    color: d.colors.get(&item).copied(),
                    start: d.patch_colors.get(&item).copied(),
                    off: d.color_off.contains(&item),
                }
            })
            .collect();
        // The step cut a STEP model again: its other facets come in, and
        // the ones shown until now stay with the step that brings them back.
        let left = e.arriving.take().map(|to| {
            e.lines_surface = None;
            Facetting {
                mesh: std::mem::replace(&mut m.mesh, to.mesh),
                facets: std::mem::replace(&mut e.facets, to.facets),
            }
        });
        let mut mesh = (*m.mesh).clone();
        mesh.set_patches(e.table.patches.clone(), (*e.table.facet_patch).clone());
        m.mesh = Arc::new(mesh);
        if left.is_some() {
            crate::session::forget_cells(d, &m.mesh, None);
            let steps = self.journal.undo.iter_mut();
            for step in steps.chain(self.journal.redo.iter_mut()) {
                crate::session::forget_cells(&mut step.state.display, &m.mesh, None);
            }
            self.preview = None;
            self.clip_base = None;
        }
        if moves.iter().enumerate().any(|(i, k)| *k != Some(i as u32)) {
            remap(d, &moves);
            for step in self
                .journal
                .undo
                .iter_mut()
                .chain(self.journal.redo.iter_mut())
            {
                remap(&mut step.state.display, &moves);
            }
        }
        // The looks of the patches this step removed go with the step
        // that brings them back: the undo step of an edit or a redo, the
        // redo step of an undo.
        let keep = if e.stepped_back {
            e.redo.last_mut()
        } else {
            e.undo.last_mut()
        };
        if let Some(step) = keep {
            step.looks = looks;
            step.facets = left;
        }
        e.stepped_back = false;
        // An undo or a redo: the patches it brought back look as they did.
        if let Some(back) = e.undone.take() {
            for l in back {
                let Some(k) = e.table.ids.iter().position(|&id| id == l.id) else {
                    continue;
                };
                let item = Item::Patch(k as u32);
                if l.hidden {
                    d.hidden.insert(item);
                }
                if l.isolated {
                    d.isolated.insert(item);
                }
                if let Some(c) = l.color {
                    d.colors.insert(item, c);
                }
                if let Some(c) = l.start {
                    d.patch_colors.insert(item, c);
                }
                if l.off {
                    d.color_off.insert(item);
                }
            }
        }
        // A new patch takes the colour its name had, else a free one of
        // the palette; the model's patches are remembered by name, for
        // the volume mesh made of it.
        let mesh = m.mesh.clone();
        crate::patch_colors::fill_new(&mut d.patch_colors, &mesh, &self.tokens, &self.patch_memory);
        self.remember_patch_colors(None);
        self.redraw();
    }
}

// ---- what a patch is -----------------------------------------------------

/// The evidence of one patch (`patch.list`), as KoflCraft's
/// `koflcraft.patch-summary` gives it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PatchStats {
    pub name: String,
    pub role: PatchRole,
    /// The FoehnCraft boundary type a case would start from.
    pub foehncraft_type: Option<&'static str>,
    pub facets: usize,
    pub area: f64,
    /// Area-weighted mean normal; `None` when the normals cancel.
    pub normal: Option<[f64; 3]>,
    /// Largest angle between a facet's normal and the mean, degrees
    /// (0 for a plane).
    pub max_normal_deviation_deg: f64,
    /// Whether the patch is flat: every facet within the plane pick's
    /// default angle of the mean normal.
    pub planar: bool,
    /// `[min, max]` of the corners.
    pub bounds: Option<[[f64; 3]; 2]>,
    /// Pieces connected across shared edges.
    pub regions: usize,
    /// The patches that share an edge with this one.
    pub neighbours: Vec<String>,
}

/// The FoehnCraft boundary type of a role (KoflCraft
/// `PatchRole::foehncraft_type`).
pub fn foehncraft_type(role: PatchRole) -> Option<&'static str> {
    match role {
        PatchRole::Wall => Some("wall"),
        PatchRole::Inlet => Some("velocity-inlet"),
        PatchRole::Outlet => Some("static-pressure-outlet"),
        PatchRole::Symmetry => Some("symmetry"),
        PatchRole::Interface | PatchRole::Unspecified => None,
    }
}

/// The evidence of every patch of `table` on `mesh`.
pub fn stats(mesh: &Mesh, facets: &Facets, table: &Table) -> Vec<PatchStats> {
    let n = table.patches.len();
    let fp = &table.facet_patch;
    let mut count = vec![0usize; n];
    let mut area = vec![0.0; n];
    let mut sum = vec![DVec3::ZERO; n];
    let mut lo = vec![DVec3::splat(f64::INFINITY); n];
    let mut hi = vec![DVec3::splat(f64::NEG_INFINITY); n];
    let mut near = vec![BTreeSet::new(); n];
    for (f, &p) in fp.iter().enumerate() {
        let p = p as usize;
        count[p] += 1;
        area[p] += facets.areas[f];
        sum[p] += facets.normals[f] * facets.areas[f];
        for v in corners(mesh, f) {
            lo[p] = lo[p].min(v);
            hi[p] = hi[p].max(v);
        }
        for &m in facets.neighbours(f) {
            let q = fp[m as usize] as usize;
            if q != p {
                near[p].insert(q);
            }
        }
    }
    let mut deviation = vec![0.0f64; n];
    let mean: Vec<Option<DVec3>> = (0..n)
        .map(|p| {
            let l = sum[p].length();
            (l > 1e-9 * area[p] && l > 0.0).then(|| sum[p] / l)
        })
        .collect();
    for (f, &p) in fp.iter().enumerate() {
        let p = p as usize;
        if let Some(m) = mean[p]
            && facets.normals[f] != DVec3::ZERO
        {
            let a = facets.normals[f]
                .dot(m)
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            deviation[p] = deviation[p].max(a);
        }
    }
    let regions = regions_per_patch(facets, table);
    (0..n)
        .map(|p| PatchStats {
            name: table.patches[p].name.clone(),
            role: table.patches[p].role,
            foehncraft_type: foehncraft_type(table.patches[p].role),
            facets: count[p],
            area: area[p],
            normal: mean[p].map(|v| v.to_array()),
            max_normal_deviation_deg: deviation[p],
            planar: mean[p].is_some() && deviation[p] <= PLANE_ANGLE_DEG,
            bounds: (count[p] > 0).then(|| [lo[p].to_array(), hi[p].to_array()]),
            regions: regions[p],
            neighbours: near[p]
                .iter()
                .map(|&q| table.patches[q].name.clone())
                .collect(),
        })
        .collect()
}

/// The pieces of each patch connected across shared edges.
fn regions_per_patch(facets: &Facets, table: &Table) -> Vec<usize> {
    let fp = &table.facet_patch;
    let mut seen = vec![false; fp.len()];
    let mut regions = vec![0; table.patches.len()];
    for s in 0..fp.len() {
        if seen[s] {
            continue;
        }
        let p = fp[s];
        regions[p as usize] += 1;
        seen[s] = true;
        let mut stack = vec![s];
        while let Some(f) = stack.pop() {
            for &m in facets.neighbours(f) {
                let m = m as usize;
                if !seen[m] && fp[m] == p {
                    seen[m] = true;
                    stack.push(m);
                }
            }
        }
    }
    regions
}

// ---- KoflCraft's patch map and the STL with named solids -------------------

/// KoflCraft's `koflcraft.patch-map` 1.0 and 1.2, field for field (1.1
/// is for periodic pairs, which MurmelCraft does not set).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchMap {
    pub format: String,
    pub format_version: String,
    /// SHA-256 of the STL or STEP file the map belongs to.
    pub source_sha256: String,
    pub facet_count: usize,
    /// The resolution the faces of the STEP file were cut at (1.2),
    /// `None` for the normal one and for an STL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<Resolution>,
    pub patches: Vec<MapPatch>,
    /// The index into `patches` of every facet, in file order.
    pub facet_patch: Vec<usize>,
}

/// One patch of a map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPatch {
    pub name: String,
    pub role: PatchRole,
    /// The STL solid name the patch came from, when it differs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_name: Option<String>,
}

impl PatchMap {
    /// The map of `table`, for the STL with digest `sha256` whose facets
    /// are in `order` (facet `order[k]` of the table is the file's k-th).
    ///
    /// Of a STEP file, `resolution` is the one its faces were cut at when
    /// that is not the normal one ([`Resolution::unusual`]).
    pub fn of(
        table: &Table,
        sha256: &str,
        order: &[usize],
        resolution: Option<Resolution>,
    ) -> PatchMap {
        PatchMap {
            format: PATCH_MAP_FORMAT.into(),
            format_version: match resolution {
                Some(_) => PATCH_MAP_VERSION_RESOLUTION,
                None => PATCH_MAP_VERSION,
            }
            .into(),
            resolution,
            source_sha256: sha256.into(),
            facet_count: order.len(),
            patches: table
                .patches
                .iter()
                .map(|p| MapPatch {
                    name: p.name.clone(),
                    role: p.role,
                    source_name: p.source_name.clone(),
                })
                .collect(),
            facet_patch: order
                .iter()
                .map(|&f| table.facet_patch[f] as usize)
                .collect(),
        }
    }

    /// Read a map and check it belongs to a surface of `facets` facets
    /// with the SHA-256 `sha256` and gives every facet one patch, no
    /// patch empty (KoflCraft BC-06): the patches and the facet indices
    /// (PATCH001). `resolution` is the open STEP file's, as
    /// [`PatchMap::of`] takes it: a map names the facets of one resolution.
    pub fn parse(
        text: &str,
        sha256: &str,
        facets: usize,
        resolution: Option<Resolution>,
    ) -> Result<(Vec<Patch>, Vec<u32>), MeshError> {
        let map: PatchMap = serde_json::from_str(text)
            .map_err(|e| err("PATCH001", format!("not a KoflCraft patch map: {e}")))?;
        let known = [PATCH_MAP_VERSION, PATCH_MAP_VERSION_RESOLUTION];
        if map.format != PATCH_MAP_FORMAT || !known.contains(&map.format_version.as_str()) {
            return Err(err(
                "PATCH001",
                format!(
                    "expected format {PATCH_MAP_FORMAT} {PATCH_MAP_VERSION} or {PATCH_MAP_VERSION_RESOLUTION}, got {} {}",
                    map.format, map.format_version
                ),
            ));
        }
        if !map.source_sha256.eq_ignore_ascii_case(sha256) {
            return Err(err(
                "PATCH001",
                "the patch map belongs to another file (source_sha256 differs)",
            ));
        }
        if map.resolution != resolution {
            let words = |r: Option<Resolution>| r.unwrap_or_default().words();
            return Err(err(
                "PATCH001",
                format!(
                    "the patch map was made at the resolution {}, the model is open at {}: set that resolution first (step.set_resolution)",
                    words(map.resolution),
                    words(resolution)
                ),
            ));
        }
        if map.facet_count != facets {
            return Err(err(
                "PATCH001",
                format!(
                    "the model has {facets} facets; the map declares {}",
                    map.facet_count
                ),
            ));
        }
        let patches: Vec<Patch> = map
            .patches
            .iter()
            .map(|p| Patch {
                source_name: p.source_name.clone(),
                ..patch(&p.name, p.role)
            })
            .collect();
        let fp: Vec<u32> = map
            .facet_patch
            .iter()
            .map(|&p| u32::try_from(p).unwrap_or(u32::MAX))
            .collect();
        check_table(&patches, &fp, facets)?;
        let mut used = vec![false; patches.len()];
        for &p in &fp {
            used[p as usize] = true;
        }
        if let Some(k) = used.iter().position(|u| !u) {
            return Err(err(
                "PATCH001",
                format!("patch {} has no facets", patches[k].name),
            ));
        }
        Ok((patches, fp))
    }
}

/// An ASCII STL with one named solid per patch, the facets of each in
/// the file's order, and the order the facets were written in: what
/// KoflCraft's `patch.init` and any STL reader take. A polygon of more
/// than three corners is written as the fan of its triangles.
pub fn named_solids_stl(
    mesh: &Mesh,
    facets: &Facets,
    table: &Table,
    factor: f64,
) -> (String, Vec<usize>) {
    use std::fmt::Write as _;
    let mut out = String::new();
    let mut order = Vec::with_capacity(table.facet_patch.len());
    let fmt = |v: [f64; 3]| format!("{:e} {:e} {:e}", v[0], v[1], v[2]);
    for (k, p) in table.patches.iter().enumerate() {
        let _ = writeln!(out, "solid {}", p.name);
        for (f, &q) in table.facet_patch.iter().enumerate() {
            if q as usize != k {
                continue;
            }
            let nodes = mesh.boundary.get(f);
            if nodes.len() < 3 {
                continue;
            }
            let n = facets.normals[f].to_array();
            for t in 1..nodes.len() - 1 {
                order.push(f);
                let _ = writeln!(out, "  facet normal {}", fmt(n));
                let _ = writeln!(out, "    outer loop");
                for i in [nodes[0], nodes[t], nodes[t + 1]] {
                    let _ = writeln!(
                        out,
                        "      vertex {}",
                        fmt(mesh.points[i as usize].map(|x| x * factor))
                    );
                }
                let _ = writeln!(out, "    endloop");
                let _ = writeln!(out, "  endfacet");
            }
        }
        let _ = writeln!(out, "endsolid {}", p.name);
    }
    (out, order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use murmel_mesh::{NO_CELL, Polygons};

    /// A surface model without cells, as the STL reader gives it (the
    /// summary cache is private, so the fields are set one by one).
    #[allow(clippy::field_reassign_with_default)]
    pub(crate) fn surface(
        points: Vec<[f64; 3]>,
        tris: &[[u32; 3]],
        patches: Vec<Patch>,
        patch_of: Vec<u32>,
    ) -> Mesh {
        let mut boundary = Polygons::new();
        for t in tris {
            boundary.push(t.iter().copied());
        }
        let n = tris.len();
        let mut m = Mesh::default();
        m.points = points;
        m.boundary = boundary;
        m.boundary_patch = patch_of;
        m.boundary_owner = vec![NO_CELL; n];
        m.unique_faces = n;
        m.face_owner = vec![NO_CELL; n];
        m.face_neighbour = vec![NO_CELL; n];
        m.boundary_face_id = (0..n as u32).collect();
        m.face_boundary = (0..n as u32).collect();
        m.cell_faces = vec![0];
        m.patches = patches;
        m
    }

    /// The unit box, two triangles a side, sides in the order -x, +x,
    /// -y, +y, -z, +z; one patch `surface`.
    pub(crate) fn unit_box() -> Mesh {
        let p = |i: u32| [(i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64];
        let points = (0..8).map(p).collect();
        // Outward quads (corner ids by bits x, y, z).
        let quads = [
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ];
        let tris: Vec<[u32; 3]> = quads
            .iter()
            .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
            .collect();
        let n = tris.len();
        surface(
            points,
            &tris,
            vec![patch("surface", PatchRole::Unspecified)],
            vec![0; n],
        )
    }

    /// A closed cylinder of radius 1 and height 1 along z: `sides`
    /// segments around, the wall in `rings` rows of quads (two triangles
    /// each), each cap a fan around its centre. Facets: the wall first,
    /// then the bottom cap, then the top cap.
    pub(crate) fn cylinder(sides: u32, rings: u32) -> Mesh {
        let mut points = Vec::new();
        for r in 0..=rings {
            let z = r as f64 / rings as f64;
            for k in 0..sides {
                let a = 2.0 * std::f64::consts::PI * k as f64 / sides as f64;
                points.push([a.cos(), a.sin(), z]);
            }
        }
        let id = |r: u32, k: u32| r * sides + k % sides;
        let mut tris = Vec::new();
        for r in 0..rings {
            for k in 0..sides {
                let (a, b, c, d) = (id(r, k), id(r, k + 1), id(r + 1, k + 1), id(r + 1, k));
                tris.push([a, b, c]);
                tris.push([a, c, d]);
            }
        }
        let bottom = points.len() as u32;
        points.push([0.0, 0.0, 0.0]);
        let top = points.len() as u32;
        points.push([0.0, 0.0, 1.0]);
        for k in 0..sides {
            tris.push([bottom, id(0, k + 1), id(0, k)]);
        }
        for k in 0..sides {
            tris.push([top, id(rings, k), id(rings, k + 1)]);
        }
        let n = tris.len();
        surface(
            points,
            &tris,
            vec![patch("surface", PatchRole::Unspecified)],
            vec![0; n],
        )
    }

    fn all(m: &Mesh) -> Vec<bool> {
        vec![true; m.boundary.len()]
    }

    /// Invariant (the maintainer's smooth grow, 2026-11-29): a click on a
    /// fine pipe wall takes the whole wall and stops at the caps' rims
    /// (90 degrees), compared neighbour with neighbour; a turn limit
    /// splits the wall; facets not allowed stop it. Breaks if the grow
    /// compares with the seed (it would take only a strip of the wall),
    /// crosses the rim, or ignores the limit or the mask.
    #[test]
    fn smooth_grow_takes_a_pipe_wall_and_stops_at_its_rims() {
        let m = cylinder(64, 3);
        let f = Facets::of(&m);
        let wall = 64 * 2 * 3;
        let rule = GrowRule::new(None).unwrap();
        let g = grow(&f, 5, &rule, &all(&m));
        assert_eq!(g.len(), wall, "the whole wall, no cap");
        assert!(g.iter().all(|&k| k < wall));
        // From a cap: the cap only (its fan is flat, the rim is sharp).
        let cap = grow(&f, wall + 3, &rule, &all(&m));
        assert_eq!(cap.len(), 64);
        // Facets not allowed stop the walk.
        let mut mask = all(&m);
        for k in (0..wall).filter(|k| (k / 2) % 64 == 32) {
            mask[k] = false;
        }
        assert_eq!(grow(&f, 5, &rule, &mask).len(), wall - 6);
        // A feature angle below the pipe's 5.6 degrees per edge: one
        // ring segment pair only stays.
        let tight = GrowRule::new(Some(2.0)).unwrap();
        assert!(grow(&f, 5, &tight, &all(&m)).len() < 10);
        assert!(GrowRule::new(Some(200.0)).is_err());
    }

    /// Invariant: a pick by normal takes the facets facing a direction,
    /// all of them or only those connected to a seed; a box takes facets
    /// by centroid or by all corners. Breaks if the angle is measured the
    /// wrong way round, the seed's connection is ignored, or all_corners
    /// is ignored.
    #[test]
    fn pick_by_normal_and_box() {
        let m = cylinder(64, 3);
        let f = Facets::of(&m);
        let wall = 64 * 2 * 3;
        // +z: the top cap; -z: the bottom cap.
        let top = by_normal(&f, [0.0, 0.0, 2.0], None, None, &all(&m)).unwrap();
        assert_eq!(top, (wall + 64..wall + 128).collect::<Vec<_>>());
        // Facing +x within 30 degrees: a band of the wall, connected from
        // a seed in it, the same as without since the band is one piece.
        let x = by_normal(&f, [1.0, 0.0, 0.0], Some(30.0), None, &all(&m)).unwrap();
        assert!(!x.is_empty() && x.iter().all(|&k| k < wall));
        let seeded = by_normal(&f, [1.0, 0.0, 0.0], Some(30.0), Some(x[0]), &all(&m)).unwrap();
        assert_eq!(seeded, x);
        assert!(by_normal(&f, [0.0; 3], None, None, &all(&m)).is_err());
        // A box round the top rim: centroids of the top ring's wall and
        // the cap; with all corners only those whose corners are inside.
        let lo = [-2.0, -2.0, 0.9];
        let hi = [2.0, 2.0, 1.1];
        let by_c = in_box(&m, &f, lo, hi, false, &all(&m)).unwrap();
        assert!(by_c.iter().any(|&k| k >= wall + 64));
        let by_all = in_box(&m, &f, lo, hi, true, &all(&m)).unwrap();
        assert_eq!(by_all, (wall + 64..wall + 128).collect::<Vec<_>>());
        assert!(in_box(&m, &f, hi, lo, false, &all(&m)).is_err());
    }

    /// Invariant: on the unit box a plane pick from either facet of a
    /// side takes exactly that side's two facets. Breaks if the fill
    /// compares with the neighbour or ignores the plane distance (the
    /// whole box is connected), or the adjacency misses an edge.
    #[test]
    fn plane_pick_takes_one_side_of_a_box() {
        let m = unit_box();
        let g = Facets::of(&m);
        assert_eq!(g.extent, 1.0);
        let rule = PlaneRule::new(&g, None, None, None).unwrap();
        for side in 0..6 {
            for seed in [2 * side, 2 * side + 1] {
                assert_eq!(
                    plane_fill(&m, &g, seed, &rule, &all(&m)),
                    vec![2 * side, 2 * side + 1]
                );
            }
        }
        // Every facet of a closed box has three neighbours.
        assert!((0..12).all(|f| g.neighbours(f).len() == 3));
        assert!((g.areas.iter().sum::<f64>() - 6.0).abs() < 1e-12);
    }

    /// Invariant: on a finely tessellated cylinder the plane pick takes
    /// the cap clicked and not one wall facet, even at a wide angle; the
    /// cap is a fan of `sides` facets. Breaks if the angle is compared
    /// facet to neighbour (64 segments turn 5.6 degrees each, so a
    /// 30-degree neighbour rule walks round the wall) or the corners are
    /// not checked against the seed's plane.
    #[test]
    fn plane_pick_keeps_a_cylinder_wall_out() {
        let sides = 64;
        let m = cylinder(sides, 3);
        let g = Facets::of(&m);
        let wall = (2 * sides * 3) as usize;
        let bottom: Vec<usize> = (wall..wall + sides as usize).collect();
        let top: Vec<usize> = (wall + sides as usize..wall + 2 * sides as usize).collect();
        let rule = PlaneRule::new(&g, Some(30.0), None, None).unwrap();
        assert_eq!(plane_fill(&m, &g, wall + 5, &rule, &all(&m)), bottom);
        assert_eq!(
            plane_fill(&m, &g, wall + sides as usize + 7, &rule, &all(&m)),
            top
        );
        // A wall facet is flat with its twin only.
        let w = plane_fill(
            &m,
            &g,
            0,
            &PlaneRule::new(&g, None, None, None).unwrap(),
            &all(&m),
        );
        // One segment of the wall is a flat strip up its three rows.
        assert_eq!(w, vec![0, 1, 128, 129, 256, 257]);
        // Outward normals: the caps face -z and +z.
        assert!((g.normals[bottom[0]].z + 1.0).abs() < 1e-12);
        assert!((g.normals[top[0]].z - 1.0).abs() < 1e-12);
    }

    /// Invariant: `connected` off takes every facet of the seed's plane,
    /// also those it does not reach; `allowed` keeps others out. Breaks
    /// if the switch is ignored either way.
    #[test]
    fn plane_pick_connected_or_not() {
        // Two unit squares in z = 0 apart from each other.
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [3.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 1.0, 0.0],
            [3.0, 1.0, 0.0],
        ];
        let tris = [[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]];
        let m = surface(
            points,
            &tris,
            vec![patch("s", PatchRole::Unspecified)],
            vec![0; 4],
        );
        let g = Facets::of(&m);
        let on = PlaneRule::new(&g, None, None, None).unwrap();
        let off = PlaneRule::new(&g, None, None, Some(false)).unwrap();
        assert_eq!(plane_fill(&m, &g, 0, &on, &all(&m)), vec![0, 1]);
        assert_eq!(plane_fill(&m, &g, 0, &off, &all(&m)), vec![0, 1, 2, 3]);
        assert_eq!(
            plane_fill(&m, &g, 0, &off, &[true, false, true, true]),
            vec![0, 2, 3]
        );
        assert!(plane_fill(&m, &g, 0, &on, &[false; 4]).is_empty());
        assert_eq!(
            on_plane(&m, &g, [0.0; 3], [0.0, 0.0, 2.0], None, &all(&m)).unwrap(),
            vec![0, 1, 2, 3]
        );
        assert!(on_plane(&m, &g, [0.0; 3], [0.0; 3], None, &all(&m)).is_err());
        assert!(PlaneRule::new(&g, Some(31.0), None, None).is_err());
        assert!(PlaneRule::new(&g, None, Some(-1.0), None).is_err());
    }

    /// Invariant: the facet nearest a point is the one the point lies
    /// on or over. Breaks if distances go to centroids (a large facet's
    /// centroid can be farther than a small neighbour's).
    #[test]
    fn nearest_facet() {
        let m = unit_box();
        assert_eq!(
            nearest(&m, DVec3::new(-0.5, 0.2, 0.7)).map(|f| f / 2),
            Some(0)
        );
        assert_eq!(
            nearest(&m, DVec3::new(1.5, 0.5, 0.5)).map(|f| f / 2),
            Some(1)
        );
        assert_eq!(
            nearest(&m, DVec3::new(0.5, 0.5, 9.0)).map(|f| f / 2),
            Some(5)
        );
        let c = closest_on_triangle(DVec3::new(0.2, 0.2, 5.0), [DVec3::ZERO, DVec3::X, DVec3::Y]);
        assert!(c.distance(DVec3::new(0.2, 0.2, 0.0)) < 1e-12);
    }

    /// Invariant: the edits keep one patch per facet, drop emptied
    /// patches, keep each patch's id through a rename, and undo walks
    /// back every step. Breaks if an index goes stale after a patch is
    /// dropped, or undo restores the wrong table.
    #[test]
    fn edits_and_undo() {
        let m = unit_box();
        let mut e = Editor::new(&m);
        let g = e.facets.clone();
        let rule = PlaneRule::new(&g, None, None, None).unwrap();
        let start = e.table.clone();
        let inlet = plane_fill(&m, &g, 0, &rule, &e.allowed(None).unwrap());
        let c = e
            .select("patch.select_plane", &inlet, "inlet", None)
            .unwrap();
        assert_eq!(
            (c.facets_changed, c.created.as_slice()),
            (2, &["inlet".to_string()][..])
        );
        assert_eq!(e.table.patches[1].role, PatchRole::Inlet);
        // The same pick again changes nothing.
        assert_eq!(
            e.select("patch.select_plane", &inlet, "inlet", None)
                .unwrap_err()
                .code,
            "PATCH004"
        );
        let outlet = plane_fill(&m, &g, 2, &rule, &e.allowed(None).unwrap());
        e.select("patch.select_plane", &outlet, "outlet", None)
            .unwrap();
        let id = e.table.ids[2];
        e.rename("outlet", "outlet_main").unwrap();
        assert_eq!(e.table.ids[2], id);
        assert_eq!(
            e.rename("inlet", "outlet_main").unwrap_err().code,
            "PATCH003"
        );
        assert_eq!(e.rename("inlet", "bad name").unwrap_err().code, "PATCH003");
        let c = e.rest(REST_NAME, PatchRole::Wall, None).unwrap();
        assert_eq!(c.facets_changed, 8);
        assert_eq!(c.removed, vec!["surface".to_string()]);
        let names: Vec<&str> = e.table.patches.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["inlet", "outlet_main", "walls"]);
        assert_eq!(e.table.counts(), vec![2, 2, 8]);
        assert_eq!(
            e.rest(REST_NAME, PatchRole::Wall, None).unwrap_err().code,
            "PATCH004"
        );
        // Merge two into a new name, then clear it.
        let c = e
            .merge(&["inlet".into(), "outlet_main".into()], Some("ports"), None)
            .unwrap();
        assert_eq!(
            (c.facets_changed, c.created.clone()),
            (2, vec!["ports".to_string()])
        );
        assert_eq!(e.table.counts(), vec![4, 8]);
        assert_eq!(e.table.patches[0].role, PatchRole::Inlet);
        e.clear(Some(&["ports".into()])).unwrap();
        let names: Vec<&str> = e.table.patches.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["walls", UNASSIGNED]);
        assert_eq!(
            e.clear(Some(&[UNASSIGNED.into()])).unwrap_err().code,
            "PATCH004"
        );
        e.clear(None).unwrap();
        assert_eq!(e.table.patches.len(), 1);
        e.set_role(UNASSIGNED, PatchRole::Wall).unwrap();
        assert_eq!(
            e.set_role(UNASSIGNED, PatchRole::Wall).unwrap_err().code,
            "PATCH004"
        );
        let steps = e.undo_steps().len();
        assert_eq!(steps, 8);
        for _ in 0..steps {
            e.undo().unwrap();
        }
        assert_eq!(e.table, start);
        assert_eq!(e.undo().unwrap_err().code, "PATCH006");
    }

    /// Invariant: KoflCraft's map reads back what it was written from,
    /// and a map of another STL, another facet count, a bad index or an
    /// empty patch is refused (KoflCraft BC-06). Breaks if a field name
    /// of the format changes (KoflCraft reads with deny_unknown_fields).
    #[test]
    fn patch_map_round_trip_and_checks() {
        let m = unit_box();
        let mut e = Editor::new(&m);
        e.select("t", &[0, 1], "inlet", None).unwrap();
        let order: Vec<usize> = (0..12).collect();
        let map = PatchMap::of(&e.table, "ab12", &order, None);
        let text = serde_json::to_string_pretty(&map).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            [
                "facet_count",
                "facet_patch",
                "format",
                "format_version",
                "patches",
                "source_sha256"
            ]
        );
        assert_eq!(
            v["patches"][1],
            serde_json::json!({"name": "inlet", "role": "inlet"})
        );
        let (p, fp) = PatchMap::parse(&text, "AB12", 12, None).unwrap();
        assert_eq!(p, e.table.patches);
        assert_eq!(fp, *e.table.facet_patch);
        assert_eq!(
            PatchMap::parse(&text, "cd34", 12, None).unwrap_err().code,
            "PATCH001"
        );
        assert_eq!(
            PatchMap::parse(&text, "ab12", 13, None).unwrap_err().code,
            "PATCH001"
        );
        let mut bad = map.clone();
        bad.facet_patch[0] = 7;
        let t = serde_json::to_string(&bad).unwrap();
        assert_eq!(
            PatchMap::parse(&t, "ab12", 12, None).unwrap_err().code,
            "PATCH001"
        );
        let mut empty = map.clone();
        empty.patches.push(MapPatch {
            name: "spare".into(),
            role: PatchRole::Wall,
            source_name: None,
        });
        let t = serde_json::to_string(&empty).unwrap();
        assert_eq!(
            PatchMap::parse(&t, "ab12", 12, None).unwrap_err().code,
            "PATCH001"
        );
        assert_eq!(
            PatchMap::parse("{}", "ab12", 12, None).unwrap_err().code,
            "PATCH001"
        );
    }

    /// Invariant: the named-solid STL lists each patch once with its
    /// facets, and the order it returns is the facets it wrote. Breaks
    /// if a facet is written twice or under another solid.
    #[test]
    fn named_solids() {
        let m = unit_box();
        let mut e = Editor::new(&m);
        e.select("t", &[4, 5], "inlet", None).unwrap();
        let (text, order) = named_solids_stl(&m, &e.facets, &e.table, 1.0);
        let solids: Vec<&str> = text.lines().filter(|l| l.starts_with("solid ")).collect();
        assert_eq!(solids, ["solid surface", "solid inlet"]);
        assert_eq!(text.matches("endsolid").count(), 2);
        assert_eq!(text.matches("facet normal").count(), 12);
        assert_eq!(order, vec![0, 1, 2, 3, 6, 7, 8, 9, 10, 11, 4, 5]);
    }

    /// Invariant: names follow FoehnCraft's rule, roles come from names
    /// as in KoflCraft, and the default name is the first free one.
    #[test]
    fn names_and_roles() {
        assert!(check_name("inlet_main-2").is_ok());
        for bad in ["", "in let", "inlet/x", "ü", &"x".repeat(65)] {
            assert_eq!(check_name(bad).unwrap_err().code, "PATCH003", "{bad:?}");
        }
        assert_eq!(role_from_name("Inlet_branch"), PatchRole::Inlet);
        assert_eq!(role_from_name("side_walls"), PatchRole::Wall);
        assert_eq!(role_from_name("symmetry"), PatchRole::Symmetry);
        assert_eq!(role_from_name("lid"), PatchRole::Unspecified);
        let ps = vec![
            patch("inlet", PatchRole::Inlet),
            patch("inlet_2", PatchRole::Inlet),
        ];
        assert_eq!(next_name(&ps, PatchRole::Inlet), "inlet_3");
        assert_eq!(next_name(&ps, PatchRole::Outlet), "outlet");
        assert_eq!(next_name(&ps, PatchRole::Wall), "walls");
    }

    /// Invariant: a patch's evidence gives its facets, area, mean normal,
    /// planarity, pieces and neighbours. Breaks if the regions count or
    /// the neighbours across edges go wrong.
    #[test]
    fn patch_evidence() {
        let m = unit_box();
        let mut e = Editor::new(&m);
        // -x and +x sides together: two pieces, not planar.
        e.select("t", &[0, 1, 2, 3], "ends", None).unwrap();
        let s = stats(&m, &e.facets, &e.table);
        assert_eq!(s[1].name, "ends");
        assert_eq!((s[1].facets, s[1].regions), (4, 2));
        assert!((s[1].area - 2.0).abs() < 1e-12);
        assert!(s[1].normal.is_none(), "opposite normals cancel");
        assert!(!s[1].planar);
        assert_eq!(s[1].neighbours, vec!["surface".to_string()]);
        assert_eq!(s[0].regions, 1);
        e.select("t", &[0, 1], "inlet", None).unwrap();
        let s = stats(&m, &e.facets, &e.table);
        let inlet = s.iter().find(|p| p.name == "inlet").unwrap();
        assert!(inlet.planar && inlet.max_normal_deviation_deg < 1e-9);
        assert_eq!(inlet.normal, Some([-1.0, 0.0, 0.0]));
        assert_eq!(inlet.bounds, Some([[0.0; 3], [0.0, 1.0, 1.0]]));
        assert_eq!(inlet.foehncraft_type, Some("velocity-inlet"));
    }
}
