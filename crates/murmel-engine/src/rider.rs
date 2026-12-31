//! The object in front of the ride along a streamline (`ride.object`, the
//! maintainer's cards of 2026-12-30): a small jet, a propeller plane, a
//! paper plane, a dart or a submarine (`assets/riders`, ours), or a STEP
//! or STL file of your own.
//!
//! - It flies at the place the ride has come to, its nose along the way,
//!   and leans into the bends, also while the horizon stays level.
//! - It is only for show: it is not picked, measured, cut or part of Fit,
//!   gives no result and throws no shadow.
//! - Its measure is the passage: the ball round it takes [`BALL`] of the
//!   passage width, times [`Rider::size`]; where the passage is narrow it
//!   gets smaller, so that no part of it reaches a wall, and as small as
//!   it takes to stay ahead of the eye ([`Rider::radius`]).
//! - A file of your own needs to say which way its nose points and which
//!   way is up. The window asks once; `riders/riders.toml` in the settings
//!   folder keeps the answer, and files put into that folder are offered.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::look::{Material, Preset};
use crate::ride::View;
use crate::session::Session;
use crate::theme::{Rgb, RiderTokens};

/// The radius of the ball round the object, in passage widths.
pub const BALL: f64 = 0.2;
/// The share of the room to the nearest wall that ball takes at most.
pub const WALL_SHARE: f64 = 0.9;
/// The share of the way to the eye it takes at most.
const EYE_SHARE: f64 = 0.6;
/// [`Rider::size`] and its limits.
pub const MIN_SIZE: f64 = 0.2;
pub const MAX_SIZE: f64 = 4.0;
/// The most triangles a file of your own may have.
pub const MAX_TRIANGLES: usize = 500_000;
/// The folder of your own objects in the settings folder, and what is
/// known about them in it.
pub const FOLDER: &str = "riders";
pub const FILE: &str = "riders.toml";
/// The files the list keeps.
const KEEP: usize = 20;

/// The objects MurmelCraft brings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Jet,
    PropellerPlane,
    PaperPlane,
    Dart,
    Submarine,
}

impl Shape {
    pub const ALL: [Shape; 5] = [
        Shape::Jet,
        Shape::PropellerPlane,
        Shape::PaperPlane,
        Shape::Dart,
        Shape::Submarine,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Shape::Jet => "jet",
            Shape::PropellerPlane => "propeller_plane",
            Shape::PaperPlane => "paper_plane",
            Shape::Dart => "dart",
            Shape::Submarine => "submarine",
        }
    }

    fn stl(self) -> &'static [u8] {
        match self {
            Shape::Jet => include_bytes!("../../../assets/riders/jet.stl"),
            Shape::PropellerPlane => include_bytes!("../../../assets/riders/propeller-plane.stl"),
            Shape::PaperPlane => include_bytes!("../../../assets/riders/paper-plane.stl"),
            Shape::Dart => include_bytes!("../../../assets/riders/dart.stl"),
            Shape::Submarine => include_bytes!("../../../assets/riders/submarine.stl"),
        }
    }

    fn color(self, t: &RiderTokens) -> Rgb {
        match self {
            Shape::Jet => t.jet,
            Shape::PropellerPlane => t.propeller_plane,
            Shape::PaperPlane => t.paper_plane,
            Shape::Dart => t.dart,
            Shape::Submarine => t.submarine,
        }
    }

    /// What it is made of unless you say.
    fn material(self) -> Material {
        match self {
            Shape::Jet => Material {
                metallic: 0.9,
                roughness: 0.3,
                ..Preset::Satin.material()
            },
            Shape::PaperPlane => Preset::Matte.material(),
            Shape::PropellerPlane | Shape::Dart | Shape::Submarine => Preset::Plastic.material(),
        }
    }

    /// Its triangles, read once. `None` only for a broken asset, which the
    /// tests refuse.
    fn model(self) -> Option<Arc<Model>> {
        static MODELS: [OnceLock<Option<Arc<Model>>>; 5] = [const { OnceLock::new() }; 5];
        MODELS[self as usize]
            .get_or_init(|| {
                let mesh = murmel_mesh::stl::read_stl_bytes(self.stl()).ok()?;
                let shape = crate::geometry::shape_of(&mesh, Path::new(self.key()));
                Model::new(&shape, Axis::PosX, Axis::PosZ)
                    .ok()
                    .map(Arc::new)
            })
            .clone()
    }
}

