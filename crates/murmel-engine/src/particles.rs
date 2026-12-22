//! The particles of an SPH run ([`murmel_mesh::particles`]) shown in the
//! viewport, alone or together with the open mesh (a run coupled to the
//! finite volume solver).
//!
//! - **Not part of the surface.** Millions of particles are drawn on the
//!   GPU, each as one triangle whose fragments are ray cast to a sphere
//!   (`murmel-render`, `particles.wgsl`), so they are no triangles of the
//!   mesh's [`crate::surface::Surface`] as the spray parcels are, and a
//!   change of their look never builds that surface again. They need no
//!   mesh.
//! - **What is uploaded.** Four numbers a particle, its place and its
//!   field's value ([`Instances`]), made again only when the file, the
//!   filter or the field changes. The size, the colour map, the range,
//!   the slab and the clip planes are uniforms.
//! - **Size.** A particle's radius is half the particle spacing times the
//!   scale: at scale 1 neighbours of an undisturbed fluid touch.
//! - **Which.** The fluid, the walls or both, one body when asked for,
//!   and within the slab: a slice of particles between two planes, which
//!   works without a mesh. With a mesh, its clip planes that cut results
//!   and its cutouts take whole particles away.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use murmel_mesh::particles::{NO_VALUE, Particles as File};
use murmel_mesh::{Bounds, Component, MeshError, par};
use serde::{Deserialize, Serialize};

use crate::field::{FieldChoice, FieldStyle, RangeMode};
use crate::theme::Rgb;

/// The largest scale factor.
pub const MAX_SCALE: f64 = 100.0;
/// The fields particles are coloured by when they open, the first the
/// file has; else its first field.
const DEFAULT_FIELDS: [&str; 2] = ["velocity", "pressure"];
/// Particles a thread takes at least.
const GRAIN: usize = 1 << 15;

/// Which kinds of particles are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Show {
    #[default]
    Fluid,
    Wall,
    All,
}

impl Show {
    pub const ALL: [Show; 3] = [Show::Fluid, Show::Wall, Show::All];

    pub fn key(self) -> &'static str {
        match self {
            Show::Fluid => "fluid",
            Show::Wall => "wall",
            Show::All => "all",
        }
    }

    fn keeps(self, kind: u8) -> bool {
        match self {
            Show::Fluid => kind != 1,
            Show::Wall => kind == 1,
            Show::All => true,
        }
    }
}

/// A slice of particles: those whose centre lies within half the
/// thickness of the plane `normal · x = at`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slab {
    /// A unit vector.
    pub normal: [f64; 3],
    pub at: f64,
    pub thickness: f64,
}

impl Slab {
    /// The two planes that cut the rest away, `n · x + d > 0`.
    fn planes(&self) -> [([f64; 3], f64); 2] {
        let half = 0.5 * self.thickness;
        [
            (self.normal, -(self.at + half)),
            (self.normal.map(|x| -x), self.at - half),
        ]
    }

    fn keeps(&self, p: [f64; 3]) -> bool {
        self.planes().iter().all(|(n, d)| dot(*n, p) + d <= 0.0)
    }

    /// Whether the numbers make a slab.
    pub fn valid(&self) -> bool {
        self.normal.iter().all(|x| x.is_finite())
            && (dot(self.normal, self.normal) - 1.0).abs() < 1e-6
            && self.at.is_finite()
            && self.thickness.is_finite()
            && self.thickness > 0.0
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn yes() -> bool {
    true
}

fn one() -> f64 {
    1.0
}

/// How the particles are drawn (`particles.set`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleView {
    pub path: PathBuf,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub show: Show,
    /// Only the particles of this body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<u32>,
    /// The field they are coloured by; `None`: one colour.
    #[serde(default)]
    pub color: Option<FieldChoice>,
    #[serde(default = "one")]
    pub scale: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slab: Option<Slab>,
    /// The colour map; `None` as the field colouring chooses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<String>,
    #[serde(default)]
    pub reverse: bool,
    /// Field: every particle of the file; shown: those drawn (the clip
    /// planes aside); symmetric; fixed.
    #[serde(default)]
    pub range: RangeMode,
}

impl ParticleView {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            enabled: true,
            show: Show::Fluid,
            body: None,
            color: None,
            scale: 1.0,
            slab: None,
            map: None,
            reverse: false,
            range: RangeMode::Field,
        }
    }

    pub fn default_color(f: &File) -> Option<FieldChoice> {
        DEFAULT_FIELDS
            .iter()
            .find_map(|n| f.column(n))
            .or(f.columns.first())
            .map(|c| FieldChoice {
                name: c.name.clone(),
                component: Component::Magnitude,
            })
    }

    /// Whether the numbers can be drawn (a session file is typed by
    /// hand at times).
    pub fn valid(&self) -> bool {
        self.scale.is_finite()
            && self.scale > 0.0
            && self.scale <= MAX_SCALE
            && self.slab.is_none_or(|s| s.valid())
    }

    /// The style their colours and colour bar take.
    pub fn style(&self) -> FieldStyle {
        FieldStyle {
            map: self.map.clone(),
            reverse: self.reverse,
            range: self.range,
            ..Default::default()
        }
    }
}

