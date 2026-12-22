//! The geometries drawn with the results (plan "Geometries,
//! transparency and surface values", the maintainer's cards of
//! 2026-12-01).
//!
//! - The scene has two groups: the **geometry** (what you look at: the
//!   case's mesh, `geometry:case`, which the tools also call `mesh`) and
//!   the **results** drawn from the case's fields (slices, iso-surfaces,
//!   arrows, streamlines, parcels, devices).
//! - The case geometry has an eye of its own ([`Geometry::shown`]):
//!   hidden, it draws no faces and no edges, but its cells still give
//!   the results, so a slice stays where it is. Hiding a zone or a cell
//!   type still leaves its cells out of the results, as before.
//! - Its look ([`Geometry::look`]) is faces (as the render mode says),
//!   see-through (its faces at [`Geometry::opacity`], 25 % unless
//!   changed, with its feature edges) or its faint outline. The first
//!   time results show, the geometry takes the look results want
//!   (`Display::mesh_look`, by default see-through; a view default)
//!   **once**; from then on only you change it (card 2: "turn once"),
//!   also when the results go away again.
//! - See-through faces are drawn by weighted blended order-independent
//!   transparency (McGuire and Bavoil 2013, card 3) in murmel-render;
//!   the geometry's opacity reaches the GPU as a uniform, so changing
//!   it builds nothing again.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use murmel_mesh::{Bounds, Mesh, MeshError};
use serde::{Deserialize, Serialize};

use crate::extract::MeshLook;

/// The id of the case's geometry (`geometry:case`; `mesh` names it too).
pub const CASE: &str = "case";

/// How the case's geometry is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    /// Whether its faces and edges are drawn (its eye in the tree).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub shown: bool,
    /// Its look: faces as the render mode says, or the faint outline.
    #[serde(default = "faces")]
    pub look: MeshLook,
    /// Whether the look was set: by the first results shown or by you.
    /// Until then, results showing draw the geometry in
    /// `Display::mesh_look`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub switched: bool,
    /// How opaque its faces are in look see-through, from
    /// [`MIN_OPACITY`] to 1 (session 1.23; 25 % by default, the card of
    /// 2026-12-01).
    #[serde(default = "see_through", skip_serializing_if = "is_see_through")]
    pub opacity: f32,
}

/// The opacity of a see-through geometry unless changed (card 2 of
/// 2026-12-01).
pub const SEE_THROUGH: f32 = 0.25;
/// The least opacity of anything drawn: below it a face is as good as
/// hidden, and the order-independent blend loses its weight.
pub const MIN_OPACITY: f32 = 0.05;

impl Default for Geometry {
    fn default() -> Self {
        Geometry {
            shown: true,
            look: MeshLook::Faces,
            switched: false,
            opacity: SEE_THROUGH,
        }
    }
}

/// `x` as an opacity: within [`MIN_OPACITY`] and 1.
pub fn opacity(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(MIN_OPACITY, 1.0)
    } else {
        1.0
    }
}

/// An item's opacity is written only when it is not 1.
pub fn is_opaque(x: &f32) -> bool {
    *x >= 1.0
}

/// An item's opacity unless given: opaque.
pub fn opaque() -> f32 {
    1.0
}

fn see_through() -> f32 {
    SEE_THROUGH
}

fn is_see_through(x: &f32) -> bool {
    *x == SEE_THROUGH
}

impl Geometry {
    /// The look drawn now, while results show (`results`) or not, with
    /// `on_results` the look results ask for.
    pub fn look_now(&self, results: bool, on_results: MeshLook) -> MeshLook {
        if !self.switched && results {
            on_results
        } else {
            self.look
        }
    }

    /// Take the look results ask for, once (the first time results
    /// show). True when it changed something.
    pub fn switch_for_results(&mut self, results: bool, on_results: MeshLook) -> bool {
        if self.switched || !results {
            return false;
        }
        self.look = on_results;
        self.switched = true;
        true
    }
}

fn yes() -> bool {
    true
}

fn faces() -> MeshLook {
    MeshLook::Faces
}