/// A direction of a file's coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Axis {
    #[serde(rename = "+x")]
    PosX,
    #[serde(rename = "-x")]
    NegX,
    #[serde(rename = "+y")]
    PosY,
    #[serde(rename = "-y")]
    NegY,
    #[serde(rename = "+z")]
    PosZ,
    #[serde(rename = "-z")]
    NegZ,
}

impl Axis {
    pub const ALL: [Axis; 6] = [
        Axis::PosX,
        Axis::NegX,
        Axis::PosY,
        Axis::NegY,
        Axis::PosZ,
        Axis::NegZ,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Axis::PosX => "+x",
            Axis::NegX => "-x",
            Axis::PosY => "+y",
            Axis::NegY => "-y",
            Axis::PosZ => "+z",
            Axis::NegZ => "-z",
        }
    }

    pub fn vector(self) -> DVec3 {
        match self {
            Axis::PosX => DVec3::X,
            Axis::NegX => DVec3::NEG_X,
            Axis::PosY => DVec3::Y,
            Axis::NegY => DVec3::NEG_Y,
            Axis::PosZ => DVec3::Z,
            Axis::NegZ => DVec3::NEG_Z,
        }
    }

    /// Whether both lie along one line.
    pub fn along(self, o: Axis) -> bool {
        self.vector().dot(o.vector()).abs() > 0.5
    }

    /// A way up for a nose along `self`: Z, else Y.
    pub fn up(self) -> Axis {
        if self.along(Axis::PosZ) {
            Axis::PosY
        } else {
            Axis::PosZ
        }
    }
}

/// A file of your own as the object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    /// An STL or a STEP file, or any other mesh MurmelCraft reads.
    pub path: PathBuf,
    /// Which way its nose points, and which way is up.
    pub nose: Axis,
    pub top: Axis,
}

impl Own {
    pub fn name(&self) -> String {
        self.path.file_stem().map_or_else(
            || self.path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    /// The file at `path`, read as `shape`: its nose along its longest
    /// side.
    fn guessed(path: &Path, shape: &crate::geometry::Shape) -> Own {
        let b = shape.bounds;
        let long = |k: usize| b.max[k] - b.min[k];
        let nose = if long(0) >= long(1) && long(0) >= long(2) {
            Axis::PosX
        } else if long(1) >= long(2) {
            Axis::PosY
        } else {
            Axis::PosZ
        };
        Own {
            path: path.to_path_buf(),
            nose,
            top: nose.up(),
        }
    }
}

/// The object of a ride ([`crate::ride::Ride::object`]); each value can be
/// your default ([`crate::defaults::Kind::RideObject`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rider {
    pub shown: bool,
    /// The object, unless `own` names a file (and while that file cannot
    /// be read).
    pub shape: Shape,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<Own>,
    /// Its size, as a factor on what suits the passage.
    pub size: f64,
    /// Its colour; `None`: the object's own, or the material's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    /// What it is made of; `None`: as the object comes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<Preset>,
}

impl Default for Rider {
    fn default() -> Self {
        Rider {
            shown: true,
            shape: Shape::Jet,
            own: None,
            size: 1.0,
            color: None,
            material: None,
        }
    }
}

/// The values of [`Rider`] by name.
pub const KEYS: [&str; 6] = ["shown", "shape", "own", "size", "color", "material"];

impl Rider {
    /// Why a value is out of range, or `None`.
    pub fn problem(&self) -> Option<String> {
        if !(MIN_SIZE..=MAX_SIZE).contains(&self.size) {
            return Some(format!(
                "size {} is outside {MIN_SIZE} to {MAX_SIZE}",
                self.size
            ));
        }
        self.own.as_ref().filter(|o| o.nose.along(o.top)).map(|o| {
            format!(
                "the nose {} and the top {} lie along one line",
                o.nose.key(),
                o.top.key()
            )
        })
    }