/// What the GPU holds: for each particle that passes the filters its
/// place about the file's origin and its field's value
/// ([`NO_VALUE`] without one).
#[derive(Debug)]
pub struct Instances {
    /// Another number for other contents, so the renderer uploads once.
    pub id: u64,
    pub items: Vec<[f32; 4]>,
}

type Range = Option<(f64, f64)>;

/// The open particles: their file, settings and what is drawn of them.
#[derive(Clone, Debug)]
pub struct Particles {
    pub file: Arc<File>,
    view: ParticleView,
    /// The values of the colour field and their range over the file.
    values: Option<(FieldChoice, Arc<Vec<f32>>, Range)>,
    instances: Arc<Instances>,
    /// The step shown has no particle file: none are drawn, the settings
    /// wait for the next.
    absent: bool,
    /// How many are drawn within the slab, and their values' range.
    shown: (usize, Range),
}

/// What the renderer needs for one frame.
#[derive(Clone, Debug)]
pub struct ParticleDraw {
    pub instances: Arc<Instances>,
    /// Added to the instances' places to draw them.
    pub shift: [f32; 3],
    pub radius: f32,
    /// The colour map, its direction and range; `None`: `solid`.
    pub paint: Option<(&'static str, bool, [f32; 2])>,
    pub solid: [f32; 3],
    /// The colour of a particle without a value.
    pub none: [f32; 3],
    /// Planes that take particles away where `n · x + d > 0`: the clip
    /// planes, then the slab's.
    pub planes: Vec<[f32; 4]>,
    /// The corners of the box of the particles, as drawn.
    pub corners: [[f32; 3]; 2],
}

fn joined(a: Range, b: Range) -> Range {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
        (a, b) => a.or(b),
    }
}

fn widened(r: Range, x: f32) -> Range {
    if x == NO_VALUE {
        return r;
    }
    let x = f64::from(x);
    Some(r.map_or((x, x), |(a, b)| (a.min(x), b.max(x))))
}

/// Read the values of `choice` of every particle, and their range.
fn read(f: &File, choice: &FieldChoice) -> Result<(Vec<f32>, Range), MeshError> {
    let v = f.scalar(&choice.name, choice.component)?;
    let r = par::map(v.len(), GRAIN, |r| {
        v[r].iter().fold(None, |a, x| widened(a, *x))
    })
    .into_iter()
    .fold(None, joined);
    Ok((v, r))
}

impl Particles {
    /// The particles of `file` drawn as `view` says. A colour field the
    /// file lacks falls back to its default, so the next step of a run
    /// that dropped a field still shows.
    pub fn new(file: File, mut view: ParticleView) -> Result<Self, MeshError> {
        view.path.clone_from(&file.path);
        if view
            .color
            .as_ref()
            .is_some_and(|c| file.column(&c.name).is_none())
        {
            view.color = ParticleView::default_color(&file);
        }
        let mut p = Particles {
            file: Arc::new(file),
            values: None,
            instances: Arc::new(Instances {
                id: 0,
                items: Vec::new(),
            }),
            absent: false,
            shown: (0, None),
            view: ParticleView::new(PathBuf::new()),
        };
        p.build(view, true)?;
        Ok(p)
    }

    /// Draw none, keeping the settings: a step of a time series without
    /// a particle file.
    pub fn empty(&mut self) {
        self.absent = true;
        self.instances = Arc::new(Instances {
            id: 0,
            items: Vec::new(),
        });
        self.shown = (0, None);
    }

    pub fn view(&self) -> &ParticleView {
        &self.view
    }

    /// Draw them as `view` says; its path stays that of the file open.
    /// On an error (the field cannot be read) nothing changes.
    pub fn set(&mut self, mut view: ParticleView) -> Result<(), MeshError> {
        view.path.clone_from(&self.view.path);
        self.build(view, false)
    }

    fn build(&mut self, view: ParticleView, fresh: bool) -> Result<(), MeshError> {
        let old = &self.view;
        let recolor = fresh || view.color != old.color;
        let refilter = recolor || view.show != old.show || view.body != old.body;
        let recount = refilter || view.slab != old.slab;
        if recolor {
            self.values = match &view.color {
                Some(c) => {
                    let (v, r) = read(&self.file, c)?;
                    Some((c.clone(), Arc::new(v), r))
                }
                None => None,
            };
        }
        self.view = view;
        if refilter {
            static NEXT: AtomicU64 = AtomicU64::new(1);
            self.instances = Arc::new(Instances {
                id: NEXT.fetch_add(1, Ordering::Relaxed),
                items: self.filtered(),
            });
        }
        if recount {
            self.shown = self.counted();
        }
        Ok(())
    }

