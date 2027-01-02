//! Reader for SPH particle files: the particles of a FoehnCraft SPH run
//! at one step (`sph/particles_<step>.vtkhdf`, format
//! `foehncraft.particles` version 1), a VTKHDF `PolyData` file of points
//! like the spray parcels ([`crate::parcels`]).
//!
//! The format, as agreed with FoehnCraft's SPH work (2026-12-22): the
//! root attributes `format`, `format_version`, `step`, `time`, `spacing`
//! (the initial particle spacing, m) and `smoothing_length` (m); the
//! point fields `velocity` (n × 3), `pressure`, `density`, `volume`,
//! `kind` (0 fluid, 1 wall), `fluid` (of a run with several fluids: the
//! number of each particle's), `body` and `surface` (1 at the free
//! surface). A file without the root attributes reads too: the spacing is
//! then estimated from the box the particles fill.
//!
//! A run has millions of particles and tens of files, so a file is read
//! in parts: the positions (single precision about the centre of their
//! box), `kind`, `fluid` and `body` when it opens, and one colour field at a time
//! ([`Particles::scalar`]), each converted on every core.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::field::Component;
use crate::hdf5::{Dataset, Dtype, H5, Object, Values};
use crate::{Bounds, MeshError, par};

/// The format FoehnCraft names in the root attribute `format`.
pub const FORMAT: &str = "foehncraft.particles";
/// The version read.
pub const FORMAT_VERSION: u64 = 1;
/// The value of a particle that has none (a field value not finite).
pub const NO_VALUE: f32 = f32::MAX;
/// Particles a thread takes at least.
const GRAIN: usize = 1 << 15;

fn bad(message: impl Into<String>) -> MeshError {
    MeshError::new("MESH018", message)
}

fn shape(message: impl Into<String>) -> MeshError {
    MeshError::new("MESH005", message)
}

/// A field of the file: its name, unit and components (1 or 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub unit: Option<&'static str>,
    pub components: usize,
}

/// The particles of one file, without the values of its fields.
#[derive(Clone, Debug)]
pub struct Particles {
    pub path: PathBuf,
    /// The centre of the particles' box; `points` are relative to it.
    pub origin: [f64; 3],
    /// The box of the particle centres (empty without particles).
    pub bounds: Bounds,
    pub points: Vec<[f32; 3]>,
    /// The point fields of the file, in its order.
    pub columns: Vec<Column>,
    /// 0 fluid, 1 wall; `None`: the file does not say (all fluid).
    pub kind: Option<Vec<u8>>,
    /// Which fluid each particle is of, from 0; `None`: there is one.
    pub fluid: Option<Vec<u8>>,
    pub body: Option<Vec<u32>>,
    pub time: Option<f64>,
    pub step: Option<u64>,
    /// The particle spacing (m), the file's or an estimate.
    pub spacing: f64,
    /// Whether the file gave the spacing.
    pub spacing_given: bool,
    pub smoothing_length: Option<f64>,
    /// The root attributes as text.
    pub attrs: BTreeMap<String, String>,
}

/// The units of the fields of FoehnCraft's format.
fn unit(name: &str) -> Option<&'static str> {
    Some(match name {
        "velocity" => "m/s",
        "pressure" => "Pa",
        "density" => "kg/m³",
        "volume" => "m³",
        "temperature" => "K",
        _ => return None,
    })
}