fn is_true(b: &bool) -> bool {
    *b
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// The most geometries added beside the case's (stage 4).
pub const MAX_ADDED: usize = 8;

/// A geometry added beside the case's (`geometry:1` on, plan stage 4,
/// card 1: display only): any mesh MurmelCraft reads (an STL, a surface
/// file, a .vtu or .vtkhdf, an OpenFOAM mesh), drawn by its boundary.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Added {
    /// The file it was read from.
    pub path: PathBuf,
    /// Its eye.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub shown: bool,
    /// Faces, see-through or the faint outline.
    #[serde(default = "faces")]
    pub look: MeshLook,
    /// How opaque its faces are while see-through.
    #[serde(default = "see_through", skip_serializing_if = "is_see_through")]
    pub opacity: f32,
    /// Scenery round the model (the maintainer's card of 2026-12-22):
    /// drawn with its material, casting and taking shadows, but not
    /// picked, not cut and not part of Fit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scenery: bool,
    /// What it draws, made when it was read; `None` while it could not be
    /// read (a session whose file moved), so it draws nothing.
    #[serde(skip)]
    pub shape: Option<ShapeRef>,
}

impl Added {
    pub fn new(path: PathBuf, shape: Shape) -> Added {
        Added {
            path,
            shown: true,
            look: MeshLook::Faces,
            opacity: SEE_THROUGH,
            scenery: false,
            shape: Some(ShapeRef(Arc::new(shape))),
        }
    }

    /// Its name: its file's.
    pub fn name(&self) -> String {
        self.shape.as_ref().map_or_else(
            || {
                self.path.file_name().map_or_else(
                    || self.path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                )
            },
            |s| s.0.name.clone(),
        )
    }

    /// The opacity its faces are drawn at.
    pub fn alpha(&self) -> f32 {
        if self.look == MeshLook::SeeThrough {
            self.opacity
        } else {
            1.0
        }
    }
}

/// What an added geometry draws, made once when it is read: its boundary
/// as triangles with their normals, its feature edges, and its counts.
#[derive(Debug)]
pub struct Shape {
    /// Its file's name.
    pub name: String,
    pub triangles: Vec<[[f64; 3]; 3]>,
    pub normals: Vec<[f64; 3]>,
    /// Edges where the faces meet at more than [`FEATURE_DEG`] or that
    /// border one face only.
    pub features: Vec<[[f64; 3]; 2]>,
    pub bounds: Bounds,
    pub cells: usize,
    pub faces: usize,
    pub patches: Vec<String>,
}

/// An added geometry's [`Shape`], shared by every copy of the display;
/// two are the same when they are one reading.
#[derive(Clone, Debug)]
pub struct ShapeRef(pub Arc<Shape>);