    /// The particles that pass the kind and body filters.
    fn filtered(&self) -> Vec<[f32; 4]> {
        if self.absent {
            return Vec::new();
        }
        let f = &*self.file;
        let v = &self.view;
        let values = self.values.as_ref().map(|x| x.1.as_slice());
        let kind = f.kind.as_deref();
        let body = v.body.and_then(|b| f.body.as_deref().map(|of| (b, of)));
        let parts = par::map(f.len(), GRAIN, |r| {
            let mut out = Vec::with_capacity(r.len());
            for i in r {
                let p = f.points[i];
                if v.show.keeps(kind.map_or(0, |k| k[i]))
                    && body.is_none_or(|(b, of)| of[i] == b)
                    && p.iter().all(|x| x.is_finite())
                {
                    out.push([p[0], p[1], p[2], values.map_or(NO_VALUE, |v| v[i])]);
                }
            }
            out
        });
        if parts.len() == 1 {
            return parts.into_iter().next().unwrap_or_default();
        }
        parts.concat()
    }

    /// How many of them the slab keeps, and the range of their values.
    fn counted(&self) -> (usize, Range) {
        let items = &self.instances.items;
        let o = self.file.origin;
        let slab = self.view.slab;
        par::map(items.len(), GRAIN, |r| {
            items[r].iter().fold((0, None), |(n, range), q| {
                let at = || std::array::from_fn(|k| f64::from(q[k]) + o[k]);
                if slab.is_none_or(|s| s.keeps(at())) {
                    (n + 1, widened(range, q[3]))
                } else {
                    (n, range)
                }
            })
        })
        .into_iter()
        .fold((0, None), |a, b| (a.0 + b.0, joined(a.1, b.1)))
    }

    /// How many are drawn (the clip planes and cutouts aside).
    pub fn drawn_count(&self) -> usize {
        self.shown.0
    }

    /// A particle's radius as drawn.
    pub fn radius(&self) -> f64 {
        0.5 * self.file.spacing * self.view.scale
    }

    /// The box the particles fill, with their radius.
    pub fn bounds(&self) -> Option<Bounds> {
        let mut b = self.file.bounds;
        if b.is_empty() {
            return None;
        }
        let r = self.radius();
        for k in 0..3 {
            b.min[k] -= r;
            b.max[k] += r;
        }
        Some(b)
    }

    /// The colour range; `None` in one colour or without any value.
    pub fn color_range(&self) -> Option<(f64, f64)> {
        let whole = self.values.as_ref()?.2;
        let r = match self.view.range {
            // They have no range over the steps: this step's.
            RangeMode::Field | RangeMode::Steps => whole?,
            RangeMode::Shown => self.shown.1?,
            RangeMode::Symmetric => {
                let (a, b) = whole?;
                let m = a.abs().max(b.abs());
                (-m, m)
            }
            RangeMode::Fixed { min, max } => (min, max),
        };
        Some(crate::field::widen(r))
    }