impl Particles {
    /// Read the positions, the kinds and the bodies of a file.
    pub fn read(path: &Path) -> Result<Particles, MeshError> {
        let h = open(path)?;
        let vtk = group(&h)?;
        let n = count(&h, &vtk)?;
        let root = h.root()?;
        let mut attrs = BTreeMap::new();
        let mut numbers = BTreeMap::new();
        for (k, v) in h.attrs(&root)? {
            if let Some(x) = v.number().filter(|x| x.is_finite()) {
                numbers.insert(k.clone(), x);
            }
            if let Some(t) = v.text() {
                attrs.insert(k, t);
            }
        }
        let ours = attrs.get("format").is_some_and(|f| f == FORMAT);
        if let Some(f) = attrs.get("format").filter(|_| !ours) {
            return Err(bad(format!(
                "the file has format {f:?}, not {FORMAT}{}",
                if f == crate::parcels::FORMAT {
                    ": spray parcels open with parcels.open"
                } else {
                    ""
                }
            )));
        }
        if ours
            && let Some(v) = numbers.get("format_version")
            && *v != FORMAT_VERSION as f64
        {
            return Err(bad(format!(
                "{FORMAT} format_version {v}; MurmelCraft reads {FORMAT_VERSION}"
            )));
        }
        let (origin, bounds, points) = positions(&h, &vtk, n)?;
        let columns = columns(&h, &vtk, n)?
            .into_iter()
            .map(|(name, components)| Column {
                unit: unit(&name).filter(|_| ours),
                name,
                components,
            })
            .collect();
        let kind = whole(&h, &vtk, "kind", n, |v| v.clamp(0, 255) as u8)?;
        let fluid = whole(&h, &vtk, "fluid", n, |v| v.clamp(0, 255) as u8)?;
        let body = whole(&h, &vtk, "body", n, |v| v.clamp(0, u32::MAX.into()) as u32)?;
        let positive = |k: &str| numbers.get(k).copied().filter(|x| *x > 0.0);
        let given = positive("spacing");
        Ok(Particles {
            path: path.to_path_buf(),
            origin,
            spacing: given.unwrap_or_else(|| estimate(&bounds, n)),
            spacing_given: given.is_some(),
            bounds,
            points,
            columns,
            kind,
            fluid,
            body,
            time: numbers.get("time").copied(),
            step: numbers
                .get("step")
                .filter(|s| **s >= 0.0)
                .map(|s| *s as u64),
            smoothing_length: positive("smoothing_length"),
            attrs,
        })
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// How many fluids the fluid particles are of (wall particles carry
    /// a number of their own).
    pub fn fluids(&self) -> usize {
        let Some(of) = &self.fluid else { return 1 };
        let wall = |i: usize| self.kind.as_ref().is_some_and(|k| k[i] == 1);
        let most = par::map(of.len(), GRAIN, |r| {
            r.filter(|&i| !wall(i)).map(|i| of[i]).max().unwrap_or(0)
        });
        most.into_iter().max().map_or(1, |m| usize::from(m) + 1)
    }

    /// The volume of each particle (m³): the file's `volume`, or that of
    /// the spacing where the file has none that fits it (the sizes of a
    /// run with several lie below the spacing, which is the largest).
    pub fn volumes(&self) -> Vec<f32> {
        let cube = self.spacing.powi(3);
        let fits = |v: f32| {
            let v = f64::from(v);
            v > 1e-6 * cube && v < 8.0 * cube
        };
        if self.column("volume").is_some_and(|c| c.components == 1)
            && let Ok(v) = self.scalar("volume", Component::Magnitude)
        {
            let good = par::map(v.len(), GRAIN, |r| {
                v[r].iter().filter(|v| fits(**v)).count()
            });
            if 2 * good.into_iter().sum::<usize>() > v.len() {
                return v
                    .into_iter()
                    .map(|v| if fits(v) { v } else { cube as f32 })
                    .collect();
            }
        }
        vec![cube as f32; self.len()]
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }

    /// One value per particle of field `name` (a vector's magnitude or a
    /// component of it), read from the file; [`NO_VALUE`] where the value
    /// is not finite.
    pub fn scalar(&self, name: &str, component: Component) -> Result<Vec<f32>, MeshError> {
        let h = open(&self.path)?;
        let vtk = group(&h)?;
        let n = self.len();
        // The run may have written the file again since it was opened.
        if count(&h, &vtk)? != n {
            return Err(shape(format!(
                "{} changed since it was opened: open it again",
                self.path.display()
            )));
        }
        let Some(ds) = field(&h, &vtk, name)? else {
            return Err(bad(format!("no particle field {name}")));
        };
        let comps = components(name, &ds.dims, n)?;
        if n == 0 {
            return Ok(Vec::new());
        }
        let v = values(&h, &ds, name, n * comps)?;
        let one = |i: usize| -> f64 {
            if comps == 1 {
                return v.float(i);
            }
            let at = |k: usize| v.float(comps * i + k);
            match component {
                Component::X => at(0),
                Component::Y => at(1),
                Component::Z => at(2),
                Component::Magnitude => (0..comps).map(|k| at(k) * at(k)).sum::<f64>().sqrt(),
            }
        };
        let mut out = vec![0f32; n];
        par::chunks_mut(&mut out, GRAIN, |first, part| {
            for (k, x) in part.iter_mut().enumerate() {
                let y = one(first + k) as f32;
                *x = if y.is_finite() { y } else { NO_VALUE };
            }
        });
        Ok(out)
    }
}

fn open(path: &Path) -> Result<H5, MeshError> {
    if !path.is_file() {
        return Err(MeshError::new(
            "MESH001",
            format!("{} is not a readable file", path.display()),
        ));
    }
    H5::open(path)
}

/// `/VTKHDF`, when it is `PolyData`.
fn group(h: &H5) -> Result<Object, MeshError> {
    let vtk = h
        .path("/VTKHDF")
        .map_err(|_| bad("the file has no /VTKHDF group: it is HDF5 but not VTKHDF"))?;
    let ty = h
        .attr(&vtk, "Type")?
        .and_then(|v| v.text())
        .unwrap_or_default();
    if ty != "PolyData" {
        return Err(bad(format!(
            "VTKHDF type {ty:?}: a particle file is PolyData (sph/particles_<step>.vtkhdf); open a result with mesh.open"
        )));
    }
    Ok(vtk)
}

/// The number of points, over every partition of the file.
fn count(h: &H5, vtk: &Object) -> Result<usize, MeshError> {
    let o = h
        .child(vtk, "NumberOfPoints")?
        .ok_or_else(|| bad("no NumberOfPoints dataset"))?;
    let mut n = 0usize;
    for v in h.read_i64(&h.dataset(&o)?)? {
        n = usize::try_from(v)
            .ok()
            .and_then(|v| n.checked_add(v))
            .ok_or_else(|| bad(format!("NumberOfPoints {v} is not a count of points")))?;
    }
    Ok(n)
}

/// The values of `ds`, which must be `want` numbers: the count a file
/// declares is checked against what it holds before anything is
/// allocated by it.
fn values<'a>(h: &'a H5, ds: &Dataset, name: &str, want: usize) -> Result<Values<'a>, MeshError> {
    let v = h.values(ds)?;
    if v.len() != want {
        return Err(shape(format!(
            "{name} has {} values, expected {want}",
            v.len()
        )));
    }
    Ok(v)
}

