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
//! - **The liquid's surface.** Instead of spheres the fluid can show as
//!   the surface of the liquid it stands for, and a section shows the
//!   field on a plane through it ([`murmel_mesh::liquid`]), keeping the
//!   particles' volume (docs/liquid.md). Of a run with several fluids it
//!   is the one asked for, else the densest. Both are made
//!   on the CPU when the particles, the filter or the detail changes; a
//!   new colour or a moved section makes only its own part again.
//! - **Which.** The fluid, the walls or both, one body when asked for,
//!   and within the slab: a slice of particles between two planes, which
//!   works without a mesh. With a mesh, its clip planes that cut results
//!   and its cutouts take whole particles away.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use murmel_mesh::liquid::{Facts, Grid, Liquid};
use murmel_mesh::particles::{NO_VALUE, Particles as File};
use murmel_mesh::{Bounds, Component, MeshError, par};
use serde::{Deserialize, Serialize};

use crate::field::{FieldChoice, FieldStyle, RangeMode};
use crate::look::Material;
use crate::theme::Rgb;

/// The largest scale factor.
pub const MAX_SCALE: f64 = 100.0;
/// The fields particles are coloured by when they open, the first the
/// file has; else its first field.
const DEFAULT_FIELDS: [&str; 2] = ["velocity", "pressure"];
/// The most vertices of a liquid's surface: 32 bytes each, under wgpu's
/// default limit of 256 MB a buffer. A surface with more is made on a
/// coarser grid.
const MAX_VERTICES: usize = 7 << 20;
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

/// What stands for the fluid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    #[default]
    Spheres,
    /// The surface of the liquid; walls stay spheres.
    Surface,
}

impl Form {
    pub const ALL: [Form; 2] = [Form::Spheres, Form::Surface];

    pub fn key(self) -> &'static str {
        match self {
            Form::Spheres => "spheres",
            Form::Surface => "surface",
        }
    }
}

/// Which side of a section is taken away: above it (where the normal
/// points), below it, or neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cut {
    None,
    Above,
    Below,
}

impl Cut {
    pub const ALL: [Cut; 3] = [Cut::None, Cut::Above, Cut::Below];

    pub fn key(self) -> &'static str {
        match self {
            Cut::None => "none",
            Cut::Above => "above",
            Cut::Below => "below",
        }
    }
}

/// The plane `normal · x = at` through the liquid, coloured by the field.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// A unit vector.
    pub normal: [f64; 3],
    pub at: f64,
    pub cut: Cut,
}