    /// What the renderer draws about `origin`, the open mesh's surface
    /// origin (zero without one), `clips` being the planes `n · x + d >
    /// 0` that cut results; `None` when hidden or empty.
    pub fn drawn(
        &self,
        origin: [f64; 3],
        solid: Rgb,
        none: Rgb,
        clips: impl Iterator<Item = ([f64; 3], f64)>,
    ) -> Option<ParticleDraw> {
        if !self.view.enabled || self.instances.items.is_empty() {
            return None;
        }
        let b = self.bounds()?;
        let rel = |p: [f64; 3]| std::array::from_fn(|k| (p[k] - origin[k]) as f32);
        let paint = self.color_range().and_then(|(lo, hi)| {
            let map = crate::field::map_for(&self.view.style(), (lo, hi))?;
            Some((map.id.as_str(), self.view.reverse, [lo as f32, hi as f32]))
        });
        let slab = self.view.slab;
        let planes = clips
            .chain(slab.iter().flat_map(Slab::planes))
            .map(|(n, d)| {
                let d = d + dot(n, origin);
                [n[0] as f32, n[1] as f32, n[2] as f32, d as f32]
            })
            .collect();
        Some(ParticleDraw {
            instances: self.instances.clone(),
            shift: rel(self.file.origin),
            radius: self.radius() as f32,
            paint,
            solid: solid.linear(),
            none: none.linear(),
            planes,
            corners: [rel(b.min), rel(b.max)],
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use murmel_mesh::particles::{Made, write_particles};

    fn open() -> Particles {
        let d = std::env::temp_dir().join(format!("murmel-eng-particles-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let path = d.join(format!("{:?}.vtkhdf", std::thread::current().id()));
        let m = Made {
            points: vec![
                [1.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [3.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
            ],
            velocity: vec![
                [1.0, 0.0, 0.0],
                [0.0, 2.0, 0.0],
                [0.0, 0.0, 3.0],
                [9.0, 0.0, 0.0],
            ],
            pressure: vec![-1.0, 2.0, 5.0, 100.0],
            kind: vec![0, 0, 0, 1],
            body: vec![0, 1, 1, 2],
            surface: vec![0; 4],
            spacing: 1.0,
            step: 1,
            time: 0.1,
        };
        write_particles(&path, &m).unwrap();
        let f = File::read(&path).unwrap();
        let mut v = ParticleView::new(path);
        v.color = ParticleView::default_color(&f);
        Particles::new(f, v).unwrap()
    }

    /// Invariant: the fluid shows by default, coloured by speed; the
    /// kind, body and slab filters keep what they name; the colour range
    /// follows its mode. Breaks if walls hid the water or a slice kept
    /// the wrong side; the reader's tests know no filters.
    #[test]
    fn filters_and_ranges() {
        let mut p = open();
        let values =
            |p: &Particles| -> Vec<f32> { p.instances.items.iter().map(|q| q[3]).collect() };
        assert_eq!(values(&p), [1.0, 2.0, 3.0]);
        assert_eq!(p.color_range(), Some((1.0, 9.0)));
        let mut v = p.view().clone();
        v.range = RangeMode::Shown;
        v.slab = Some(Slab {
            normal: [1.0, 0.0, 0.0],
            at: 2.5,
            thickness: 1.2,
        });
        p.set(v.clone()).unwrap();
        assert_eq!((p.drawn_count(), p.color_range()), (2, Some((2.0, 3.0))));
        v.slab = None;
        v.show = Show::Wall;
        p.set(v.clone()).unwrap();
        assert_eq!(values(&p), [9.0]);
        v.show = Show::All;
        v.body = Some(1);
        v.color = Some(FieldChoice {
            name: "pressure".into(),
            component: Component::Magnitude,
        });
        v.range = RangeMode::Symmetric;
        p.set(v).unwrap();
        assert_eq!(values(&p), [2.0, 5.0]);
        assert_eq!(p.color_range(), Some((-100.0, 100.0)));
    }

    /// Invariant: a change of size, map, range or slab keeps the uploaded
    /// particles; the field or a filter makes new ones; a field the file
    /// lacks changes nothing. Breaks if dragging a slab uploaded ten
    /// million particles on every step.
    #[test]
    fn uploads_only_when_needed() {
        let mut p = open();
        let id = p.instances.id;
        let mut v = p.view().clone();
        v.scale = 2.0;
        v.map = Some("viridis".into());
        v.range = RangeMode::Fixed { min: 0.0, max: 1.0 };
        v.slab = Some(Slab {
            normal: [0.0, 1.0, 0.0],
            at: 0.0,
            thickness: 0.5,
        });
        p.set(v.clone()).unwrap();
        assert_eq!(p.instances.id, id);
        assert_eq!(p.radius(), 1.0);
        v.show = Show::All;
        p.set(v.clone()).unwrap();
        assert_ne!(p.instances.id, id);
        let before = p.view().clone();
        v.color = Some(FieldChoice {
            name: "nope".into(),
            component: Component::Magnitude,
        });
        assert!(p.set(v).is_err());
        assert_eq!((p.view(), p.color_range()), (&before, Some((0.0, 1.0))));
    }

    /// Invariant: what is drawn is relative to the mesh's origin, the
    /// planes too, and the slab's planes keep its particles. Breaks if
    /// particles sat beside the mesh they were computed with.
    #[test]
    fn drawn_relative_to_the_mesh() {
        let mut p = open();
        let mut v = p.view().clone();
        v.slab = Some(Slab {
            normal: [1.0, 0.0, 0.0],
            at: 2.0,
            thickness: 0.5,
        });
        p.set(v.clone()).unwrap();
        let c = Rgb([255; 3]);
        let origin = [100.0, 0.0, 0.0];
        let d = p.drawn(origin, c, c, std::iter::empty()).unwrap();
        let kept: Vec<f32> = d
            .instances
            .items
            .iter()
            .map(|q| q[0] + d.shift[0])
            .filter(|x| d.planes.iter().all(|n| n[0] * x + n[3] <= 0.0))
            .collect();
        assert_eq!(kept, [-98.0]);
        v.enabled = false;
        p.set(v).unwrap();
        assert!(p.drawn(origin, c, c, std::iter::empty()).is_none());
    }
}