/// The positions about the centre of their box, and the box.
#[allow(clippy::type_complexity)]
fn positions(
    h: &H5,
    vtk: &Object,
    n: usize,
) -> Result<([f64; 3], Bounds, Vec<[f32; 3]>), MeshError> {
    let o = h
        .child(vtk, "Points")?
        .ok_or_else(|| bad("no Points dataset"))?;
    let ds = h.dataset(&o)?;
    if n == 0 {
        return Ok(([0.0; 3], Bounds::empty(), Vec::new()));
    }
    if ds.dims.as_slice() != [n as u64, 3] {
        return Err(shape(format!(
            "Points has shape {:?} for NumberOfPoints {n}: expected [{n}, 3]",
            ds.dims
        )));
    }
    let v = values(h, &ds, "Points", 3 * n)?;
    let at = |i: usize| [v.float(3 * i), v.float(3 * i + 1), v.float(3 * i + 2)];
    let mut bounds = Bounds::empty();
    for b in par::map(n, GRAIN, |r| {
        let mut b = Bounds::empty();
        for i in r {
            let p = at(i);
            if p.iter().all(|x| x.is_finite()) {
                b.add(p);
            }
        }
        b
    }) {
        if !b.is_empty() {
            bounds.add(b.min);
            bounds.add(b.max);
        }
    }
    let origin = if bounds.is_empty() {
        [0.0; 3]
    } else {
        bounds.center()
    };
    let mut points = vec![[0f32; 3]; n];
    par::chunks_mut(&mut points, GRAIN, |first, part| {
        for (k, q) in part.iter_mut().enumerate() {
            let p = at(first + k);
            // A lost particle keeps its place in the file as not a
            // number; it is never drawn.
            *q = std::array::from_fn(|a| (p[a] - origin[a]) as f32);
        }
    });
    Ok((origin, bounds, points))
}

/// The dataset `PointData/<name>`, when there is one of numbers.
fn field(h: &H5, vtk: &Object, name: &str) -> Result<Option<Dataset>, MeshError> {
    let Some(g) = h.child(vtk, "PointData")? else {
        return Ok(None);
    };
    let Some(o) = h.child(&g, name)?.filter(|o| !h.is_group(o)) else {
        return Ok(None);
    };
    let ds = h.dataset(&o)?;
    Ok(matches!(ds.dtype, Dtype::Float { .. } | Dtype::Int { .. }).then_some(ds))
}