    /// The radius of the ball round the object: with `width` the passage's,
    /// `clear` the room to the nearest wall there and `eye` how far the eye
    /// is away.
    pub fn radius(&self, width: f64, clear: f64, eye: f64) -> f64 {
        (self.size * BALL * width)
            .min(WALL_SHARE * clear)
            .min(EYE_SHARE * eye)
    }

    /// What it is drawn with, its colour set.
    fn look(&self, own: bool, tokens: &RiderTokens) -> Material {
        let made = self.material.map_or_else(
            || {
                if own {
                    Preset::Satin.material()
                } else {
                    self.shape.material()
                }
            },
            Preset::material,
        );
        let plain = if own {
            tokens.own
        } else {
            self.shape.color(tokens)
        };
        Material {
            color: Some(self.color.or(made.color).unwrap_or(plain)),
            ..made
        }
    }
}

/// An object's triangles, ready to place: the middle of its box at the
/// origin, its nose along X and its top along Z, the ball round it of
/// radius 1.
#[derive(Debug)]
pub struct Model {
    /// One of its own for every model read: what the GPU holds.
    pub id: u64,
    /// Three corners to a triangle, with the face's normal at each.
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Its length along the nose.
    pub length: f64,
}

impl Model {
    /// The triangles of `shape`, its nose and its top pointing as given.
    pub fn new(shape: &crate::geometry::Shape, nose: Axis, top: Axis) -> Result<Model, String> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if nose.along(top) {
            return Err("its nose and its top lie along one line".into());
        }
        let n = shape.triangles.len();
        if n == 0 {
            return Err("nothing to draw".into());
        }
        if n > MAX_TRIANGLES {
            return Err(format!(
                "{n} triangles are too many for the object of a ride; the most are {MAX_TRIANGLES}"
            ));
        }
        let (x, z) = (nose.vector(), top.vector());
        let y = z.cross(x);
        let turned = |p: [f64; 3]| {
            let p = DVec3::from(p);
            DVec3::new(p.dot(x), p.dot(y), p.dot(z))
        };
        let points: Vec<DVec3> = shape
            .triangles
            .iter()
            .flatten()
            .map(|p| turned(*p))
            .collect();
        if points.iter().any(|p| !p.is_finite()) {
            return Err("it has points that are no numbers".into());
        }
        let lo = points.iter().copied().fold(points[0], DVec3::min);
        let hi = points.iter().copied().fold(points[0], DVec3::max);
        let middle = 0.5 * (lo + hi);
        let reach = points
            .iter()
            .map(|p| p.distance(middle))
            .fold(0.0, f64::max);
        if reach <= 0.0 {
            return Err("it has no size".into());
        }
        Ok(Model {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            positions: points
                .iter()
                .map(|p| ((*p - middle) / reach).as_vec3().into())
                .collect(),
            normals: (0..n)
                .flat_map(|k| {
                    let v = shape.normals.get(k).copied().unwrap_or([0.0, 0.0, 1.0]);
                    [turned(v).as_vec3().into(); 3]
                })
                .collect(),
            length: (hi.x - lo.x) / reach,
        })
    }
}

/// The object where it is drawn now ([`Session::rider_drawn`]).
#[derive(Clone, Debug)]
pub struct RiderDraw {
    pub model: Arc<Model>,
    /// Its middle, and where its X (the nose), Y (to the left) and Z (up)
    /// go, as unit vectors.
    pub at: [f64; 3],
    pub axes: [[f64; 3]; 3],
    /// What its coordinates are multiplied by: the radius of its ball.
    pub scale: f64,
    /// Its material, with its colour.
    pub material: Material,
}

impl RiderDraw {
    /// Changes with anything that changes the picture.
    pub fn key(&self) -> impl std::fmt::Debug + use<> {
        (self.model.id, self.at, self.axes, self.scale, self.material)
    }
}

/// The file read last for the object, and what came of it, for as long as
/// it is the object: turning it another way does not read it again.
#[derive(Clone, Debug)]
pub(crate) struct OwnRead {
    path: PathBuf,
    shape: Result<Arc<crate::geometry::Shape>, String>,
    model: Option<(Own, Result<Arc<Model>, String>)>,
}

impl OwnRead {
    fn of(path: &Path) -> OwnRead {
        OwnRead {
            path: path.to_path_buf(),
            shape: crate::geometry::read_shape(path)
                .map(Arc::new)
                .map_err(|e| format!("{}: {}", path.display(), e.message)),
            model: None,
        }
    }