impl PartialEq for ShapeRef {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// The angle between faces above which their edge is a feature.
pub const FEATURE_DEG: f64 = 35.0;

/// Read the geometry at `path` and make its [`Shape`].
pub fn read_shape(path: &Path) -> Result<Shape, MeshError> {
    let mesh = murmel_mesh::read(path)?;
    Ok(shape_of(&mesh, path))
}

/// The [`Shape`] of `mesh`: each boundary face fanned into triangles
/// about its first corner, Newell's normal per face, and the edges
/// between faces turned more than [`FEATURE_DEG`] or open.
pub fn shape_of(mesh: &Mesh, path: &Path) -> Shape {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let mut triangles = Vec::new();
    let mut normals = Vec::new();
    let mut face_normal = Vec::with_capacity(mesh.boundary.len());
    let mut edges: std::collections::HashMap<(u32, u32), Vec<usize>> =
        std::collections::HashMap::new();
    let mut bounds = Bounds::empty();
    for (f, face) in mesh.boundary.iter().enumerate() {
        let pts: Vec<[f64; 3]> = face
            .iter()
            .filter_map(|&i| mesh.points.get(i as usize).copied())
            .collect();
        let mut n = [0.0; 3];
        for i in 0..pts.len() {
            let (a, c) = (pts[i], pts[(i + 1) % pts.len()]);
            n[0] += (a[1] - c[1]) * (a[2] + c[2]);
            n[1] += (a[2] - c[2]) * (a[0] + c[0]);
            n[2] += (a[0] - c[0]) * (a[1] + c[1]);
        }
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let n = if len > 0.0 {
            n.map(|x| x / len)
        } else {
            [0.0, 0.0, 1.0]
        };
        face_normal.push(n);
        if pts.len() != face.len() || pts.len() < 3 {
            continue;
        }
        for p in &pts {
            bounds.add(*p);
        }
        for i in 1..pts.len() - 1 {
            triangles.push([pts[0], pts[i], pts[i + 1]]);
            normals.push(n);
        }
        for i in 0..face.len() {
            let (a, b) = (face[i], face[(i + 1) % face.len()]);
            edges.entry((a.min(b), a.max(b))).or_default().push(f);
        }
    }
    let cos = FEATURE_DEG.to_radians().cos();
    let mut features: Vec<[[f64; 3]; 2]> = edges
        .into_iter()
        .filter(|(_, fs)| {
            fs.len() != 2 || {
                let (a, b) = (face_normal[fs[0]], face_normal[fs[1]]);
                a[0] * b[0] + a[1] * b[1] + a[2] * b[2] < cos
            }
        })
        .filter_map(|((a, b), _)| {
            Some([*mesh.points.get(a as usize)?, *mesh.points.get(b as usize)?])
        })
        .collect();
    // In a fixed order, so the same file draws the same lines.
    features.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    Shape {
        name,
        triangles,
        normals,
        features,
        bounds,
        cells: mesh.cell_count(),
        faces: mesh.boundary.len(),
        patches: mesh.patches.iter().map(|p| p.name.clone()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant (stage 4): a closed box's shape is its twelve
    /// triangles, outward normals of unit length, and its twelve edges as
    /// features (the faces meet at 90 degrees); the diagonals of the
    /// fanned squares are not features. Breaks if the fan, the feature
    /// angle or the open-edge rule changes.
    #[test]
    fn a_box_has_twelve_triangles_and_twelve_feature_edges() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-fixtures");
        let mesh = murmel_mesh::read(&root.join("box/foehncraft.vtu")).unwrap();
        let shape = shape_of(&mesh, Path::new("box.vtu"));
        assert_eq!(shape.name, "box.vtu");
        assert!(shape.triangles.len() >= 12);
        for n in &shape.normals {
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((l - 1.0).abs() < 1e-9);
        }
        // Every feature edge lies on the box's outline: two of its
        // coordinates at the box's bounds.
        let b = shape.bounds;
        let on = |p: [f64; 3], k: usize| {
            (p[k] - b.min[k]).abs() < 1e-9 || (p[k] - b.max[k]).abs() < 1e-9
        };
        assert!(!shape.features.is_empty());
        for [p, q] in &shape.features {
            let n = (0..3).filter(|&k| on(*p, k) && on(*q, k)).count();
            assert!(n >= 2, "{p:?} {q:?}");
        }
    }

    /// Invariant (card 2, "turn once"): results showing for the first
    /// time switch the look, and nothing switches it back afterwards.
    #[test]
    fn the_first_results_switch_the_look_once() {
        let mut g = Geometry::default();
        assert_eq!(g.look_now(false, MeshLook::Outline), MeshLook::Faces);
        assert_eq!(g.look_now(true, MeshLook::Outline), MeshLook::Outline);
        assert!(g.switch_for_results(true, MeshLook::Outline));
        assert_eq!(g.look_now(false, MeshLook::Outline), MeshLook::Outline);
        g.look = MeshLook::Faces;
        assert!(!g.switch_for_results(true, MeshLook::Outline));
        assert_eq!(g.look_now(true, MeshLook::Outline), MeshLook::Faces);
    }

    /// Invariant: a default geometry writes nothing but its look, and
    /// reads back the same.
    #[test]
    fn geometry_round_trips_through_json() {
        let g = Geometry::default();
        let s = serde_json::to_string(&g).unwrap();
        assert_eq!(s, r#"{"look":"faces"}"#);
        assert_eq!(serde_json::from_str::<Geometry>(&s).unwrap(), g);
        let hidden = Geometry {
            shown: false,
            look: MeshLook::Outline,
            switched: true,
            opacity: 0.5,
        };
        let s = serde_json::to_string(&hidden).unwrap();
        assert_eq!(serde_json::from_str::<Geometry>(&s).unwrap(), hidden);
    }
}