/// The components of a field of `n` particles: one value or a 3-vector.
fn components(name: &str, dims: &[u64], n: usize) -> Result<usize, MeshError> {
    match dims {
        [rows] | [rows, 1] if *rows == n as u64 => Ok(1),
        [rows, 3] if *rows == n as u64 => Ok(3),
        _ => Err(shape(format!(
            "PointData/{name} has shape {dims:?} for {n} particles: expected [{n}] or [{n}, 3]"
        ))),
    }
}

/// The numeric fields of the file with their components.
fn columns(h: &H5, vtk: &Object, n: usize) -> Result<Vec<(String, usize)>, MeshError> {
    let Some(g) = h.child(vtk, "PointData")? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for link in h.links(&g)? {
        if let Some(ds) = field(h, vtk, &link.name)? {
            let k = components(&link.name, &ds.dims, n)?;
            out.push((link.name, k));
        }
    }
    Ok(out)
}

/// Every value of the whole-number field `name`, `None` without it.
fn whole<T: Copy + Default + Send>(
    h: &H5,
    vtk: &Object,
    name: &str,
    n: usize,
    make: impl Fn(i64) -> T + Sync,
) -> Result<Option<Vec<T>>, MeshError> {
    let Some(ds) = field(h, vtk, name)? else {
        return Ok(None);
    };
    if components(name, &ds.dims, n)? != 1 {
        return Err(shape(format!("PointData/{name} is a vector, not a number")));
    }
    if n == 0 {
        return Ok(Some(Vec::new()));
    }
    let v = values(h, &ds, name, n)?;
    let mut out = vec![T::default(); n];
    par::chunks_mut(&mut out, GRAIN, |first, part| {
        for (k, x) in part.iter_mut().enumerate() {
            *x = make(v.int(first + k));
        }
    });
    Ok(Some(out))
}

/// The spacing of `n` particles that fill `b` evenly: over the sides
/// that have an extent, so a sheet of particles counts as flat.
fn estimate(b: &Bounds, n: usize) -> f64 {
    if n < 2 || b.is_empty() {
        return 1.0;
    }
    let side: Vec<f64> = (0..3).map(|k| b.max[k] - b.min[k]).collect();
    let most = side.iter().copied().fold(0.0, f64::max);
    let real: Vec<f64> = side.into_iter().filter(|x| *x > 1e-9 * most).collect();
    if real.is_empty() {
        return 1.0;
    }
    (real.iter().product::<f64>() / n as f64).powf(1.0 / real.len() as f64)
}

/// The particles a file is written from ([`write_particles`]).
#[derive(Clone, Debug, Default)]
pub struct Made {
    pub points: Vec<[f64; 3]>,
    pub velocity: Vec<[f64; 3]>,
    pub pressure: Vec<f64>,
    /// The volume and the density of each; empty: the spacing cubed, and
    /// water's.
    pub volume: Vec<f64>,
    pub density: Vec<f64>,
    pub kind: Vec<u8>,
    /// The fluid of each; empty: the file has one.
    pub fluid: Vec<u8>,
    pub body: Vec<u32>,
    pub surface: Vec<u8>,
    pub spacing: f64,
    pub step: u64,
    pub time: f64,
}