    /// Its model turned as `own` says.
    fn model(&self, own: &Own) -> Option<&Result<Arc<Model>, String>> {
        self.model.as_ref().filter(|(o, _)| o == own).map(|m| &m.1)
    }
}

impl Session {
    /// Make the model of the object's own file when it is another one than
    /// the last.
    pub fn rider_read(&mut self) {
        let Some(own) = self
            .display
            .ride
            .as_ref()
            .and_then(|r| r.object.own.clone())
        else {
            return;
        };
        let read = self.rider_shape(&own.path);
        if read.model(&own).is_none() {
            let model = read.shape.clone().and_then(|shape| {
                Model::new(&shape, own.nose, own.top)
                    .map(Arc::new)
                    .map_err(|m| format!("{}: {m}", own.path.display()))
            });
            read.model = Some((own, model));
        }
    }

    /// The file at `path`, read unless it is the one read last.
    fn rider_shape(&mut self, path: &Path) -> &mut OwnRead {
        let kept = self.ride_own.take().filter(|r| r.path == path);
        self.ride_own
            .insert(kept.unwrap_or_else(|| OwnRead::of(path)))
    }

    /// Why the object's own file is not drawn, or `None`.
    pub fn rider_problem(&self) -> Option<&str> {
        let own = self.display.ride.as_ref()?.object.own.as_ref()?;
        let model = self.ride_own.as_ref()?.model(own)?;
        model.as_ref().err().map(String::as_str)
    }

    /// The object as it is drawn now: during a ride seen from behind.
    pub fn rider_drawn(&self) -> Option<RiderDraw> {
        let (riding, way) = (self.riding.as_ref()?, self.ride_kept.as_ref()?);
        let ride = self.display.ride.as_ref()?;
        let o = &ride.object;
        if !o.shown || ride.how.view == View::Nose {
            return None;
        }
        let own = o
            .own
            .as_ref()
            .and_then(|own| self.ride_own.as_ref()?.model(own)?.as_ref().ok().cloned());
        let is_own = own.is_some();
        let model = own.or_else(|| o.shape.model())?;
        let share = way.timeline.at(riding.time).share;
        let (at, axes) = way.path.object(share);
        let eye = self.camera.eye().distance(at);
        Some(RiderDraw {
            model,
            at: at.into(),
            axes: axes.map(Into::into),
            scale: o.radius(way.path.width, way.path.clear(share), eye),
            material: o.look(is_own, &self.tokens.rider),
        })
    }

    /// Where your own objects are kept, if anywhere (the window's settings
    /// folder; scripts and agents leave it as it is).
    fn riders_dir(&self) -> Option<PathBuf> {
        self.recent_dir().map(|d| d.join(FOLDER))
    }

    /// The file at `path` as the object, read afresh: its nose and its top
    /// as you said before, else a guess (`true`): the nose along its
    /// longest side.
    pub fn rider_file(&mut self, path: &Path) -> Result<(Own, bool), String> {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let known = self
            .config_dir
            .as_deref()
            .map(|d| load(&d.join(FOLDER)))
            .unwrap_or_default()
            .into_iter()
            .find(|o| o.path == path && !o.nose.along(o.top));
        self.ride_own = None;
        let shape = self.rider_shape(&path).shape.clone()?;
        Ok(match known {
            Some(o) => (o, false),
            None => (Own::guessed(&path, &shape), true),
        })
    }

    /// Keep the nose and the top said for a file. A list that cannot be
    /// written is left as it was: it is a convenience.
    pub fn note_rider(&self, own: &Own) {
        let Some(dir) = self.riders_dir() else {
            return;
        };
        let mut own = own.clone();
        own.path = std::path::absolute(&own.path).unwrap_or(own.path);
        let mut all = load(&dir);
        all.retain(|o| o.path != own.path);
        all.insert(0, own);
        all.truncate(KEEP);
        let _ = save(&dir, &all);
    }