impl Section {
    /// Whether the numbers make a plane.
    pub fn valid(&self) -> bool {
        self.normal.iter().all(|x| x.is_finite())
            && (dot(self.normal, self.normal) - 1.0).abs() < 1e-6
            && self.at.is_finite()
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

fn two() -> u32 {
    2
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
    /// Only the particles of this fluid, of a run with several. `None`:
    /// every fluid as spheres, the densest as the liquid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fluid: Option<u32>,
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
    #[serde(default)]
    pub form: Form,
    /// Grid cells along a particle spacing for the surface and the
    /// section: 1, 2 or 4.
    #[serde(default = "two")]
    pub detail: u32,
    /// Whether liquid thinner than two particles has a colour of its own.
    #[serde(default)]
    pub thin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<Section>,
    /// The colour map; `None` as the field colouring chooses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<String>,
    #[serde(default)]
    pub reverse: bool,
    /// Field: every particle of the file; shown: those drawn (the clip
    /// planes aside); symmetric; fixed.
    #[serde(default)]
    pub range: RangeMode,
    /// What the liquid's surface is made of; `None`: as every surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
}

impl ParticleView {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            enabled: true,
            show: Show::Fluid,
            fluid: None,
            body: None,
            color: None,
            scale: 1.0,
            slab: None,
            form: Form::Spheres,
            detail: 2,
            thin: false,
            section: None,
            map: None,
            reverse: false,
            range: RangeMode::Field,
            material: None,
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
            && matches!(self.detail, 1 | 2 | 4)
            && self.section.is_none_or(|s| s.valid())
    }

    /// Whether the liquid is to be made of the particles: walls have
    /// none.
    fn liquid(&self) -> bool {
        self.show != Show::Wall && (self.form == Form::Surface || self.section.is_some())
    }

    /// Whether spheres of `kind` are drawn.
    fn sphere(&self, kind: u8) -> bool {
        self.show.keeps(kind) && (self.form == Form::Spheres || kind == 1)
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

/// Triangles in the particles' colours: the liquid's surface and its
/// section.
#[derive(Debug)]
pub struct Sheet {
    /// As [`Instances::id`].
    pub id: u64,
    /// The place about the file's origin and the field's value.
    pub vertices: Vec<[f32; 4]>,
    /// The normal, and 1 on the section, which its own plane does not
    /// cut, −1 where the liquid is thinner than two particles.
    pub normals: Vec<[f32; 4]>,
    pub triangles: Vec<[u32; 3]>,
    range: Range,
}

impl Sheet {
    fn new(points: &[[f32; 3]], values: &[f32], normals: Vec<[f32; 4]>, t: &[[u32; 3]]) -> Self {
        Sheet {
            id: next_id(),
            vertices: points
                .iter()
                .zip(values)
                .map(|(p, v)| [p[0], p[1], p[2], *v])
                .collect(),
            normals,
            triangles: t.to_vec(),
            range: values.iter().fold(None, |r, x| widened(r, *x)),
        }
    }
}

/// The liquid the particles stand for.
#[derive(Debug)]
struct Made {
    grid: Grid,
    surface: Liquid,
    thin: Vec<bool>,
    /// The fluid it is, of a run with several.
    fluid: Option<u32>,
}

/// What is said of the liquid drawn.
#[derive(Clone, Copy, Debug)]
pub struct LiquidFacts {
    pub facts: Facts,
    /// The vertices of its surface.
    pub vertices: usize,
    /// The detail it was made with, less than asked for when that was too
    /// large.
    pub detail: u32,
    /// The fluid it is, of a run with several.
    pub fluid: Option<u32>,
}

fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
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
    liquid: Option<Arc<Made>>,
    surface: Option<Arc<Sheet>>,
    section: Option<Arc<Sheet>>,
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
    /// The liquid's surface and its section, where they show.
    pub surface: Option<Arc<Sheet>>,
    pub section: Option<Arc<Sheet>>,
    /// Which of `planes` is the section's own.
    pub section_plane: Option<usize>,
    /// Added to the instances' places to draw them.
    pub shift: [f32; 3],
    pub radius: f32,
    /// The colour map, its direction and range; `None`: `solid`.
    pub paint: Option<(&'static str, bool, [f32; 2])>,
    pub solid: [f32; 3],
    /// The colour of a particle without a value.
    pub none: [f32; 3],
    /// The colour of thin liquid, where it is told apart.
    pub thin: Option<[f32; 3]>,
    /// Planes that take particles away where `n · x + d > 0`: the clip
    /// planes, then the slab's and the section's.
    pub planes: Vec<[f32; 4]>,
    /// What the liquid's surface is made of.
    pub material: Material,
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

/// The fluid of the highest mean density: the liquid of a run with a gas
/// (the first where the file has no density).
fn densest(f: &File) -> u32 {
    let (Some(of), Ok(rho)) = (&f.fluid, f.scalar("density", Component::Magnitude)) else {
        return 0;
    };
    let mut sum = [(0.0f64, 0.0f64); 256];
    for (i, (n, r)) in of.iter().zip(&rho).enumerate() {
        if f.kind.as_ref().is_none_or(|k| k[i] != 1) && *r < NO_VALUE {
            let s = &mut sum[usize::from(*n)];
            *s = (s.0 + f64::from(*r), s.1 + 1.0);
        }
    }
    let mean = |n: usize| sum[n].0 / sum[n].1.max(1.0);
    (1..256).fold(0, |m, n| if mean(n) > mean(m) { n } else { m }) as u32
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
            liquid: None,
            surface: None,
            section: None,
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
        self.liquid = None;
        self.surface = None;
        self.section = None;
        self.instances = Arc::new(Instances {
            id: 0,
            items: Vec::new(),
        });
        self.shown = (0, None);
    }

    pub fn view(&self) -> &ParticleView {
        &self.view
    }

    /// What the liquid's surface is made of; `None`: as every surface.
    pub fn set_material(&mut self, m: Option<Material>) {
        self.view.material = m.map(Material::checked);
    }

    /// Draw them as `view` says; its path stays that of the file open.
    /// On an error (the field cannot be read) nothing changes.
    pub fn set(&mut self, mut view: ParticleView) -> Result<(), MeshError> {
        view.path.clone_from(&self.view.path);
        self.build(view, false)
    }

    fn build(&mut self, view: ParticleView, fresh: bool) -> Result<(), MeshError> {
        let old = self.view.clone();
        let recolor = fresh || view.color != old.color;
        let which =
            fresh || view.show != old.show || view.body != old.body || view.fluid != old.fluid;
        // What can fail comes first.
        let values = match &view.color {
            Some(c) if recolor => {
                let (v, r) = read(&self.file, c)?;
                Some((c.clone(), Arc::new(v), r))
            }
            Some(_) => self.values.clone(),
            None => None,
        };
        let remake = which || view.detail != old.detail || self.liquid.is_none();
        let liquid = if !view.liquid() || self.absent {
            None
        } else if remake {
            self.made(&view)?.map(Arc::new)
        } else {
            self.liquid.clone()
        };
        let new_liquid = remake && liquid.is_some();
        self.values = values;
        self.view = view;
        self.liquid = liquid;
        let v = &self.view;
        if recolor || which || v.form != old.form {
            self.instances = Arc::new(Instances {
                id: next_id(),
                items: self.filtered(),
            });
        }
        let values = self.values.as_ref().map(|x| x.1.as_slice());
        match &self.liquid {
            Some(m) if v.form == Form::Surface => {
                if recolor || new_liquid || self.surface.is_none() {
                    let l = &m.surface;
                    let at = match values {
                        Some(x) => m.grid.values(l, x, NO_VALUE),
                        None => vec![NO_VALUE; l.points.len()],
                    };
                    let normals = l.normals.iter().zip(&m.thin);
                    let normals =
                        normals.map(|(n, t)| [n[0], n[1], n[2], if *t { -1.0 } else { 0.0 }]);
                    self.surface = Some(Arc::new(Sheet::new(
                        &l.points,
                        &at,
                        normals.collect(),
                        &l.triangles,
                    )));
                }
            }
            _ => self.surface = None,
        }
        match (&self.liquid, v.section) {
            (Some(m), Some(s)) => {
                let same = old
                    .section
                    .is_some_and(|o| (o.normal, o.at) == (s.normal, s.at));
                if recolor || new_liquid || !same || self.section.is_none() {
                    let at = s.at - dot(s.normal, self.file.origin);
                    let c = m.grid.section(s.normal, at, values, NO_VALUE);
                    let n = s.normal.map(|x| x as f32);
                    let normals = vec![[n[0], n[1], n[2], 1.0]; c.points.len()];
                    self.section = Some(Arc::new(Sheet::new(
                        &c.points,
                        &c.values,
                        normals,
                        &c.triangles,
                    )));
                }
            }
            _ => self.section = None,
        }
        self.shown = self.counted();
        Ok(())
    }

    /// The liquid of the fluid particles `view` keeps; `None` without any.
    fn made(&self, view: &ParticleView) -> Result<Option<Made>, MeshError> {
        let f = &*self.file;
        let kind = f.kind.as_deref();
        let body = view.body.zip(f.body.as_deref());
        let which = (f.fluids() > 1).then(|| view.fluid.unwrap_or_else(|| densest(f)));
        let fluid = which.zip(f.fluid.as_deref());
        let keep = |i: usize| {
            Show::Fluid.keeps(kind.map_or(0, |k| k[i]))
                && body.is_none_or(|(b, of)| of[i] == b)
                && fluid.is_none_or(|(n, of)| u32::from(of[i]) == n)
        };
        let (mut lo, mut hi, mut n) = ([f32::MAX; 3], [f32::MIN; 3], 0usize);
        for (_, p) in f.points.iter().enumerate().filter(|(i, _)| keep(*i)) {
            n += 1;
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        if n == 0 {
            return Ok(None);
        }
        let thin = (0..3).any(|k| f64::from(hi[k] - lo[k]) < 0.25 * f.spacing);
        if n > 100 && thin {
            return Err(MeshError {
                code: "SPH004",
                message: "the particles lie in one plane (a two-dimensional run), which has no liquid surface or section; show them as spheres".into(),
            });
        }
        let volume = f.volumes();
        let mut detail = view.detail as usize;
        loop {
            let grid = Grid::new(&f.points, keep, |i| volume[i], detail);
            let surface = grid.surface();
            if surface.points.len() > MAX_VERTICES && grid.cells() > 1 {
                detail = grid.cells() / 2;
                continue;
            }
            return Ok(Some(Made {
                thin: grid.thin(&surface),
                grid,
                surface,
                fluid: which,
            }));
        }
    }

    /// Whether anything stands for the particles in the view: spheres,
    /// the surface or the section.
    pub fn any_drawn(&self) -> bool {
        self.shown.0 > 0
            || [&self.surface, &self.section]
                .into_iter()
                .flatten()
                .any(|s| !s.triangles.is_empty())
    }

    /// The liquid shown.
    pub fn liquid(&self) -> Option<LiquidFacts> {
        let m = self.liquid.as_ref()?;
        Some(LiquidFacts {
            facts: m.surface.facts,
            vertices: m.surface.points.len(),
            detail: m.grid.cells() as u32,
            fluid: m.fluid,
        })
    }

    /// The particles that pass the kind, fluid and body filters.
    fn filtered(&self) -> Vec<[f32; 4]> {
        if self.absent {
            return Vec::new();
        }
        let f = &*self.file;
        let v = &self.view;
        let values = self.values.as_ref().map(|x| x.1.as_slice());
        let kind = f.kind.as_deref();
        let body = v.body.zip(f.body.as_deref());
        let fluid = v.fluid.zip(f.fluid.as_deref());
        let parts = par::map(f.len(), GRAIN, |r| {
            let mut out = Vec::with_capacity(r.len());
            for i in r {
                let p = f.points[i];
                let k = kind.map_or(0, |k| k[i]);
                if v.sphere(k)
                    && (k == 1 || fluid.is_none_or(|(n, of)| u32::from(of[i]) == n))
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
            RangeMode::Shown => {
                let sheets = [&self.surface, &self.section];
                sheets
                    .into_iter()
                    .flatten()
                    .fold(self.shown.1, |r, s| joined(r, s.range))?
            }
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
        thin: Rgb,
        clips: impl Iterator<Item = ([f64; 3], f64)>,
    ) -> Option<ParticleDraw> {
        let filled = |s: &Option<Arc<Sheet>>| s.clone().filter(|s| !s.triangles.is_empty());
        let (surface, section) = (filled(&self.surface), filled(&self.section));
        if !self.view.enabled
            || (self.instances.items.is_empty() && surface.is_none() && section.is_none())
        {
            return None;
        }
        let b = self.bounds()?;
        let rel = |p: [f64; 3]| std::array::from_fn(|k| (p[k] - origin[k]) as f32);
        let paint = self.color_range().and_then(|(lo, hi)| {
            let map = crate::field::map_for(&self.view.style(), (lo, hi))?;
            Some((map.id.as_str(), self.view.reverse, [lo as f32, hi as f32]))
        });
        let slab = self.view.slab;
        let mut planes: Vec<_> = clips.chain(slab.iter().flat_map(Slab::planes)).collect();
        let mut section_plane = None;
        if let Some(s) = self.view.section.filter(|_| section.is_some()) {
            // The surface reaches a little past the section, or hairline
            // gaps along its rim show what lies behind.
            let lap = 0.2 * self.file.spacing;
            let away = match s.cut {
                Cut::None => None,
                Cut::Above => Some((s.normal, -s.at - lap)),
                Cut::Below => Some((s.normal.map(|x| -x), s.at - lap)),
            };
            if let Some(p) = away {
                section_plane = Some(planes.len());
                planes.push(p);
            }
        }
        let planes = planes
            .into_iter()
            .map(|(n, d)| {
                let d = d + dot(n, origin);
                [n[0] as f32, n[1] as f32, n[2] as f32, d as f32]
            })
            .collect();
        Some(ParticleDraw {
            instances: self.instances.clone(),
            surface,
            section,
            section_plane,
            shift: rel(self.file.origin),
            radius: self.radius() as f32,
            paint,
            solid: solid.linear(),
            none: none.linear(),
            thin: self.view.thin.then(|| thin.linear()),
            planes,
            material: self.view.material.unwrap_or_default(),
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
            ..Made::default()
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

    /// A block of water, 6 by 6 by 6 particles of 1 mm, beside a block of
    /// air whose particles are twice as large, and a thread of water one
    /// particle thick above.
    fn two_fluids(name: &str) -> Particles {
        let mut m = Made {
            spacing: 2e-3,
            ..Made::default()
        };
        let mut add = |p: [f64; 3], size: f64, fluid: u8| {
            m.points.push(p.map(|x| x * 1e-3));
            m.volume.push((size * 1e-3).powi(3));
            m.density.push(if fluid == 1 { 1000.0 } else { 1.2 });
            m.fluid.push(fluid);
        };
        for i in 0..216 {
            let at = [i % 6, i / 6 % 6, i / 36].map(f64::from);
            add(at, 1.0, 1);
            if i < 125 {
                let at = [i % 5, i / 5 % 5, i / 25].map(f64::from);
                add([7.0 + 2.0 * at[0], 2.0 * at[1], 2.0 * at[2]], 2.0, 0);
            }
        }
        for i in 0..12 {
            add([f64::from(i), 3.0, 12.0], 1.0, 1);
        }
        let n = m.points.len();
        (m.velocity, m.pressure) = (vec![[1.0, 0.0, 0.0]; n], vec![0.0; n]);
        (m.kind, m.body, m.surface) = (vec![0; n], vec![0; n], vec![0; n]);
        let path =
            std::env::temp_dir().join(format!("murmel-{name}-{}.vtkhdf", std::process::id()));
        write_particles(&path, &m).unwrap();
        let f = File::read(&path).unwrap();
        Particles::new(f, ParticleView::new(path)).unwrap()
    }

    /// Invariant: of a run with two fluids the liquid is the denser one,
    /// with the volume of its own particles and not of the spacing cubed,
    /// and the thread of it is the thin part; the other fluid is drawn
    /// when asked for; as spheres all show until one is named. Breaks if
    /// the gas wrapped the water, or the file's volumes were left unread;
    /// the mesh crate's tests know one fluid.
    #[test]
    fn the_densest_fluid_is_the_liquid() {
        let mut p = two_fluids("two-fluids");
        assert_eq!(p.drawn_count(), 216 + 125 + 12);
        let mut v = p.view().clone();
        v.form = Form::Surface;
        v.thin = true;
        p.set(v.clone()).unwrap();
        let l = p.liquid().unwrap();
        assert_eq!((l.fluid, l.facts.pieces), (Some(1), 2));
        assert!((l.facts.volume / 228e-9 - 1.0).abs() < 1e-5, "{l:?}");
        assert!((l.facts.drawn / 228e-9 - 1.0).abs() < 0.02, "{l:?}");
        assert!((l.facts.thin - 12.0 / 228.0).abs() < 0.02, "{l:?}");
        // The marks lie on the thread alone.
        let s = p.surface.as_ref().unwrap();
        let middle = 5e-3 - p.file.origin[2] as f32;
        for (x, n) in s.vertices.iter().zip(&s.normals) {
            assert_eq!(n[3] < 0.0, x[2] > middle + 3e-3, "{x:?} {n:?}");
        }
        v.fluid = Some(0);
        p.set(v.clone()).unwrap();
        let l = p.liquid().unwrap();
        assert_eq!(l.fluid, Some(0));
        assert!((l.facts.drawn / 1000e-9 - 1.0).abs() < 0.02, "{l:?}");
        v.form = Form::Spheres;
        p.set(v).unwrap();
        assert_eq!(p.drawn_count(), 125);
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
        let d = p.drawn(origin, c, c, c, std::iter::empty()).unwrap();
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
        assert!(p.drawn(origin, c, c, c, std::iter::empty()).is_none());
    }
}