/// Write a particle file in FoehnCraft's layout with this crate's HDF5
/// writer, for the tests, the benchmark and the help pictures, so the
/// viewer can be tried without the solver.
pub fn write_particles(path: &Path, m: &Made) -> std::io::Result<()> {
    use crate::h5write::{AttrValue, H5Writer, Link};
    let n = m.points.len();
    let mut w = H5Writer::create(path)?;
    let flat = |v: &[[f64; 3]]| -> Vec<f64> { v.iter().flatten().copied().collect() };
    let rows = [n as u64];
    let vectors = [n as u64, 3];
    let count = w.dataset(&[1], &[n as i64])?;
    let points = w.dataset(&vectors, &flat(&m.points))?;
    let filled = |v: &[f64], x: f64| {
        if v.is_empty() { vec![x; n] } else { v.to_vec() }
    };
    let mut data = vec![
        ("velocity", w.dataset(&vectors, &flat(&m.velocity))?),
        ("pressure", w.dataset(&rows, &m.pressure)?),
        ("density", w.dataset(&rows, &filled(&m.density, 1000.0))?),
        (
            "volume",
            w.dataset(&rows, &filled(&m.volume, m.spacing.powi(3)))?,
        ),
        ("kind", w.dataset(&rows, &m.kind)?),
        ("body", w.dataset(&rows, &m.body)?),
        ("surface", w.dataset(&rows, &m.surface)?),
    ];
    if !m.fluid.is_empty() {
        data.push(("fluid", w.dataset(&rows, &m.fluid)?));
    }
    let data: Vec<Link> = data
        .into_iter()
        .map(|(name, at)| Link::Hard(name.into(), at))
        .collect();
    let data = w.group(&data, &[])?;
    let vtk = w.group(
        &[
            Link::Hard("NumberOfPoints".into(), count),
            Link::Hard("Points".into(), points),
            Link::Hard("PointData".into(), data),
        ],
        &[
            ("Type", AttrValue::Text("PolyData".into())),
            ("Version", AttrValue::Ints(vec![2, 3])),
        ],
    )?;
    let root = w.group(
        &[Link::Hard("VTKHDF".into(), vtk)],
        &[
            ("format", AttrValue::Text(FORMAT.into())),
            ("format_version", AttrValue::Int(FORMAT_VERSION as i64)),
            ("step", AttrValue::Int(m.step as i64)),
            ("time", AttrValue::Float(m.time)),
            ("spacing", AttrValue::Float(m.spacing)),
            ("smoothing_length", AttrValue::Float(2.0 * m.spacing)),
        ],
    )?;
    w.finish(root)
}