    /// The files offered as objects: those said before and those lying in
    /// the folder, by name. None is read for it.
    pub fn rider_files(&self) -> Vec<PathBuf> {
        let Some(dir) = self.config_dir.as_deref().map(|d| d.join(FOLDER)) else {
            return Vec::new();
        };
        let lying = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| murmel_mesh::stl::is_stl(p) || crate::geometry::is_step(p));
        let mut all: Vec<PathBuf> = load(&dir)
            .into_iter()
            .map(|o| o.path)
            .filter(|p| p.is_file())
            .chain(lying)
            .collect();
        all.sort_by_key(|p| (p.file_name().map(|n| n.to_ascii_lowercase()), p.clone()));
        all.dedup();
        all
    }
}

#[derive(Default, Serialize, Deserialize)]
struct List {
    #[serde(default)]
    objects: Vec<Own>,
}

fn load(dir: &Path) -> Vec<Own> {
    std::fs::read_to_string(dir.join(FILE))
        .ok()
        .and_then(|t| toml::from_str::<List>(&t).ok())
        .map(|l| l.objects)
        .unwrap_or_default()
}

fn save(dir: &Path, objects: &[Own]) -> Result<(), String> {
    let text = toml::to_string_pretty(&List {
        objects: objects.to_vec(),
    })
    .map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(FILE), text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: each object that comes with MurmelCraft reads, lies in
    /// its ball of radius 1 with its middle at the origin, and flies nose
    /// first: the half ahead of the middle is the slimmer one (all five
    /// have their wings or fins behind). Breaks when an asset is written
    /// turned round or to another scale; the render test shows one of them.
    #[test]
    fn the_five_objects_fly_nose_first() {
        for s in Shape::ALL {
            let m = s.model().unwrap_or_else(|| panic!("{} reads", s.key()));
            let far = |k: usize, ahead: bool| {
                m.positions
                    .iter()
                    .filter(|p| (p[0] > 0.0) == ahead)
                    .map(|p| p[k].abs())
                    .fold(0.0f32, f32::max)
            };
            let ball = m
                .positions
                .iter()
                .map(|p| glam::Vec3::from(*p).length())
                .fold(0.0f32, f32::max);
            assert!((ball - 1.0).abs() < 1e-5, "{}: {ball}", s.key());
            assert!(
                m.length > 1.0 && m.length <= 2.0,
                "{}: {}",
                s.key(),
                m.length
            );
            if s != Shape::PropellerPlane && s != Shape::Submarine {
                assert!(far(1, true) < far(1, false), "{}", s.key());
            }
            assert_eq!(m.positions.len(), m.normals.len());
        }
    }

    /// Invariant: a file with its nose along -Y and its top along +X comes
    /// out with the nose along +X and the top along +Z, not mirrored.
    /// Breaks when the third axis is taken the wrong way round, which no
    /// picture of a symmetric plane shows.
    #[test]
    fn a_file_is_turned_and_not_mirrored() {
        // A flat arrow: its tip at -y, one corner higher (+x) and one to
        // the side (+z).
        let tri = [[0.0, -3.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 1.0]];
        let shape = crate::geometry::Shape {
            name: String::new(),
            triangles: vec![tri],
            normals: vec![[1.0, 0.0, 0.0]],
            features: Vec::new(),
            bounds: murmel_mesh::Bounds::empty(),
            cells: 0,
            faces: 1,
            patches: Vec::new(),
            missing: None,
            unit: murmel_mesh::units::Units::default(),
        };
        let m = Model::new(&shape, Axis::NegY, Axis::PosX).unwrap();
        let p = |k: usize| glam::Vec3::from(m.positions[k]);
        assert!(p(0).x > p(1).x && p(0).x > p(2).x, "the tip leads");
        assert!(p(1).z > p(0).z, "+x of the file is up");
        assert_eq!(m.normals[0], [0.0, 0.0, 1.0]);
        // The turn keeps the hand: the triple product of the corners about
        // the first one, with the normal, keeps its sign.
        let was = {
            let v = |k: usize| glam::Vec3::from(tri[k].map(|x| x as f32));
            (v(1) - v(0)).cross(v(2) - v(0)).x
        };
        let is = (p(1) - p(0)).cross(p(2) - p(0)).z;
        assert!(was * is > 0.0, "{was} {is}");
        assert!(Model::new(&shape, Axis::PosX, Axis::NegX).is_err());
    }
}