/// A made-up splash of about `n` water particles in an open tank, for
/// the benchmark, tests and help pictures: a sheet of water with a crown
/// rising from it, on a layer of wall particles. A shape, not a computed
/// flow.
pub fn splash(n: usize, time: f64) -> Made {
    // The tank is 2 x 1 x 1 m; water fills about half of it.
    let h = (1.0 / n.max(64) as f64).cbrt();
    let steps = |l: f64| (l / h).round().max(1.0) as usize;
    let (nx, ny, nz) = (steps(2.0), steps(1.0), steps(1.0));
    let phase = 6.0 * time;
    let level = |x: f64, y: f64| {
        let r = (x - 0.8).hypot(y - 0.5);
        let crown = 0.42 * (-((r - 0.22 - 0.25 * time) / 0.05).powi(2)).exp();
        let rough = 1.0 + 0.35 * (7.0 * (y - 0.5).atan2(x - 0.8)).sin();
        0.42 + 0.05 * (4.0 * x - phase).sin() - 0.18 * (-(r / 0.2).powi(2)).exp() + crown * rough
    };
    let mut m = Made {
        spacing: h,
        time,
        step: (time * 1000.0).round() as u64,
        ..Default::default()
    };
    let mut add = |p: [f64; 3], v: [f64; 3], pressure: f64, kind: u8, surface: u8| {
        m.points.push(p);
        m.velocity.push(v);
        m.pressure.push(pressure);
        m.kind.push(kind);
        m.body.push(kind.into());
        m.surface.push(surface);
    };
    for i in 0..nx {
        for j in 0..ny {
            let (x, y) = ((i as f64 + 0.5) * h, (j as f64 + 0.5) * h);
            let top = level(x, y);
            for layer in 1..=2 {
                add(
                    [x, y, (0.5 - layer as f64) * h],
                    [0.0; 3],
                    9810.0 * top,
                    1,
                    0,
                );
            }
            for k in 0..nz {
                let z = (k as f64 + 0.5) * h;
                if z > top {
                    break;
                }
                let r = (x - 0.8).hypot(y - 0.5).max(1e-6);
                let lift = (z / 0.42).powi(2);
                let v = [
                    0.9 * lift * (x - 0.8) / r,
                    0.9 * lift * (y - 0.5) / r,
                    1.4 * (z - 0.42).max(0.0) + 0.2 * (4.0 * x - phase).cos(),
                ];
                add([x, y, z], v, 9810.0 * (top - z), 0, u8::from(z + h > top));
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("murmel-particles-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d.join(name)
    }

    fn made() -> Made {
        Made {
            points: vec![[10.0, 1.0, 2.0], [13.0, 4.0, 5.0], [11.0, 2.0, 3.0]],
            velocity: vec![[3.0, 4.0, 0.0], [0.0, 0.0, -2.0], [f64::NAN, 0.0, 0.0]],
            pressure: vec![5.0, -6.0, 7.0],
            kind: vec![0, 1, 0],
            body: vec![0, 7, 0],
            surface: vec![1, 0, 0],
            spacing: 0.25,
            step: 40,
            time: 0.5,
            ..Made::default()
        }
    }

    /// Invariant: a file in FoehnCraft's layout gives back each
    /// particle's place, kind and body, the step, time and spacing, and a
    /// field's values by component, with a value that is not finite
    /// marked. A change of the layout, the origin or the component breaks
    /// it; the parcel reader's test covers another format.
    #[test]
    fn reads_foehncraft_particles() {
        let path = tmp("p.vtkhdf");
        write_particles(&path, &made()).unwrap();
        let p = Particles::read(&path).unwrap();
        assert_eq!(p.origin, [11.5, 2.5, 3.5]);
        assert_eq!(p.points[1], [1.5, 1.5, 1.5]);
        assert_eq!(p.kind.as_deref(), Some(&[0u8, 1, 0][..]));
        assert_eq!(p.body.as_deref(), Some(&[0u32, 7, 0][..]));
        assert_eq!((p.step, p.time), (Some(40), Some(0.5)));
        assert!(p.spacing_given && p.spacing == 0.25);
        assert_eq!(p.smoothing_length, Some(0.5));
        let v = p.column("velocity").unwrap();
        assert_eq!((v.components, v.unit), (3, Some("m/s")));
        assert_eq!(
            p.scalar("velocity", Component::Magnitude).unwrap(),
            [5.0, 2.0, NO_VALUE]
        );
        assert_eq!(p.scalar("velocity", Component::Z).unwrap()[1], -2.0);
        assert_eq!(
            p.scalar("pressure", Component::Magnitude).unwrap(),
            [5.0, -6.0, 7.0]
        );
        assert_eq!(p.scalar("nope", Component::X).unwrap_err().code, "MESH018");
    }

    /// Invariant: reading on several threads gives what one thread gives.
    /// Breaks if a piece took the values of another; the small file above
    /// is read in one piece.
    #[test]
    fn threads_agree() {
        let path = tmp("threads.vtkhdf");
        write_particles(&path, &splash(3000, 0.1)).unwrap();
        let read = |n| {
            par::with_threads(n, || {
                let p = Particles::read(&path).unwrap();
                let v = p.scalar("velocity", Component::Magnitude).unwrap();
                (p.origin, p.points, p.kind, v)
            })
        };
        assert_eq!(read(1), read(5));
    }

    /// Invariant: an empty file reads as no particles; a spray parcel
    /// file, a newer version, a count larger than the file holds and a
    /// file written again with other particles are refused with a code.
    /// Breaks if a wrong count allocated memory or parcels showed as
    /// water.
    #[test]
    fn empty_and_refused() {
        let path = tmp("empty.vtkhdf");
        write_particles(&path, &Made::default()).unwrap();
        assert!(Particles::read(&path).unwrap().is_empty());
        let spray = tmp("spray.vtkhdf");
        crate::parcels::write_parcels(&spray, &[[0.0; 3]], &[], 0.0, 0, "c").unwrap();
        let e = Particles::read(&spray).unwrap_err();
        assert!(e.message.contains("parcels.open"), "{}", e.message);
        assert_eq!(
            Particles::read(&tmp("missing.vtkhdf")).unwrap_err().code,
            "MESH001"
        );
        let again = tmp("again.vtkhdf");
        write_particles(&again, &made()).unwrap();
        let p = Particles::read(&again).unwrap();
        write_particles(&again, &splash(500, 0.0)).unwrap();
        assert_eq!(
            p.scalar("pressure", Component::X).unwrap_err().code,
            "MESH005"
        );
        // NumberOfPoints of a huge count over the same three points.
        use crate::h5write::{AttrValue, H5Writer, Link};
        let huge = tmp("huge.vtkhdf");
        let mut w = H5Writer::create(&huge).unwrap();
        let n = w.dataset(&[1], &[1i64 << 40]).unwrap();
        let x = w.dataset(&[3, 3], &[0.0; 9]).unwrap();
        let v = w
            .group(
                &[
                    Link::Hard("NumberOfPoints".into(), n),
                    Link::Hard("Points".into(), x),
                ],
                &[("Type", AttrValue::Text("PolyData".into()))],
            )
            .unwrap();
        let root = w.group(&[Link::Hard("VTKHDF".into(), v)], &[]).unwrap();
        w.finish(root).unwrap();
        assert_eq!(Particles::read(&huge).unwrap_err().code, "MESH005");
    }
}
