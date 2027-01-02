//! The viewer session: the open mesh, its surface, the camera and the
//! settings. Front ends read it and change it only through tools.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

use murmel_mesh::step::Resolution;
use murmel_mesh::units::Units;
use murmel_mesh::vtkhdf::Overview;
use murmel_mesh::{Bounds, Evidence, FileHash, Mesh, MeshError};

use crate::camera::Camera;
use crate::clip::Clip;
use crate::cube::CubeSettings;
use crate::display::{ColorBy, Display, Item};
use crate::field::{Component, FieldSet, FieldStyle};
use crate::journal::Journal;
use crate::navigation::Navigation;
use crate::quality::Quality;
use crate::slice_preview::{IsoDraw, IsoGrid, IsoTexels, SliceDraw, SliceGrid};
use crate::surface::Surface;
use crate::theme::{MeshColors, Theme, Tokens};

/// A STEP model cut in advance: the resolution, the CAD model, the surface.
pub type Recut = (Resolution, Arc<murmel_mesh::step::StepBrep>, Mesh);

/// A mesh loaded into the session.
#[derive(Clone, Debug)]
pub struct OpenMesh {
    pub path: PathBuf,
    /// Shared, so a surface can be built on a thread of its own (the
    /// window's clip drag: [`Session::defer_clips`]).
    pub mesh: Arc<Mesh>,
    pub evidence: Option<Evidence>,
    /// Why the evidence beside the mesh could not be read (MESH011).
    pub evidence_problem: Option<MeshError>,
    pub surface: Surface,
    /// The hash of `digest` and `files`: the one the evidence beside the
    /// mesh recorded its files with (SHA-256 in KoflCraft's evidence 1.0),
    /// else BLAKE3.
    pub hash: FileHash,
    /// The digest of the mesh file, hex. A mesh of several files (an
    /// OpenFOAM polyMesh) gets the digest of its `files` listed as
    /// `b3sum` or `sha256sum` prints them (`<hex>  <name>` lines).
    pub digest: String,
    /// The name and digest (hex) of each file the mesh was read from.
    pub files: Vec<(String, String)>,
    /// The validity badge of the tree root.
    pub validity: Validity,
    /// The fields read with the mesh (a `.vtkhdf` result, the data
    /// arrays of a `.vtu`); empty for a bare mesh.
    pub fields: Arc<FieldSet>,
    /// The display `surface` was built for.
    pub built_for: Display,
    /// Opened as an overview (a blocked VTKHDF file beyond the memory
    /// budget): `mesh` is the boundary only, and this tells what the
    /// volume holds.
    pub overview: Option<Arc<Overview>>,
    /// The file of an overview, read block by block for its regions,
    /// slices, iso-surfaces, probes and streamlines: opened once, its
    /// patch faces read by their rows ([`murmel_mesh::vtkhdf::BlockFile`]).
    pub block_file: Option<Arc<murmel_mesh::vtkhdf::BlockFile>>,
    /// The blocks of an overview read for its regions: `mesh` and
    /// `fields` are theirs while they show ([`crate::blocks`]).
    pub blocks: Option<crate::blocks::Blocks>,
    /// The unit you said the numbers of a surface model are in; `None`
    /// takes what its file says ([`OpenMesh::unit`]).
    pub unit_set: Option<Units>,
}

impl OpenMesh {
    /// The file read block by block: the overview's shared one, else one
    /// of its own for `path`.
    pub fn file(&self) -> Arc<murmel_mesh::vtkhdf::BlockFile> {
        self.block_file
            .clone()
            .unwrap_or_else(|| Arc::new(murmel_mesh::vtkhdf::BlockFile::new(&self.path)))
    }

    /// The volume cells of the mesh: those of the file when it opened as
    /// an overview.
    pub fn cells(&self) -> usize {
        cells_of(&self.mesh, self.overview.as_deref())
    }

    /// Where the mesh comes from: its container and the tool that wrote
    /// it ([`crate::origin`]).
    pub fn source(&self) -> crate::origin::Source {
        crate::origin::Source::of(&self.path, &self.domain().metadata, self.evidence.as_ref())
    }

    /// The mesh of the whole domain: the overview's boundary while blocks
    /// of it show for the regions, else `mesh`.
    pub fn domain(&self) -> &Mesh {
        self.blocks.as_ref().map_or(&self.mesh, |b| &b.overview.0)
    }

    /// The unit of its coordinates ([`murmel_mesh::units`]).
    pub fn unit(&self) -> Units {
        self.unit_set
            .unwrap_or_else(|| murmel_mesh::units::unit_of(&self.mesh))
    }

    /// The cell of the mesh shown holding `p` ([`crate::measure::locate`]),
    /// not one of the halo of the blocks read for the regions: a halo cell
    /// lacks some of its neighbours, so a probe there reads its own block
    /// ([`crate::probe_blocks`]).
    pub fn locate(&self, p: [f64; 3]) -> Option<u32> {
        let halo = self.blocks.as_ref().map(|b| b.subset.halo.as_slice());
        locate_shown(&self.mesh, p, halo)
    }
}

/// The cell of `mesh` holding `p`, not one of `halo`.
fn locate_shown(mesh: &Mesh, p: [f64; 3], halo: Option<&[bool]>) -> Option<u32> {
    crate::measure::locate_where(mesh, p, |c| {
        halo.is_none_or(|h| !h.get(c).copied().unwrap_or(false))
    })
}

/// The volume cells of `mesh`, or of the file `overview` is of.
fn cells_of(mesh: &Mesh, overview: Option<&Overview>) -> usize {
    overview.map_or(mesh.cell_count(), |o| o.cells as usize)
}

/// How `mesh.open` is asked to open a mesh (its `mode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpenMode {
    /// Whole within the memory budget, else as an overview.
    #[default]
    Fit,
    /// Whole, whatever it needs.
    Whole,
    /// As an overview (a blocked VTKHDF file).
    Overview,
}

/// How a mesh opens with respect to the memory budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Whole, whatever it needs.
    Whole,
    /// Whole when a whole read needs at most this many bytes; a blocked
    /// VTKHDF file that needs more opens as an overview.
    Within(u64),
    /// As an overview (a blocked VTKHDF file only).
    Overview,
}

/// The validity badge (UI spec, Model tree): green when the evidence
/// beside the mesh matches it, amber when there is none, red when a check
/// fails; grey while the digests of the files are still being taken after
/// the mesh opened.
#[derive(Clone, Debug, PartialEq)]
pub enum Validity {
    Valid,
    NoEvidence,
    Failed(Vec<String>),
    Checking,
}

impl Validity {
    pub fn key(&self) -> &'static str {
        match self {
            Validity::Valid => "valid",
            Validity::NoEvidence => "no_evidence",
            Validity::Failed(_) => "failed",
            Validity::Checking => "checking",
        }
    }

    /// The badge of a mesh whose files are not hashed yet: the checks
    /// that need no digest (the evidence's problem, its counts) can fail
    /// already; otherwise it is checking, or has no evidence.
    pub fn before_hash(
        mesh: &Mesh,
        cells: usize,
        evidence: Option<&Evidence>,
        problem: Option<&MeshError>,
    ) -> Validity {
        if let Some(p) = problem {
            return Validity::Failed(vec![format!("{}: {}", p.code, p.message)]);
        }
        let Some(e) = evidence else {
            return Validity::NoEvidence;
        };
        let why = counts(mesh, cells, e);
        if why.is_empty() {
            Validity::Checking
        } else {
            Validity::Failed(why)
        }
    }

    /// Check `mesh`, read from `files` (name and digest of each, of the
    /// evidence's `file_hash`), against
    /// its evidence: every file the evidence lists must match, and the
    /// mesh file (the `.vtu`, or the polyMesh's `faces`) must be listed.
    /// `cells` is the volume cells of the file ([`OpenMesh::cells`]).
    pub fn check(
        files: &[(String, String)],
        mesh: &Mesh,
        cells: usize,
        evidence: Option<&Evidence>,
        problem: Option<&MeshError>,
    ) -> Validity {
        if let Some(p) = problem {
            return Validity::Failed(vec![format!("{}: {}", p.code, p.message)]);
        }
        let Some(e) = evidence else {
            return Validity::NoEvidence;
        };
        let mut why = Vec::new();
        let mut listed = 0;
        for (name, digest) in files {
            // OpenFOAM's compressed files are checked by their plain name.
            let plain = name.strip_suffix(".gz").unwrap_or(name);
            match e.digest(name).or_else(|| e.digest(plain)) {
                Some(d) if d.eq_ignore_ascii_case(digest) => listed += 1,
                Some(_) => {
                    listed += 1;
                    why.push(format!(
                        "{name} differs from the file the evidence describes"
                    ));
                }
                None => {}
            }
        }
        if listed == 0 {
            let name = files.first().map_or("the mesh file", |f| f.0.as_str());
            why.push(format!("the evidence does not list {name}"));
        }
        why.extend(counts(mesh, cells, e));
        if why.is_empty() {
            Validity::Valid
        } else {
            Validity::Failed(why)
        }
    }
}

/// What the evidence's counts say against `mesh` of `cells` volume cells.
fn counts(mesh: &Mesh, cells: usize, e: &Evidence) -> Vec<String> {
    let mut why = Vec::new();
    if let Some(c) = e.cells
        && c as usize != cells
    {
        why.push(format!("{cells} cells, evidence says {c}"));
    }
    if let Some(b) = e.boundary_faces
        && b as usize != mesh.boundary.len()
    {
        why.push(format!(
            "{} boundary faces, evidence says {b}",
            mesh.boundary.len()
        ));
    }
    if let Some(n) = e.inverted_faces
        && n > 0
    {
        why.push(format!("{n} inverted faces"));
    }
    why
}

/// The digest of `hash` of a file, hex, read in pieces; empty when it
/// cannot be read.
pub fn file_digest(hash: FileHash, path: &Path) -> String {
    hash.of_file(path, &AtomicBool::new(false))
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// The digest of a mesh read from `files` (name and digest of `hash` of
/// each): the file's own, or for several files their listing as `b3sum`
/// or `sha256sum` prints it, hashed.
fn combined(files: &[(String, String)], hash: FileHash) -> String {
    match files {
        [(_, d)] => d.clone(),
        _ => hash.of_bytes(
            files
                .iter()
                .map(|(n, d)| format!("{d}  {n}\n"))
                .collect::<String>()
                .as_bytes(),
        ),
    }
}

/// The digests of `hash` of `files`, remembered in `checked` or taken;
/// empty for a file that cannot be read.
fn digests(files: &[PathBuf], hash: FileHash, checked: Option<&Path>) -> Vec<String> {
    files
        .iter()
        .map(|f| {
            crate::checked::digest(checked, f, hash, &AtomicBool::new(false))
                .ok()
                .flatten()
                .unwrap_or_default()
        })
        .collect()
}

/// The name of a file, as `files` lists it.
fn file_name(f: &Path) -> String {
    f.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

/// The digests of an open mesh's files, taken on a thread of its own
/// after the mesh opened (`Session::hash_after_open`). The open mesh
/// shows meanwhile, its badge [`Validity::Checking`];
/// [`Session::poll_digest`] or [`Session::wait_digest`] puts the
/// digests in place.
#[derive(Clone, Debug)]
pub struct Hashing {
    stop: Arc<AtomicBool>,
    /// The digest of each file once all are taken (empty for a file that
    /// could not be read).
    done: Arc<(Mutex<Option<Vec<String>>>, Condvar)>,
}

impl Hashing {
    /// Hash `files` with `hash` on a thread of its own, remembering them
    /// in `checked` (the settings folder; see [`crate::checked`]).
    fn start(files: Vec<PathBuf>, checked: Option<PathBuf>, hash: FileHash) -> Hashing {
        let stop = Arc::new(AtomicBool::new(false));
        let done = Arc::new((Mutex::new(None), Condvar::new()));
        let (s, d) = (stop.clone(), done.clone());
        std::thread::spawn(move || {
            let mut digests = Vec::with_capacity(files.len());
            for f in &files {
                match crate::checked::digest(checked.as_deref(), f, hash, &s) {
                    Ok(Some(h)) => digests.push(h),
                    Ok(None) => return,
                    Err(_) => digests.push(String::new()),
                }
            }
            let (slot, ready) = &*d;
            if let Ok(mut v) = slot.lock() {
                *v = Some(digests);
                ready.notify_all();
            }
        });
        Hashing { stop, done }
    }

    /// The digests, if taken; `wait` blocks until they are.
    fn take(&self, wait: bool) -> Option<Vec<String>> {
        let (slot, ready) = &*self.done;
        let mut v = slot.lock().ok()?;
        while wait && v.is_none() {
            v = ready.wait(v).ok()?;
        }
        v.take()
    }

    fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Whether two displays are equal, with the values per cell they carry
/// (the quality, the field's values, the cells of the regions) compared
/// by allocation, not value by value: they are made once and shared by
/// every copy of the display, and the preview compares displays on every
/// frame, where comparing millions of values would cost more than the
/// frame.
pub(crate) fn same_display(a: &Display, b: &Display) -> bool {
    fn same<T>(x: &Option<Arc<T>>, y: &Option<Arc<T>>) -> bool {
        match (x, y) {
            (None, None) => true,
            (Some(p), Some(q)) => Arc::ptr_eq(p, q),
            _ => false,
        }
    }
    let bare = |d: &Display| Display {
        quality: None,
        field_values: None,
        region_cells: None,
        stream_traces: None,
        parcel_data: None,
        device_data: None,
        block_cuts: None,
        // The ride moves the camera, not what is drawn (`ride_draw`).
        ride: None,
        // Your own paths are painted by the window over the picture.
        routes: Vec::new(),
        // The plane handles are painted by the window over the picture.
        hide_handles: false,
        // The gas is no surface: the renderer draws it from its grid.
        gas: None,
        ..d.clone()
    };
    same(&a.quality, &b.quality)
        && same(&a.field_values, &b.field_values)
        && same(&a.region_cells, &b.region_cells)
        && same(&a.stream_traces, &b.stream_traces)
        && same(&a.parcel_data, &b.parcel_data)
        && same(&a.device_data, &b.device_data)
        && same(&a.block_cuts, &b.block_cuts)
        // (the mesh gives way to what is shown inside it)
        && a.gas_shown() == b.gas_shown()
        && bare(a) == bare(b)
}

/// The clip planes that move in `new` against `old` (their origin or
/// normal changed, nothing else in the display), or `None` when the
/// change is not only such a move.
fn clip_moves(old: &Display, new: &Display) -> Option<Vec<usize>> {
    if old.clips.len() != new.clips.len() {
        return None;
    }
    let mut moving = Vec::new();
    for (k, (a, b)) in old.clips.iter().zip(&new.clips).enumerate() {
        if a.mode != b.mode || a.enabled != b.enabled {
            return None;
        }
        if a != b {
            moving.push(k);
        }
    }
    let same_otherwise = same_display(
        &Display {
            clips: new.clips.clone(),
            ..old.clone()
        },
        new,
    );
    (same_otherwise && !moving.is_empty()).then_some(moving)
}

/// A clip drag in the window: the planes `moving` have left the place
/// the surface was cut at. Until the exact cut is built (on a thread of
/// its own), the renderer draws the surface built without the moving
/// planes (`base`) and cuts it on the GPU, which shows the cut faces
/// hollow but follows the pointer at once.
#[derive(Clone, Debug, Default)]
pub struct ClipPreview {
    /// The planes (indices into `Display::clips`) that moved.
    pub moving: Vec<usize>,
    /// When a plane last moved.
    changed: Option<Instant>,
    /// The surface without the moving planes, the display it was built
    /// for and its revision.
    base: Option<(Display, Arc<Surface>, u64)>,
    /// The builds running: of the surface without the moving planes, and
    /// of the exact cut (started once the planes rest).
    base_job: Option<SurfaceJob>,
    exact_job: Option<SurfaceJob>,
    /// The thin layer of the cells the moving planes cross
    /// ([`Surface::clip_layer`]), the display it was built for and its
    /// revision, drawn over `base` uncut; and its build. One build runs
    /// at a time and the latest display wins, so on a slow step the cut
    /// follows a little behind the pointer and stays exact (the
    /// maintainer's card of 2026-11-25).
    layer: Option<(Display, Arc<Surface>, u64)>,
    layer_job: Option<SurfaceJob>,
}

/// What the renderer draws ([`Session::drawn`]).
pub struct Drawn<'a> {
    /// The surface (during a clip drag, the one without the moving
    /// planes once built) and its revision.
    pub surface: &'a Surface,
    pub revision: u64,
    /// The planes the renderer cuts `surface` with (`[n, d]`: a point
    /// `p` relative to the surface's origin is cut away where
    /// `n · p + d > 0`); empty without a clip drag.
    pub planes: Vec<[f32; 4]>,
    /// What each of `planes` cuts: 1 the geometries, 2 the results, 3
    /// both ([`crate::targets::Targets::kinds`]).
    pub kinds: Vec<u8>,
    /// The thin layer of a clip drag and its revision, drawn uncut.
    pub layer: Option<(&'a Surface, u64)>,
}

/// A surface built without one clip plane: the display, and the build
/// or the surface once built.
#[derive(Clone, Debug)]
pub(crate) struct ClipBase {
    display: Display,
    job: Option<SurfaceJob>,
    surface: Option<Arc<Surface>>,
}

impl ClipPreview {
    /// How long the planes rest before the exact cut is built, so a
    /// drag does not start a build on every step.
    pub const REST: Duration = Duration::from_millis(120);

    /// The display of the surface without the moving planes: `display`
    /// with them switched off where the surface had them, so moving them
    /// further keeps it.
    fn base_display(&self, built_for: &Display, display: &Display) -> Display {
        let mut d = display.clone();
        for &k in &self.moving {
            if let (Some(c), Some(old)) = (d.clips.get_mut(k), built_for.clips.get(k)) {
                *c = Clip {
                    enabled: false,
                    ..*old
                };
            }
        }
        d
    }
}

/// The slices that move and the iso-surface whose value changes in
/// `new` against `old` (a slice's origin or normal changed, an
/// iso-surface's value, or one iso-surface added; nothing else in the
/// display), or `None` when the change is not only such a one.
fn extras_moves(old: &Display, new: &Display) -> Option<(Vec<usize>, Vec<usize>)> {
    if old.slices.len() != new.slices.len() {
        return None;
    }
    let mut slices = Vec::new();
    for (k, (a, b)) in old.slices.iter().zip(&new.slices).enumerate() {
        if a == b {
            continue;
        }
        let only_moved = crate::Slice {
            origin: b.origin,
            normal: b.normal,
            ..*a
        } == *b;
        if !only_moved || !b.enabled {
            return None;
        }
        slices.push(k);
    }
    let mut isos = Vec::new();
    match new.isos.len().checked_sub(old.isos.len()) {
        Some(0) => {
            for (k, (a, b)) in old.isos.iter().zip(&new.isos).enumerate() {
                if a == b {
                    continue;
                }
                let only_value = crate::Iso {
                    value: b.value,
                    ..a.clone()
                } == *b;
                if !only_value || !b.enabled {
                    return None;
                }
                isos.push(k);
            }
        }
        Some(1) if new.isos[..old.isos.len()] == old.isos[..] => {
            if !new.isos[old.isos.len()].enabled {
                return None;
            }
            isos.push(old.isos.len());
        }
        _ => return None,
    }
    // One iso-surface at a time.
    if isos.len() > 1 || (slices.is_empty() && isos.is_empty()) {
        return None;
    }
    let same_otherwise = same_display(
        &Display {
            slices: new.slices.clone(),
            isos: new.isos.clone(),
            ..old.clone()
        },
        new,
    );
    same_otherwise.then_some((slices, isos))
}

/// A slice drag or a new iso value in the window: the slices `slices`
/// have left the place the surface has them at, the iso-surface `isos`
/// has a value the surface does not show yet. Until their exact faces
/// are built (on a thread of its own, once they rest), the renderer
/// leaves them out and draws them from the fields' grids
/// ([`Session::slice_drawn`], [`Session::iso_drawn`]).
#[derive(Clone, Debug, Default)]
pub struct ExtrasPreview {
    /// The slices (indices into `Display::slices`) that moved.
    pub slices: Vec<usize>,
    /// The iso-surface (index into `Display::isos`) whose value changed.
    pub isos: Vec<usize>,
    /// When a slice or value last changed.
    changed: Option<Instant>,
    /// The grid of the field shown, the planes are coloured from.
    grid: Option<Arc<SliceGrid>>,
    /// The grid of the iso-surface's field.
    iso_grid: Option<Arc<IsoGrid>>,
    /// The iso-surface's grid relative to its value (the value and the
    /// texels), kept while neither changes.
    iso_texels: Option<(f64, Arc<IsoTexels>)>,
    /// The build of the extras running (the latest display winning).
    job: Option<SurfaceJob>,
}

/// The clip planes of `d` as a preview's shader takes them (`[n, d]`
/// relative to `origin`: a point `p` is cut away where `n · p + d > 0`).
fn preview_clips(d: &Display, origin: [f64; 3], item: Item) -> Vec<[f32; 4]> {
    d.active_clips()
        .filter(|c| c.targets.cuts(item))
        .map(|c| {
            let n = c.normal;
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let n = n.map(|x| x / len);
            let dd: f64 = (0..3).map(|k| n[k] * (origin[k] - c.origin[k])).sum();
            [n[0] as f32, n[1] as f32, n[2] as f32, dd as f32]
        })
        .collect()
}

/// A preview grid of one field's values ([`crate::slice_preview`]),
/// built on a thread of its own so the window never waits for it: a
/// drag that comes before it is done keeps the old faces meanwhile.
struct GridSlot<T> {
    /// The values it is made of (kept from being freed, so a new set of
    /// values never takes their address).
    values: std::sync::Weak<crate::field::FieldValues>,
    origins: ([f64; 3], f64),
    done: Arc<Mutex<Option<Arc<T>>>>,
}

impl<T> Clone for GridSlot<T> {
    fn clone(&self) -> Self {
        GridSlot {
            values: self.values.clone(),
            origins: self.origins,
            done: self.done.clone(),
        }
    }
}

impl<T> std::fmt::Debug for GridSlot<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GridSlot")
            .field("origins", &self.origins)
            .finish_non_exhaustive()
    }
}

impl<T: Send + Sync + 'static> GridSlot<T> {
    /// The grid of `values` for `origins` once built; starts `build` (on
    /// a thread, or here with `wait`) where `slot` holds another.
    fn get(
        slot: &mut Option<Self>,
        values: &Arc<crate::field::FieldValues>,
        origins: ([f64; 3], f64),
        wait: bool,
        build: impl FnOnce() -> T + Send + 'static,
    ) -> Option<Arc<T>> {
        let same = slot.as_ref().is_some_and(|s| {
            std::ptr::eq(s.values.as_ptr(), Arc::as_ptr(values)) && s.origins == origins
        });
        if !same {
            let done = Arc::new(Mutex::new(None));
            *slot = Some(GridSlot {
                values: Arc::downgrade(values),
                origins,
                done: done.clone(),
            });
            let put = move |g: T| {
                if let Ok(mut d) = done.lock() {
                    *d = Some(Arc::new(g));
                }
            };
            if wait {
                put(build());
            } else {
                std::thread::spawn(move || put(build()));
            }
        }
        slot.as_ref()?.done.lock().ok()?.clone()
    }
}

/// The preview grid of the field shown (`values`) on the mesh of `m`.
fn slice_grid(
    slot: &mut Option<GridSlot<SliceGrid>>,
    m: &OpenMesh,
    values: &Arc<crate::field::FieldValues>,
    wait: bool,
) -> Option<Arc<SliceGrid>> {
    let origins = (m.surface.origin, m.surface.value_origin);
    let (mesh, fields, v) = (m.mesh.clone(), m.fields.clone(), values.clone());
    GridSlot::get(slot, values, origins, wait, move || {
        let _phase = murmel_mesh::profile::span("slice.grid");
        SliceGrid::of(
            fields.voxels(&mesh),
            &v,
            &mesh,
            &fields,
            origins.0,
            origins.1,
        )
    })
}

/// The preview grid of an iso-surface's field (`values`) on the mesh of
/// `m`.
fn iso_grid(
    slot: &mut Option<GridSlot<IsoGrid>>,
    m: &OpenMesh,
    values: &Arc<crate::field::FieldValues>,
    wait: bool,
) -> Option<Arc<IsoGrid>> {
    let origins = (m.surface.origin, m.surface.value_origin);
    let (mesh, fields, v) = (m.mesh.clone(), m.fields.clone(), values.clone());
    GridSlot::get(slot, values, origins, wait, move || {
        let _phase = murmel_mesh::profile::span("iso.grid");
        IsoGrid::of(fields.voxels(&mesh), &v, &mesh, &fields, origins.0)
    })
}

/// A surface built on a thread of its own for `display`: a whole one, or
/// the extras of one ([`Surface::extras_part`]) whose own faces are build
/// `key`.
#[derive(Clone, Debug)]
struct SurfaceJob {
    display: Display,
    key: u64,
    done: Arc<(Mutex<Option<Surface>>, Condvar)>,
}

impl SurfaceJob {
    fn start(m: &OpenMesh, tokens: &Tokens, display: Display) -> SurfaceJob {
        let (mesh, fields, tokens, d) = (
            m.mesh.clone(),
            m.fields.clone(),
            tokens.clone(),
            display.clone(),
        );
        Self::spawn(display, 0, move || {
            Surface::build_with(&mesh, Some(&fields), &tokens, &d)
        })
    }

    /// The thin layer of the clip planes `moving` of `display` on the
    /// mesh of `m` ([`Surface::clip_layer`]).
    fn layer(m: &OpenMesh, tokens: &Tokens, display: Display, moving: Vec<usize>) -> SurfaceJob {
        let (mesh, fields, tokens, d) = (
            m.mesh.clone(),
            m.fields.clone(),
            tokens.clone(),
            display.clone(),
        );
        Self::spawn(display, 0, move || {
            Surface::clip_layer(&mesh, &fields, &tokens, &d, &moving)
        })
    }

    /// The extras of `display` for the surface of `m`.
    fn extras(m: &OpenMesh, tokens: &Tokens, display: Display) -> SurfaceJob {
        let (mesh, fields, tokens, d, header) = (
            m.mesh.clone(),
            m.fields.clone(),
            tokens.clone(),
            display.clone(),
            m.surface.header(),
        );
        Self::spawn(display, m.surface.key.0, move || {
            Surface::extras_part(header, &mesh, Some(&fields), &tokens, &d)
        })
    }

    fn spawn(display: Display, key: u64, build: impl FnOnce() -> Surface + Send + 'static) -> Self {
        let done = Arc::new((Mutex::new(None), Condvar::new()));
        let out = done.clone();
        std::thread::spawn(move || {
            let s = build();
            let (lock, ready) = &*out;
            if let Ok(mut v) = lock.lock() {
                *v = Some(s);
                ready.notify_all();
            }
        });
        SurfaceJob { display, key, done }
    }

    /// Whether the surface is built (and not taken yet).
    #[cfg(test)]
    fn ready(&self) -> bool {
        self.done.0.lock().is_ok_and(|v| v.is_some())
    }

    /// The surface once built (waiting for it with `wait`).
    fn take(&self, wait: bool) -> Option<Surface> {
        let (lock, ready) = &*self.done;
        let mut v = lock.lock().ok()?;
        while wait && v.is_none() {
            v = ready.wait(v).ok()?;
        }
        v.take()
    }
}

/// Find the regions' cells on the open mesh when they changed: on the
/// blocks of an overview read for them, without their halo; an overview
/// whose blocks are not read yet has no cells for them, and shows whole
/// meanwhile.
fn find_regions(display: &mut Display, m: &OpenMesh) {
    match (&m.overview, &m.blocks) {
        (Some(_), None) => display.region_cells = None,
        (_, blocks) => crate::region::ensure_on(
            display,
            &m.mesh,
            blocks.as_ref().map(|b| &b.subset.halo[..]),
        ),
    }
}

/// Forget what names the cells of the mesh shown before `mesh` (another
/// set of an overview's blocks, or the overview): picked, hidden,
/// isolated and coloured cells and faces, the quality, the values and
/// streamlines found on them, the regions' cells; probes and measurements
/// are pointed at `mesh` ([`anchor_to`]).
pub(crate) fn forget_cells(d: &mut Display, mesh: &Mesh, halo: Option<&[bool]>) {
    let names_cells = |i: &Item| matches!(i, Item::Cell(_) | Item::Face(_));
    d.selection.retain(|i| !names_cells(i));
    d.isolated.retain(|i| !names_cells(i));
    d.hidden.retain(|i| !names_cells(i));
    d.colors.retain(|i, _| !names_cells(i));
    d.quality = None;
    d.field_values = None;
    d.stream_traces = None;
    d.region_cells = None;
    d.heal = None;
    anchor_to(d, mesh, halo);
}

/// Point the probes and measurements of `display` at the cells of `mesh`
/// (another set of an overview's blocks): each probe's cell is found
/// again from its point, among the cells not of the `halo` (a halo cell
/// lacks some of its neighbours, so its values would not be the whole
/// mesh's; such a probe reads its own block, [`crate::probe_blocks`]),
/// and the node, edge and face numbers, which were the other cells', are
/// dropped.
pub(crate) fn anchor_to(display: &mut Display, mesh: &Mesh, halo: Option<&[bool]>) {
    let clear = |a: &mut crate::measure::Anchor| {
        a.node = None;
        a.edge = None;
        a.face = None;
    };
    for m in &mut display.measurements {
        for a in &mut m.points {
            clear(a);
            a.cell = None;
        }
    }
    for p in &mut display.probes {
        clear(&mut p.at);
        p.at.cell = locate_shown(mesh, p.at.point, halo);
    }
}

/// Compute the cell quality of `mesh` the first time colour mode quality
/// needs it; it is kept until another mesh opens.
fn ensure_quality(display: &mut Display, mesh: &Mesh) {
    if display.color_by == ColorBy::Quality && display.quality.is_none() {
        display.quality = Some(std::sync::Arc::new(Quality::compute(mesh)));
    }
}

/// The display a new mesh opens with: everything shown, nothing selected
/// and no saved views, measurements, probes, slices or iso-surfaces (they
/// are in the old mesh's coordinates); the colouring stays. The field
/// colouring stays when the new mesh has the field (the next time step of
/// the same case), else it falls back to solid.
///
/// The patches start from the colours their names had before
/// ([`crate::patch_colors::assign`]: the surface file's, else `memory`'s,
/// else free palette colours), all switched on.
fn display_for_new_mesh(
    old: &Display,
    mesh: &Mesh,
    fields: &FieldSet,
    tokens: &Tokens,
    memory: &crate::patch_colors::Memory,
) -> Display {
    let mut d = old.clone();
    d.hidden.clear();
    d.selection.clear();
    d.isolated.clear();
    d.colors.clear();
    d.patch_colors = crate::patch_colors::assign(mesh, tokens, memory);
    // The feature lines a surface file brought; the eyes stay as set.
    d.edge_lines.lines = mesh
        .features
        .as_ref()
        .filter(|_| mesh.cell_count() == 0 && !mesh.boundary.is_empty())
        .map(|f| std::sync::Arc::new(f.clone()));
    d.edge_lines.preview = None;
    d.edge_lines.selected.clear();
    d.edge_lines.hover = None;
    d.heal = None;
    d.solid = None;
    d.color_off.clear();
    d.sides.forget_items();
    d.clips.clear();
    d.threshold = None;
    d.quality = None;
    d.views.clear();
    d.measurements.clear();
    d.probes.clear();
    d.slices.clear();
    d.isos.clear();
    d.arrows = None;
    d.streams.clear();
    d.stream_traces = None;
    d.ride = None;
    d.ride_draw = None;
    d.routes.clear();
    d.surfaces.clear();
    d.added.clear();
    d.cutouts.clear();
    d.datums.clear();
    d.color_before = None;
    d.schlieren = None;
    d.liquid = d.start_liquid.clone().and_then(|mut l| {
        l.field = crate::liquid::find_field(mesh, fields)?;
        Some(l)
    });
    d.gas = None;
    d.parcels = None;
    d.parcel_data = None;
    d.devices = None;
    d.device_data = None;
    d.field_values = None;
    d.regions.clear();
    d.region_cells = None;
    d.probe_findings = None;
    // A new mesh's geometry starts afresh, at the opacity chosen.
    d.mesh_surface = d.mesh_surface.for_new_mesh(d.start_surface);
    d.inner_faces = None;
    d.geometry = crate::geometry::Geometry {
        shown: !d.start_surface,
        opacity: d.geometry.opacity,
        ..Default::default()
    };
    keep_field(&mut d, fields);
    start_coloring(&mut d, old.color_by, fields);
    d
}

/// The window's colouring of a mesh just opened ([`Display::start_color`]):
/// a field colouring that stayed is kept, a result with a velocity shows
/// its magnitude, and without one the start colouring takes the place of a
/// field colouring that found no field.
fn start_coloring(d: &mut Display, was: ColorBy, fields: &FieldSet) {
    let Some(start) = d.start_color else { return };
    if d.color_by == ColorBy::Field {
        return;
    }
    if let Some(name) = fields.velocity().map(str::to_string) {
        if let Some(st) = &d.start_style {
            d.field_styles
                .entry(name.clone())
                .or_insert_with(|| st.clone());
        }
        d.color_by = ColorBy::Field;
        d.field = Some(crate::field::FieldChoice {
            name,
            component: Component::Magnitude,
        });
    } else if was == ColorBy::Field {
        d.color_by = start;
    }
}

/// The field colouring stays when `fields` has the field, else it falls
/// back to solid.
fn keep_field(d: &mut Display, fields: &FieldSet) {
    if d.field
        .as_ref()
        .is_some_and(|c| fields.get(&c.name).is_none())
    {
        d.field = None;
        if d.color_by == ColorBy::Field {
            d.color_by = ColorBy::Solid;
        }
    }
    if d.color_by == ColorBy::Field && d.field.is_none() {
        d.color_by = ColorBy::Solid;
    }
}

/// The surface of what is drawn without a mesh: the added geometries and
/// the spray's files of `display`; `None` when none shows. It is relative
/// to the world's origin, as a porous structure and particles without a
/// mesh are.
fn scene_surface(tokens: &Tokens, display: &Display) -> Option<Surface> {
    if !display.extras_shown() {
        return None;
    }
    let mut s = Surface::build_with(&Mesh::default(), None, tokens, display);
    let mut b = Bounds::empty();
    for p in s
        .positions
        .iter()
        .chain(&s.edge_positions)
        .chain(&s.stream_positions)
        .chain(&s.thick_positions)
    {
        b.add(p.map(f64::from));
    }
    if b.is_empty() {
        return None;
    }
    s.radius = reach(&b).max(1e-9);
    s.bounds = Some(b);
    Some(s)
}

/// The box of the added geometries (the scenery only when there is
/// nothing else) and the spray's files of `display`, shown or not and
/// before any cut, so a clip plane keeps its range while it moves.
fn scene_box(display: &Display) -> Option<Bounds> {
    let shapes = |scenery: bool| {
        display
            .added
            .iter()
            .filter(move |g| g.scenery == scenery)
            .filter_map(|g| g.shape.as_ref().map(|s| s.0.bounds))
            .filter(|b| !b.is_empty())
            .fold(None, |a, b| joined(a, Some(b)))
    };
    let parcels = display.parcel_data.as_deref().map(|p| {
        let mut b = Bounds::empty();
        p.points.iter().for_each(|&at| b.add(at));
        b
    });
    let devices = display.device_data.as_deref().and_then(|d| d.bounds());
    [shapes(false), parcels.filter(|b| !b.is_empty()), devices]
        .into_iter()
        .fold(None, joined)
        .or_else(|| shapes(true))
}

/// A mesh with nothing in it ([`Session::mesh_or_empty`]).
pub(crate) fn empty_mesh() -> &'static Mesh {
    static EMPTY: std::sync::OnceLock<Mesh> = std::sync::OnceLock::new();
    EMPTY.get_or_init(Mesh::default)
}

/// How far the box `b` reaches from the world's origin.
fn reach(b: &Bounds) -> f64 {
    if b.is_empty() {
        return 0.0;
    }
    (0..3)
        .map(|k| b.min[k].abs().max(b.max[k].abs()).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// The box around both.
fn joined(a: Option<Bounds>, b: Option<Bounds>) -> Option<Bounds> {
    match (a, b) {
        (Some(mut a), Some(b)) => {
            a.add(b.min);
            a.add(b.max);
            Some(a)
        }
        (a, b) => a.or(b),
    }
}

/// The display (with the quality or field values it colours by) and the
/// surface of a new mesh, from its display `base`.
fn prepare(
    mut base: Display,
    mesh: &Mesh,
    fields: &FieldSet,
    overview: Option<&Overview>,
    tokens: &Tokens,
) -> (Display, Surface) {
    crate::block_boxes::ensure(&mut base, overview);
    base.surface_model = mesh.cell_count() == 0 && overview.is_none();
    settle_surface(&mut base);
    crate::mesh_surface::ensure(&mut base, mesh);
    crate::region::ensure(&mut base, mesh);
    ensure_quality(&mut base, mesh);
    crate::field::ensure_field(&mut base, mesh, fields);
    // A surface file with small features shows its problem zones (and
    // its caps as a preview) at once, as its lines do.
    if crate::zones::stale(&base) {
        let surface = crate::zones::wanted(&base)
            .then(|| crate::features::surface_of(mesh).ok().map(Arc::new))
            .flatten();
        crate::zones::ensure(&mut base, surface.as_ref(), mesh.boundary.len());
    }
    let _t = murmel_mesh::profile::span("open.surface");
    let surface = Surface::build_with(mesh, Some(fields), tokens, &base);
    (base, surface)
}

/// An STL or STEP file is its own surface: when one opens in a session
/// that starts meshes as their surface, it shows as itself.
fn settle_surface(d: &mut Display) {
    if d.surface_model && d.mesh_surface.shown {
        d.show_mesh(true);
    }
}

/// The size and modification time of a file, `None` when it is missing.
type Stamp = Option<(u64, Option<SystemTime>)>;

fn stamp(p: &Path) -> Stamp {
    std::fs::metadata(p)
        .ok()
        .map(|m| (m.len(), m.modified().ok()))
}

/// A mesh read with its fields, its evidence and the digests of its
/// files, not yet open: [`load`] makes it on any thread, and
/// [`Session::open`] takes it from `Session::preloaded`.
#[derive(Clone, Debug)]
pub struct Loaded {
    pub path: PathBuf,
    pub mesh: Mesh,
    pub fields: FieldSet,
    pub evidence: Option<Evidence>,
    pub evidence_problem: Option<MeshError>,
    /// The hash of `files` and `digest` (see [`OpenMesh::hash`]).
    pub hash: FileHash,
    pub files: Vec<(String, String)>,
    pub digest: String,
    pub validity: Validity,
    /// The files are not hashed yet (`load_with` without `hash`).
    pub pending: bool,
    /// Read as an overview ([`OpenMesh::overview`]).
    pub overview: Option<Overview>,
    /// How it was asked to fit the memory budget.
    pub fit: Fit,
    /// The resolution the faces of a STEP file were to be cut at.
    pub resolution: Resolution,
    /// Each file read and the evidence beside them, as they were then.
    stamps: Vec<(PathBuf, Stamp)>,
    prepared: Option<Prepared>,
    /// The derived and calculated fields already made again of these
    /// fields, in order (read ahead as the next step of a series,
    /// [`StepAhead`]); `None`: not made.
    remade: Option<Vec<crate::derive::Made>>,
}

/// What reading the next step of a time series ahead needs: taken from
/// the session on the window's thread ([`Session::step_ahead`]), run on
/// a thread of its own ([`StepAhead::load`]). The step read is put in
/// `Session::preloaded`, which [`Session::open_step`] takes when it is
/// of that path and its files have not changed: the read, the derived
/// fields and, when the display has not changed since, the surface are
/// then ready.
#[derive(Clone, Debug)]
pub struct StepAhead {
    path: PathBuf,
    fit: Fit,
    hash: bool,
    made: Vec<crate::derive::Made>,
    display: Display,
    blocks: bool,
    tokens: Tokens,
}

impl StepAhead {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Read the step, make its derived fields again and build its
    /// surface for the display it was taken with.
    pub fn load(self) -> Result<Loaded, MeshError> {
        let mut l = load_checked(&self.path, self.hash, None, self.fit, Resolution::default())?;
        for m in &self.made {
            if let Ok((set, _)) = l.fields.remake(&l.mesh, m.clone()) {
                l.fields = set;
            }
        }
        l.remade = Some(self.made);
        let base = step_base(&self.display, self.blocks, &l.mesh, &l.fields);
        let (display, surface) = prepare(
            base.clone(),
            &l.mesh,
            &l.fields,
            l.overview.as_ref(),
            &self.tokens,
        );
        l.prepared = Some(Prepared {
            base,
            tokens: self.tokens,
            display,
            surface,
        });
        Ok(l)
    }
}

/// The display another step of the same mesh opens with, before its
/// quality or field values: the one shown, without what the old values
/// made.
fn step_base(display: &Display, blocks: bool, mesh: &Mesh, fields: &FieldSet) -> Display {
    let mut base = display.clone();
    base.field_values = None;
    base.stream_traces = None;
    base.quality = None;
    base.region_cells = None;
    // The values of the probes read in blocks were the step before's.
    base.probe_findings = None;
    if blocks {
        forget_cells(&mut base, mesh, None);
    }
    keep_field(&mut base, fields);
    base
}

/// The surface of a loaded mesh, built for a display and tokens.
#[derive(Clone, Debug)]
struct Prepared {
    /// The display the mesh opens with, before quality or field values.
    base: Display,
    tokens: Tokens,
    display: Display,
    surface: Surface,
}

/// Read a mesh, its fields and the evidence beside it, and hash its files.
pub fn load(path: &Path) -> Result<Loaded, MeshError> {
    load_with(path, true)
}

/// As [`load`]; without `hash` the files are not hashed: the digests stay
/// empty and the badge checking until the session that opens the mesh has
/// taken them ([`Hashing`]).
pub fn load_with(path: &Path, hash: bool) -> Result<Loaded, MeshError> {
    load_checked(path, hash, None, Fit::Whole, Resolution::default())
}

/// Read the mesh at `path` as `fit` asks: whole, or as an overview of a
/// blocked VTKHDF file whose whole read needs more than the budget (from
/// its structure: [`murmel_mesh::vtkhdf::Size::open_bytes`]).
fn read_fitting(
    path: &Path,
    hash: bool,
    fit: Fit,
    resolution: Resolution,
) -> Result<(Mesh, murmel_mesh::Results, Option<Overview>), MeshError> {
    use murmel_mesh::vtkhdf;
    let over = path.is_file()
        && vtkhdf::is_vtkhdf(path)
        && match fit {
            Fit::Whole => false,
            Fit::Overview => true,
            Fit::Within(budget) => {
                let size = vtkhdf::size_of(path)?;
                size.blocked && size.open_bytes() > budget
            }
        };
    if over {
        let (mesh, results, overview) = vtkhdf::read_overview(path, hash)?;
        return Ok((mesh, results, Some(overview)));
    }
    if fit == Fit::Overview {
        return Err(MeshError::new(
            "BLOCK004",
            format!(
                "{} is not a blocked VTKHDF file, so it cannot open as an overview",
                path.display()
            ),
        ));
    }
    let (mesh, results) = murmel_mesh::read_results_at(path, hash, resolution)?;
    Ok((mesh, results, None))
}

/// As [`load_with`], with the files checked before remembered in
/// `checked` (the settings folder; see [`crate::checked`]): a mesh file
/// unchanged since it was hashed is read without hashing it again, and
/// the files hashed now are remembered. `fit` says how a mesh beyond the
/// memory budget opens, `resolution` how finely the faces of a STEP file
/// are cut (nothing for other files).
pub fn load_checked(
    path: &Path,
    hash: bool,
    checked: Option<&Path>,
    fit: Fit,
    resolution: Resolution,
) -> Result<Loaded, MeshError> {
    // The evidence beside a mesh of one file says before the read which
    // hash its files need: older evidence (1.0) recorded SHA-256, which
    // the readers do not take beside the parsing.
    let early = path
        .is_file()
        .then(|| Evidence::beside(path).ok().flatten())
        .flatten();
    let read_hash = hash
        && early
            .as_ref()
            .is_none_or(|e| e.file_hash == FileHash::Blake3);
    // A mesh of one file, checked before and unchanged since, is read
    // without hashing; the stamp tells later whether the digest the
    // reader takes may be remembered.
    let (known, before) = match checked {
        Some(dir) if read_hash && path.is_file() => (
            crate::checked::lookup(dir, path, FileHash::Blake3),
            crate::checked::Stamp::of(path),
        ),
        _ => (None, None),
    };
    let t = murmel_mesh::profile::span("open.read");
    let (mut mesh, results, overview) =
        read_fitting(path, read_hash && known.is_none(), fit, resolution)?;
    drop(t);
    let cells = cells_of(&mesh, overview.as_ref());
    let one_file = |mesh: &Mesh| match mesh.files.as_slice() {
        [f] => std::fs::canonicalize(f).ok() == std::fs::canonicalize(path).ok(),
        _ => false,
    };
    if let Some(d) = &known
        && one_file(&mesh)
    {
        mesh.file_blake3 = vec![d.clone()];
    }
    // The digest the reader took of a mesh of one file.
    if let (Some(dir), Some(b), None, [d]) = (checked, &before, &known, mesh.file_blake3.as_slice())
        && one_file(&mesh)
    {
        crate::checked::remember(dir, path, b, FileHash::Blake3, d);
    }
    // An overview's fields span the volume's range, from the block
    // ranges.
    let ranges = overview.iter().flat_map(crate::blocks::volume_ranges);
    let fields = FieldSet::new(results).with_volume_ranges(ranges);
    // The evidence sits beside the mesh file: beside the .vtu, or in the
    // polyMesh folder among its files.
    let first = mesh
        .files
        .first()
        .cloned()
        .unwrap_or_else(|| path.to_path_buf());
    let (evidence, evidence_problem) = match Evidence::beside(&first) {
        Ok(e) => (e, None),
        Err(e) => (None, Some(e)),
    };
    if let Some(e) = &evidence {
        mesh.apply_evidence_roles(e);
    }
    let file_hash = evidence.as_ref().map_or(FileHash::Blake3, |e| e.file_hash);
    // The readers take the BLAKE3 hash of the bytes they read; a file
    // they did not hash, or one the evidence needs another hash of, is
    // read again here. Without `hash`, the session hashes them later.
    let taken: Vec<String> = match (hash, file_hash) {
        (false, _) => vec![String::new(); mesh.files.len()],
        (true, FileHash::Blake3) => mesh
            .files
            .iter()
            .enumerate()
            .map(
                |(i, f)| match mesh.file_blake3.get(i).filter(|d| d.len() == 64) {
                    Some(d) => d.clone(),
                    None => digests(std::slice::from_ref(f), file_hash, checked).remove(0),
                },
            )
            .collect(),
        (true, h) => digests(&mesh.files, h, checked),
    };
    let files: Vec<(String, String)> = mesh.files.iter().map(|f| file_name(f)).zip(taken).collect();
    let (digest, validity) = if hash {
        let v = Validity::check(
            &files,
            &mesh,
            cells,
            evidence.as_ref(),
            evidence_problem.as_ref(),
        );
        (combined(&files, file_hash), v)
    } else {
        let v = Validity::before_hash(&mesh, cells, evidence.as_ref(), evidence_problem.as_ref());
        (String::new(), v)
    };
    let evidence_path = first.parent().map(|d| d.join("mesh-evidence.json"));
    let stamps = mesh
        .files
        .iter()
        .chain(evidence_path.as_ref())
        .map(|f| (f.clone(), stamp(f)))
        .collect();
    Ok(Loaded {
        path: path.to_path_buf(),
        mesh,
        fields,
        evidence,
        evidence_problem,
        hash: file_hash,
        files,
        digest,
        validity,
        pending: !hash,
        overview,
        fit,
        resolution,
        stamps,
        prepared: None,
        remade: None,
    })
}

impl Loaded {
    /// Build in advance the surface the mesh opens with in a session of
    /// `display` and `tokens` (used if they are unchanged when it opens).
    /// `memory` is the session's [`Session::patch_memory`], which the
    /// patches' colours start from.
    pub fn prepare(
        &mut self,
        display: &Display,
        tokens: &Tokens,
        memory: &crate::patch_colors::Memory,
    ) {
        let base = display_for_new_mesh(display, &self.mesh, &self.fields, tokens, memory);
        let (display, surface) = prepare(
            base.clone(),
            &self.mesh,
            &self.fields,
            self.overview.as_ref(),
            tokens,
        );
        self.prepared = Some(Prepared {
            base,
            tokens: tokens.clone(),
            display,
            surface,
        });
    }

    /// Whether its files and evidence are as they were when it was read.
    pub fn is_fresh(&self) -> bool {
        self.stamps.iter().all(|(f, s)| stamp(f) == *s)
    }
}

/// The mesh, fields and colours a surface's own faces were built from,
/// and that build's key. The faces can stay only while all are the same:
/// a field defined again, a new time step or other colours change them
/// with the display unchanged.
#[derive(Clone, Debug)]
struct BuiltFrom {
    key: u64,
    /// Weak, so an old mesh is not kept (its place stays taken, so no
    /// other mesh can come to have the same address).
    mesh: std::sync::Weak<Mesh>,
    fields: std::sync::Weak<FieldSet>,
    tokens: Tokens,
}

impl BuiltFrom {
    fn of(m: &OpenMesh, tokens: &Tokens) -> Self {
        BuiltFrom {
            key: m.surface.key.0,
            mesh: Arc::downgrade(&m.mesh),
            fields: Arc::downgrade(&m.fields),
            tokens: tokens.clone(),
        }
    }

    /// Whether `m`'s surface is still this build, from the same inputs
    /// (any other build of a surface has another key).
    fn is(&self, m: &OpenMesh, tokens: &Tokens) -> bool {
        self.key == m.surface.key.0
            && std::ptr::eq(self.mesh.as_ptr(), Arc::as_ptr(&m.mesh))
            && std::ptr::eq(self.fields.as_ptr(), Arc::as_ptr(&m.fields))
            && self.tokens == *tokens
    }
}

/// The most materials drawn at once: the look's and fifteen items' own.
pub const MAX_MATERIALS: usize = 16;

/// The materials a frame draws and where ([`Session::material_slots`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaterialSlots {
    /// Slot 0 the look of every surface, then the items' own.
    pub table: Vec<crate::look::Material>,
    /// The slot of the mesh's own faces.
    pub mesh: u8,
    /// Faces (ranges of the surface's `indices`) of the extras and their
    /// slot; faces in none take slot 0.
    pub ranges: Vec<(std::ops::Range<u32>, u8)>,
}

impl MaterialSlots {
    /// Which faces take which slot, apart from the values (a renderer
    /// builds its buffers again only when this changes).
    pub fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.mesh.hash(&mut h);
        for (r, k) in &self.ranges {
            r.start.hash(&mut h);
            r.end.hash(&mut h);
            k.hash(&mut h);
        }
        h.finish()
    }
}

#[derive(Clone, Debug)]
pub struct Session {
    pub tokens: Tokens,
    pub mesh: Option<OpenMesh>,
    pub camera: Camera,
    /// Colouring, hidden items and selection of the open mesh.
    pub display: Display,
    pub navigation: Navigation,
    pub theme: Theme,
    /// The user's mesh colours, already laid over `tokens`.
    pub colors: MeshColors,
    /// Where the window shows the view cube.
    pub view_cube: CubeSettings,
    /// Viewport size in pixels, for aspect, pan and zoom.
    pub viewport: [f64; 2],
    /// Bumped whenever the surface changes, so renderers re-upload.
    pub surface_revision: u64,
    /// Whether the window lets agents drive it (`settings.set_agents`).
    pub agents: bool,
    /// Where settings tools write; `None` disables them.
    pub config_dir: Option<PathBuf>,
    /// Whether the `flow.*` tools wait until the volume of a flow space is
    /// worked out. The window does not: it shows the volume once it is there.
    pub flow_waits: bool,
    /// Where new items start (`settings.set_default`, settings.toml).
    pub defaults: crate::defaults::Defaults,
    /// Your formulas (`settings.keep_formula`, settings.toml).
    pub formulas: Vec<crate::calc::Formula>,
    /// The units values are shown in: your defaults (`[units]` in
    /// settings.toml) and the ones chosen for now ([`crate::shown_units`]).
    pub units: crate::shown_units::Units,
    /// The MurmelCraft the settings read are of (`version` in
    /// settings.toml); `None`: one before 2027. Not this one: the window
    /// asks whether to reuse them (`settings.carry_over`).
    pub settings_version: Option<String>,
    /// Your named export looks (`export.preset_save`,
    /// `[export_presets.<name>]` in settings.toml).
    pub export_presets: crate::export_look::Presets,
    /// Your keyboard shortcuts (`settings.set_keys`, `[keys]` in
    /// settings.toml): the keys of the commands you changed.
    pub keys: crate::keys::KeyMap,
    /// When tips appear (`settings.set_help`, `[help]` in settings.toml).
    pub help: crate::settings::Help,
    /// How tall the model tree's rows are (`settings.set_tree`, `[tree]`).
    pub tree: crate::settings::Tree,
    /// What the window shows while work goes on (`settings.set_busy`,
    /// `[busy]`).
    pub busy: crate::settings::BusySettings,
    /// The page of export.pdf and Print (`[page]`).
    pub page: crate::settings::PageSetup,
    /// The SpaceMouse's settings (`settings.set_spacemouse`,
    /// `[spacemouse]` in settings.toml).
    pub spacemouse: crate::spacemouse::SpaceMouse,
    /// The SpaceMouse the window reads now, if any (`spacemouse.status`):
    /// the source and the device's name.
    pub spacemouse_device: Option<(String, String)>,
    /// A reconnect asked for (`spacemouse.reconnect`); the window takes
    /// it on its next frame, as switching the SpaceMouse off and on.
    pub spacemouse_reconnect: bool,
    /// How the window's link to the SpaceMouse went (`spacemouse.status`).
    pub spacemouse_link: crate::spacemouse::Link,
    /// The ride under way (`ride.go`, [`crate::ride`]), and the way of
    /// the ride set, made once.
    pub riding: Option<crate::ride::Riding>,
    pub(crate) ride_kept: Option<crate::ride::Way>,
    pub(crate) ride_walls: Option<crate::ride::Walls>,
    /// Where each path of your own touches a wall.
    pub(crate) route_marked: Vec<Option<crate::route::Marked>>,
    /// The readout's field along the way.
    pub(crate) ride_profile: Option<crate::ride::Profile>,
    /// The file of its object, read once.
    pub(crate) ride_own: Option<crate::rider::OwnRead>,
    /// The undo and redo steps of the open mesh.
    pub journal: Journal,
    /// A mesh read in advance (the window reads a large one on a thread
    /// of its own), which the next `mesh.open` of its path takes.
    pub preloaded: Option<Loaded>,
    /// The open STEP file cut at another resolution in advance, on a thread
    /// of its own ([`Session::set_step_resolution`] takes it).
    pub recut: Option<Recut>,
    /// The part of the open STEP file the flow space is taken out of, ready
    /// to look for openings ([`crate::flow_space`]).
    pub(crate) flow_ready: Option<Arc<crate::flow_space::Ready>>,
    /// Open a mesh before the SHA-256 of its files is taken, and take it
    /// on a thread of its own afterwards (the window: hashing a large
    /// file can take longer than reading it). Off, `mesh.open` returns
    /// with the digest, as the command line and agents expect.
    pub hash_after_open: bool,
    /// The SHA-256 of the open mesh's files being taken.
    pub hashing: Option<Hashing>,
    /// Remember the SHA-256 of the files hashed in `config_dir`, and take
    /// it from there for a file unchanged since ([`crate::checked`]; the
    /// window and the command line).
    pub remember_checked: bool,
    /// Add each file opened to File ▸ Open recent (`recent.toml` in
    /// `config_dir`; the window). Off, opening leaves the list as it is,
    /// as scripts and agents expect.
    pub remember_recent: bool,
    /// The patch colours remembered by patch name
    /// ([`crate::patch_colors`]), which a mesh's patches start from.
    pub patch_memory: crate::patch_colors::Memory,
    /// Keep `patch_memory` in `patch-colors.toml` in `config_dir` (the
    /// window). Off, the colours are remembered for the session only.
    pub remember_colors: bool,
    /// Build the cut of a moving clip plane on a thread of its own (the
    /// window, the user's choice for the clip drag): a change of `display`
    /// that only moves or turns clip planes leaves the surface as it is
    /// and starts a [`ClipPreview`]; the renderer clips on the GPU until
    /// the exact cut is in place. Off, every change builds the surface
    /// before it returns, as the command line and agents expect.
    pub defer_clips: bool,
    /// The clip planes moving while their exact cut is built.
    pub preview: Option<ClipPreview>,
    /// The surface without one clip plane, built ahead of a drag of that
    /// plane ([`Session::warm_clip`]) or kept from the last drag, so the
    /// next drag starts from it.
    pub(crate) clip_base: Option<ClipBase>,
    /// What the mesh's own faces of the surface were last built from in
    /// [`Session::redraw`], so a change of the extras alone can keep them.
    built_from: Option<BuiltFrom>,
    /// The slices moving in the window while their exact faces are built
    /// ([`crate::slice_preview`]; with `defer_clips`).
    pub extras_preview: Option<ExtrasPreview>,
    /// The preview grid of the field shown, kept for the next drag.
    slice_grid: Option<GridSlot<SliceGrid>>,
    /// The line-of-sight schlieren image's work between frames
    /// ([`crate::sight`]).
    pub(crate) sight: crate::sight::SightSlot,
    /// The grid of the gas last drawn ([`crate::gas`]).
    pub(crate) gas: crate::gas::GasSlot,
    /// The last check of the Heal step ([`crate::heal`]).
    pub(crate) heal_slot: crate::heal::Slot,
    /// The search tree of the slice through a surface ([`crate::solid`]).
    pub(crate) solid_slot: crate::solid::Slot,
    /// The grid of the last iso-surface previewed, kept for the next.
    iso_grid: Option<GridSlot<IsoGrid>>,
    /// Build the preview grids before a change returns (benches and
    /// tests), not on threads of their own while the window goes on.
    pub preview_grids_wait: bool,
    /// The time series being walked (`series.open`), whose current entry
    /// is the open mesh and parcels; ended by opening another mesh.
    pub series: Option<crate::series::Series>,
    /// What is drawn without a mesh ([`Session::surface`]).
    scene: Option<Surface>,
    /// The box of what it is made of, uncut ([`Session::scene_bounds`]).
    scene_box: Option<Bounds>,
    /// The porous structure shown (`porous.*` tools, [`crate::porous`]):
    /// drawn by a ray cast of its field, with or without a mesh; kept
    /// when another mesh opens.
    pub porous: Option<crate::porous::Porous>,
    /// The SPH particles shown (`particles.*` tools,
    /// [`crate::particles`]); they need no mesh. Set with
    /// [`Session::set_particles`].
    pub particles: Option<crate::particles::Particles>,
    /// The render settings (`render.set`, `render.material`,
    /// [`crate::look`]): the light, its exposure and the material of
    /// every surface; kept when another mesh opens.
    pub look: crate::look::Look,
    /// The sky of your own open ([`crate::sky`]), which
    /// [`crate::look::Environment::Sky`] lights with.
    pub sky: Option<Arc<crate::sky::Sky>>,
    /// The porous structure's own material (`render.material` with item
    /// porous); `None`: the look's.
    pub porous_material: Option<crate::look::Material>,
    /// The patch editor of the open surface model (`patch.*` tools),
    /// made on its first edit and ended by opening or closing a mesh.
    pub patches: Option<crate::patches::Editor>,
    /// The probe history read last (`probe.history`), shared by copies
    /// of the session so the window's reading on a copy serves the
    /// export after it.
    pub probe_history: crate::history::Cache,
    /// The colour ranges read over the steps of a series (range mode
    /// steps, [`crate::steps_range`]), shared by copies of the session
    /// so the window's reading on a copy colours the window.
    pub steps_ranges: crate::steps_range::Cache,
    /// The tables of a run charted (`charts.open`) and the chart the
    /// window's panel shows; kept when another mesh opens.
    pub charts: Option<crate::chart::Charts>,
    /// The runs of the Run monitor and what it shows (`runs.*`).
    pub runs: crate::monitor::Monitor,
    /// The memory budget set, in GiB (`settings.set_memory`); `None`:
    /// half the computer's memory ([`crate::memory`]).
    pub memory_budget: Option<f64>,
    /// Convert a mesh that is not blocked and needs more than the budget
    /// without asking (`settings.set_memory`, [`crate::convert`]).
    pub convert_large: bool,
    /// A mesh being converted to a blocked file on a thread of its own
    /// (the window), opened once converted.
    pub convert_job: Option<crate::convert::ConvertJob>,
    /// Read the blocks an overview's regions need on a thread of their
    /// own (the window): the overview shows until they are read, and
    /// [`Session::poll_blocks`] puts them in place. Off, a change of the
    /// regions reads them before it returns, as the command line and
    /// agents expect.
    pub defer_blocks: bool,
    /// The blocks being read for the regions (`defer_blocks`).
    pub block_job: Option<crate::blocks::BlockJob>,
    /// The blocks the regions need that are not read, and why: the
    /// memory budget, the read failed, or (`None`) the person stopped it.
    /// Blocks that failed or were stopped are not read again until the
    /// regions need others.
    pub blocks_problem: Option<(Vec<usize>, Option<MeshError>)>,
    /// The preview grid of the open overview being read (`defer_blocks`),
    /// for its slices, iso-surfaces and arrows ([`crate::preview`]).
    pub preview_job: Option<crate::preview::PreviewJob>,
    /// Keeps the reads of `preview_job` from starting while a test holds
    /// it; `None` in the programs.
    pub preview_hold: Option<Arc<std::sync::Mutex<()>>>,
    /// Why the open overview has no preview grid: the read failed, or
    /// (`None`) the person stopped it while that many slices, iso-surfaces
    /// and arrows showed. It is not read again for this mesh, unless more
    /// of them show after a stop.
    pub preview_problem: Option<(usize, Option<MeshError>)>,
    /// The cells of the preview grid along its longest side
    /// ([`murmel_mesh::vtkhdf::PREVIEW_CELLS`]; tests take fewer).
    pub preview_cells: usize,
    /// Where what can be made again is kept (the preview grids,
    /// [`crate::preview_cache`]); `None` keeps nothing. The window, the
    /// command line and the MCP server set it to
    /// [`crate::settings::cache_dir`].
    pub cache_dir: Option<PathBuf>,
    /// The blocks of the open overview read for probes outside the cells
    /// shown, and the probe being found ([`crate::probe_blocks`]).
    pub probe_blocks: crate::probe_blocks::Cache,
    /// The session file saved or loaded last; its folder is the project
    /// the chat may use ([`Session::chat_roots`]).
    pub session_path: Option<PathBuf>,
    /// The project folder you chose for the chat (`chat.set_project`);
    /// it comes before the session file's folder.
    pub chat_project: Option<PathBuf>,
    /// The folder of the mesh that was open when the chat began: a result
    /// the chat opens later does not move the project.
    pub chat_began_in: Option<PathBuf>,
    /// The chats with an assistant and the answer under way (`chat.*`,
    /// crate murmel-chat), kept in the session file (1.31).
    pub chat: murmel_chat::Conversation,
    /// The open blocking of the Blocking editor (`block.*`), with its
    /// own path: it stays when another mesh opens or the mesh closes.
    pub blocking: Option<crate::blocking::Blocking>,
    /// The open 2D blocks of the Blocking editor, shown flat; never
    /// beside a 3D blocking.
    pub flat: Option<crate::flat::Flat>,
}

/// The chat of a new session: the offline assistant until the settings
/// choose another.
fn new_conversation() -> murmel_chat::Conversation {
    let mut c = murmel_chat::Conversation::default();
    c.provider = "commands".into();
    c
}

impl Session {
    /// Open the block topology or the 2D blocks at `path` in the Blocking
    /// editor, with the look of your defaults. 2D blocks bring their
    /// section along: an open mesh closes, and the view turns flat to
    /// them ([`crate::flat`]). A topology's first STL or surface file opens as
    /// the mesh (the wall) unless that file is open already; without one
    /// a mesh must be open. The wall turns see-through at the look's
    /// opacity (card 13). Returns what could not be read of the walls.
    pub fn open_blocking(&mut self, path: &Path) -> Result<Vec<String>, MeshError> {
        let look = crate::blocking::Look::from_defaults(&self.defaults);
        if std::fs::read(path).is_ok_and(|bytes| crate::flat::is_flat(&bytes)) {
            self.open_flat(path, look)?;
            return Ok(Vec::new());
        }
        let b = crate::blocking::Blocking::open(path, look)?;
        let wall = b.wall_files().into_iter().find(|w| w.is_file());
        let open = self
            .mesh
            .as_ref()
            .map(|m| crate::session_file::absolute(&m.path));
        match &wall {
            Some(w) if open.as_deref() != Some(crate::session_file::absolute(w).as_path()) => {
                self.open_as(w, self.budget_fit())?;
            }
            Some(_) => {}
            None if self.mesh.is_none() => {
                return Err(MeshError::new(
                    "BLOCKING006",
                    format!(
                        "{} names no STL wall that exists, and no mesh is open: open the geometry first (File, Open or Import, STL surface)",
                        path.display()
                    ),
                ));
            }
            None => {}
        }
        let notes = b.notes.clone();
        self.close_flat();
        self.blocking = Some(b);
        self.blocking_wall_look();
        Ok(notes)
    }

    /// Open the 2D blocks at `path` and look straight at them.
    fn open_flat(&mut self, path: &Path, look: crate::blocking::Look) -> Result<(), MeshError> {
        let projection = self
            .flat
            .as_ref()
            .map_or(self.camera.projection, |f| f.projection);
        let flat = crate::flat::Flat::open(path, look, projection)?;
        self.blocking = None;
        if self.mesh.is_some() {
            self.close();
        }
        self.flat = Some(flat);
        self.flat_view();
        self.fit();
        Ok(())
    }

    /// Close the 2D blocks; the view gets its projection back.
    pub fn close_flat(&mut self) -> Option<crate::flat::Flat> {
        let flat = self.flat.take()?;
        self.camera.projection = flat.projection;
        Some(flat)
    }

    /// Take the outdoors where the sky of your own is asked for and none
    /// is open; whether that was so.
    pub fn without_sky(&mut self) -> bool {
        let lacks = self.look.environment == crate::look::Environment::Sky && self.sky.is_none();
        if lacks {
            self.look.environment = crate::look::Environment::Outdoor;
        }
        lacks
    }

    /// Whether the Blocking editor has something open: a blocking or 2D
    /// blocks.
    pub fn has_blocking(&self) -> bool {
        self.blocking.is_some() || self.flat.is_some()
    }

    /// Turn the view straight to the open 2D blocks; false without any.
    pub fn flat_view(&mut self) -> bool {
        let Some(f) = &self.flat else { return false };
        f.straighten(&mut self.camera);
        true
    }

    /// Start a new, empty blocking on the open mesh (its wall: an STL
    /// file becomes the blocking's surface `wall`, so corners snap and
    /// tie to it) and write it to `path` at once, so it has its file from
    /// the first corner on (BE-20: start empty). BLOCKING006 when no mesh is open, BLOCKING005
    /// when the file cannot be written. Replaces an open blocking.
    pub fn new_blocking(&mut self, path: &Path) -> Result<(), MeshError> {
        if self.mesh.is_none() {
            return Err(MeshError::new(
                "BLOCKING006",
                "no mesh is open: open the geometry first (File, Open or Import, STL surface); a new blocking is built on it",
            ));
        }
        let look = crate::blocking::Look::from_defaults(&self.defaults);
        let wall = self
            .mesh
            .as_ref()
            .map(|m| m.path.clone())
            .filter(|p| murmel_mesh::stl::is_stl(p));
        let unit = self.mesh.as_ref().map_or(Units::Metres, OpenMesh::unit);
        let mut b = crate::blocking::Blocking::empty(path, look, wall.as_deref(), unit)?;
        b.save(path)?;
        self.close_flat();
        self.blocking = Some(b);
        self.blocking_wall_look();
        Ok(())
    }

    /// The unit of the open mesh's coordinates, metres without one.
    pub fn unit(&self) -> Units {
        self.mesh.as_ref().map_or(Units::Metres, OpenMesh::unit)
    }

    /// How long one unit of the scene is, in metres: of the open mesh,
    /// else of the first added geometry as it is drawn, else what a file
    /// that opens the scene brings along.
    pub fn scene_metres(&self) -> Option<f64> {
        let first = |g: &crate::geometry::Added| {
            let unit = g.shape.as_ref()?.0.unit;
            Some(unit.metres() / g.scale)
        };
        match &self.mesh {
            Some(m) => Some(m.unit().metres()),
            None => self.display.added.iter().find_map(first),
        }
    }

    /// The factor a geometry of `shape` gets when it is added
    /// ([`crate::geometry::own_scale`]).
    pub fn own_scale(&self, shape: &crate::geometry::Shape) -> crate::geometry::OwnScale {
        let metres = self.scene_metres().unwrap_or(shape.unit.metres());
        let around = match &self.mesh {
            Some(m) => m.mesh.bounds(),
            None => self.scene_bounds(),
        };
        crate::geometry::own_scale(shape, metres, &around)
    }

    /// Say that the numbers of the open surface model are in `unit`: the
    /// coordinates stay as they are, the lengths are named in it and the
    /// surface file says it to KoflCraft and FoehnCraft. An open blocking
    /// that was in the old unit takes the new one, as one of its steps. Gives whether the unit changed; PREP013
    /// for a model whose file says its unit itself.
    pub fn set_unit(&mut self, unit: Units) -> Result<bool, MeshError> {
        let Some(m) = self.mesh.as_mut().filter(|m| crate::patches::editable(m)) else {
            return Err(MeshError::new(
                "PATCH005",
                "a unit is said of an open surface model (an STL or a surface file)",
            ));
        };
        if m.mesh.metadata.contains_key("step_sha256") {
            return if unit == Units::Metres {
                Ok(false)
            } else {
                Err(MeshError::new(
                    "PREP013",
                    "the model was cut from a STEP file, which says its unit itself: it is read in metres",
                ))
            };
        }
        let before = m.unit();
        if before == unit {
            return Ok(false);
        }
        m.unit_set = Some(unit);
        self.patch_editor()?.unit_changed = true;
        if let Some(b) = &mut self.blocking
            && b.unit() == before
        {
            b.set_unit(unit);
        }
        self.redraw();
        Ok(true)
    }

    /// The wall see-through at the blocking's opacity, so the blocks
    /// inside show (card 13).
    pub fn blocking_wall_look(&mut self) {
        let Some(b) = &self.blocking else { return };
        let opacity = b.look.wall_opacity;
        self.display.geometry.look = crate::extract::MeshLook::SeeThrough;
        self.display.geometry.switched = true;
        self.display.geometry.opacity = crate::geometry::opacity(opacity);
        self.redraw();
    }

    /// What the renderer draws of the open blocking.
    pub fn block_draw(&self) -> Option<crate::blocking::BlockDraw> {
        match &self.flat {
            Some(f) => Some(f.draw(&self.tokens)),
            None => self.blocking.as_ref().map(|b| b.draw(&self.tokens)),
        }
    }

    /// The folder the chat's assistant may use: the one you chose, else
    /// the session file's folder, else the open mesh's (the maintainer's
    /// card of 2026-12-09), as it was when the chat began.
    pub fn chat_roots(&self) -> murmel_chat::Roots {
        let of = |file: &std::path::Path| {
            crate::session_file::absolute(file)
                .parent()
                .map(std::path::Path::to_path_buf)
        };
        let home = self
            .chat_project
            .clone()
            .or_else(|| self.session_path.as_deref().and_then(of))
            .or_else(|| self.chat_began_in.clone())
            .or_else(|| self.mesh.as_ref().and_then(|m| of(&m.path)));
        murmel_chat::Roots {
            home,
            ..Default::default()
        }
    }

    pub fn new(tokens: Tokens) -> Self {
        Self {
            tokens,
            mesh: None,
            camera: Camera::default(),
            display: Display::default(),
            navigation: Navigation::default(),
            theme: Theme::default(),
            colors: MeshColors::default(),
            view_cube: CubeSettings::default(),
            spacemouse: Default::default(),
            spacemouse_device: None,
            spacemouse_reconnect: false,
            scene: None,
            scene_box: None,
            porous: None,
            particles: None,
            look: crate::look::Look::default(),
            sky: None,
            porous_material: None,
            spacemouse_link: Default::default(),
            viewport: [1280.0, 720.0],
            surface_revision: 0,
            agents: true,
            config_dir: crate::settings::config_dir(),
            flow_waits: true,
            defaults: crate::defaults::Defaults::default(),
            formulas: Vec::new(),
            units: Default::default(),
            settings_version: Some(crate::settings::VERSION.into()),
            export_presets: Default::default(),
            keys: crate::keys::KeyMap::new(),
            help: crate::settings::Help::default(),
            tree: crate::settings::Tree::default(),
            busy: crate::settings::BusySettings::default(),
            page: crate::settings::PageSetup::default(),
            riding: None,
            ride_kept: None,
            ride_walls: None,
            route_marked: Vec::new(),
            ride_profile: None,
            ride_own: None,
            journal: Journal::default(),
            preloaded: None,
            recut: None,
            flow_ready: None,
            hash_after_open: false,
            hashing: None,
            remember_checked: false,
            remember_recent: false,
            patch_memory: Default::default(),
            remember_colors: false,
            defer_clips: false,
            preview: None,
            clip_base: None,
            built_from: None,
            extras_preview: None,
            slice_grid: None,
            sight: crate::sight::SightSlot::default(),
            gas: crate::gas::GasSlot::default(),
            heal_slot: crate::heal::Slot::default(),
            solid_slot: crate::solid::Slot::default(),
            preview_grids_wait: false,
            iso_grid: None,
            series: None,
            patches: None,
            probe_history: crate::history::Cache::default(),
            steps_ranges: crate::steps_range::Cache::default(),
            charts: None,
            runs: Default::default(),
            memory_budget: None,
            convert_large: false,
            convert_job: None,
            defer_blocks: false,
            block_job: None,
            blocks_problem: None,
            preview_job: None,
            preview_hold: None,
            preview_problem: None,
            preview_cells: murmel_mesh::vtkhdf::PREVIEW_CELLS,
            cache_dir: None,
            probe_blocks: crate::probe_blocks::Cache::default(),
            session_path: None,
            chat_project: None,
            chat_began_in: None,
            chat: new_conversation(),
            blocking: None,
            flat: None,
        }
    }

    /// The memory budget in bytes.
    pub fn budget_bytes(&self) -> u64 {
        crate::memory::budget_bytes(self.memory_budget)
    }

    /// How a mesh opens: whole within the memory budget.
    pub fn budget_fit(&self) -> Fit {
        Fit::Within(self.budget_bytes())
    }

    /// How a mesh opens when `mode` is asked for.
    pub fn fit_for(&self, mode: OpenMode) -> Fit {
        match mode {
            OpenMode::Fit => self.budget_fit(),
            OpenMode::Whole => Fit::Whole,
            OpenMode::Overview => Fit::Overview,
        }
    }

    /// Put the digests of the open mesh's files in place once they are
    /// taken (`hash_after_open`), with the badge they decide. True when
    /// that happened now (the window draws the badge again).
    pub fn poll_digest(&mut self) -> bool {
        self.finish_digest(false)
    }

    /// Wait for the digests of the open mesh's files and put them in
    /// place: for tools that need them (`session.save`, `session.load`).
    pub fn wait_digest(&mut self) {
        self.finish_digest(true);
    }

    fn finish_digest(&mut self, wait: bool) -> bool {
        let Some(h) = &self.hashing else {
            return false;
        };
        let Some(digests) = h.take(wait) else {
            return false;
        };
        self.hashing = None;
        let Some(m) = &mut self.mesh else {
            return false;
        };
        for ((_, d), h) in m.files.iter_mut().zip(digests) {
            *d = h;
        }
        m.digest = combined(&m.files, m.hash);
        m.validity = Validity::check(
            &m.files,
            &m.mesh,
            m.cells(),
            m.evidence.as_ref(),
            m.evidence_problem.as_ref(),
        );
        true
    }

    /// The digest of `hash` of the open mesh (see [`OpenMesh::digest`]):
    /// its own when it was taken with `hash`, else taken now, through the
    /// files checked before (a session saved with SHA-256, before 1.15).
    /// Waits for the digests being taken. Empty without a mesh.
    pub fn digest_as(&mut self, hash: FileHash) -> String {
        self.wait_digest();
        let checked = self.checked_dir().map(Path::to_path_buf);
        let Some(m) = &self.mesh else {
            return String::new();
        };
        if m.hash == hash {
            return m.digest.clone();
        }
        let files: Vec<(String, String)> = m
            .mesh
            .files
            .iter()
            .map(|f| file_name(f))
            .zip(digests(&m.mesh.files, hash, checked.as_deref()))
            .collect();
        combined(&files, hash)
    }

    /// This program wrote `path`: when the open mesh was read from it, its
    /// digest is the new file's.
    pub(crate) fn file_written(&mut self, path: &Path) {
        self.wait_digest();
        let checked = self.checked_dir().map(Path::to_path_buf);
        let Some(m) = &mut self.mesh else { return };
        let Some(k) = m.mesh.files.iter().position(|f| f == path) else {
            return;
        };
        if let (Some(entry), [d]) = (
            m.files.get_mut(k),
            digests(&[path.to_path_buf()], m.hash, checked.as_deref()).as_slice(),
        ) {
            entry.1.clone_from(d);
        }
        m.digest = combined(&m.files, m.hash);
    }

    /// Where the files checked are remembered, if anywhere.
    pub fn checked_dir(&self) -> Option<&Path> {
        self.config_dir.as_deref().filter(|_| self.remember_checked)
    }

    /// Where the files opened lately are kept, if anywhere.
    pub fn recent_dir(&self) -> Option<&Path> {
        self.config_dir.as_deref().filter(|_| self.remember_recent)
    }

    /// Put a file just opened first in File ▸ Open recent. A list that
    /// cannot be written is left as it was: it is a convenience.
    pub fn note_recent(&self, path: &Path, kind: crate::recent::Kind) {
        if let Some(dir) = self.recent_dir() {
            let mut files = crate::recent::load(dir);
            // A mesh just opened says where it came from.
            let source = self
                .mesh
                .as_ref()
                .filter(|_| kind == crate::recent::Kind::Mesh)
                .map(OpenMesh::source);
            crate::recent::add_from(&mut files, path, kind, source);
            let _ = crate::recent::save(dir, &files);
        }
    }

    pub fn aspect(&self) -> f64 {
        self.viewport[0].max(1.0) / self.viewport[1].max(1.0)
    }

    /// Read a mesh and its evidence, replace the open one and fit the view.
    /// The mesh [`load`]ed in advance into `preloaded` is used when it is
    /// of `path` and its files have not changed since.
    pub fn open(&mut self, path: &Path) -> Result<&OpenMesh, MeshError> {
        self.open_as(path, self.budget_fit())
    }

    /// [`Session::open`] as `fit` asks.
    pub fn open_as(&mut self, path: &Path, fit: Fit) -> Result<&OpenMesh, MeshError> {
        self.open_at(path, fit, None)
    }

    /// [`Session::open_as`], the faces of a STEP file cut at `resolution`
    /// (`None`: the one saved as your default).
    pub fn open_at(
        &mut self,
        path: &Path,
        fit: Fit,
        resolution: Option<Resolution>,
    ) -> Result<&OpenMesh, MeshError> {
        let resolution = resolution.unwrap_or_else(|| self.default_resolution());
        let loaded = match self.preloaded.take() {
            Some(l)
                if l.path == path
                    && l.fit == fit
                    && (l.resolution == resolution || !murmel_mesh::step::is_step(path))
                    && l.is_fresh() =>
            {
                l
            }
            _ => load_checked(
                path,
                !self.hash_after_open,
                self.checked_dir(),
                fit,
                resolution,
            )?,
        };
        self.series = None;
        Ok(self.install(loaded))
    }

    /// Open the fields file of another time step of the same run: when
    /// its mesh has the open one's cells and points, the display (slices,
    /// iso-surfaces, streamlines, clip planes, …), the derived fields,
    /// the camera and the journal stay and only the values change;
    /// otherwise it opens as a new mesh does, but the camera stays. The
    /// series stays open either way.
    pub fn open_step(&mut self, path: &Path) -> Result<(), MeshError> {
        self.step(path, false)
    }

    /// Open `path` as [`Session::open_step`] does, but only when it is
    /// of the open mesh (its cells and points): another mesh is refused
    /// (FIELD020) and the session stays as it was. For files written
    /// for the open result, such as FoehnCraft's `derived.vtkhdf`.
    pub fn open_same_step(&mut self, path: &Path) -> Result<(), MeshError> {
        self.step(path, true)
    }

    fn step(&mut self, path: &Path, only_same: bool) -> Result<(), MeshError> {
        let fit = self.budget_fit();
        let mut l = match self.preloaded.take() {
            Some(l) if l.path == path && l.fit == fit && l.is_fresh() => l,
            _ => load_checked(
                path,
                !self.hash_after_open,
                None,
                fit,
                Resolution::default(),
            )?,
        };
        // An overview's step is like its overview, not the blocks shown.
        let same = self.mesh.as_ref().is_some_and(|m| {
            let shown = m.blocks.as_ref().map_or(&m.mesh, |b| &b.overview.0);
            shown.cell_count() == l.mesh.cell_count()
                && shown.points.len() == l.mesh.points.len()
                && m.overview.is_some() == l.overview.is_some()
                && m.cells() == cells_of(&l.mesh, l.overview.as_ref())
        });
        if !same && only_same {
            return Err(MeshError::new(
                "FIELD020",
                format!("{} is not of the open mesh", path.display()),
            ));
        }
        if !same {
            let camera = self.camera.clone();
            self.install(l);
            self.camera = camera;
            return Ok(());
        }
        let Some(old) = self.mesh.take() else {
            return Ok(());
        };
        // The fields derived and calculated on the step before, made
        // again of this one's, in order (unless read ahead with them).
        if l.remade.as_deref() != Some(old.fields.made()) {
            for m in old.fields.made() {
                if let Ok((set, _)) = l.fields.remake(&l.mesh, m.clone()) {
                    l.fields = set;
                }
            }
        }
        if let Some(h) = self.hashing.take() {
            h.stop();
        }
        self.stop_blocks();
        if l.pending {
            let dir = self.checked_dir().map(Path::to_path_buf);
            self.hashing = Some(Hashing::start(l.mesh.files.clone(), dir, l.hash));
        }
        let base = step_base(&self.display, old.blocks.is_some(), &l.mesh, &l.fields);
        let fresh_fields = l.remade.as_deref() == Some(old.fields.made());
        let (display, surface) = match l.prepared.take() {
            Some(p) if fresh_fields && p.base == base && p.tokens == self.tokens => {
                (p.display, p.surface)
            }
            _ => prepare(base, &l.mesh, &l.fields, l.overview.as_ref(), &self.tokens),
        };
        self.display = display;
        self.surface_revision += 1;
        self.preview = None;
        self.clip_base = None;
        let block_file = l
            .overview
            .is_some()
            .then(|| Arc::new(murmel_mesh::vtkhdf::BlockFile::new(&l.path)));
        self.mesh = Some(OpenMesh {
            path: l.path,
            built_for: self.display.clone(),
            mesh: Arc::new(l.mesh),
            evidence: l.evidence,
            evidence_problem: l.evidence_problem,
            surface,
            hash: l.hash,
            digest: l.digest,
            files: l.files,
            validity: l.validity,
            fields: Arc::new(l.fields),
            block_file,
            overview: l.overview.map(Arc::new),
            blocks: None,
            unit_set: None,
        });
        // An overview's regions read the blocks of this step's file.
        if self.mesh.as_ref().is_some_and(|m| m.overview.is_some()) {
            self.redraw();
        }
        Ok(())
    }

    /// What reading the fields file `path` ahead as the next step of the
    /// open series needs, or `None` when it should not be read ahead: no
    /// mesh is open, or holding two steps at once would not fit the
    /// memory budget (a step is taken as large as the open one's file
    /// opens, [`murmel_mesh::vtkhdf::Size::open_bytes`], else four times
    /// its size on disk).
    pub fn step_ahead(&self, path: &Path) -> Option<StepAhead> {
        let m = self.mesh.as_ref()?;
        let bytes = if murmel_mesh::vtkhdf::is_vtkhdf(&m.path) {
            murmel_mesh::vtkhdf::size_of(&m.path).ok()?.open_bytes()
        } else {
            std::fs::metadata(&m.path).ok()?.len().saturating_mul(4)
        };
        if bytes.saturating_mul(2) > self.budget_bytes() {
            return None;
        }
        Some(StepAhead {
            path: path.to_path_buf(),
            fit: self.budget_fit(),
            hash: !self.hash_after_open,
            made: m.fields.made().to_vec(),
            display: self.display.clone(),
            blocks: m.blocks.is_some(),
            tokens: self.tokens.clone(),
        })
    }

    /// The default field style, when one is saved.
    pub fn start_style(&self) -> Option<FieldStyle> {
        use crate::defaults::Kind;
        self.defaults.of(Kind::FieldStyle)?;
        Some(self.defaults.apply(Kind::FieldStyle, FieldStyle::default()))
    }

    /// The liquid a two-phase result opens with, when the view default
    /// `liquid` is saved.
    pub fn start_liquid(&self) -> Option<crate::liquid::Liquid> {
        use crate::defaults::{Kind, View};
        self.defaults
            .apply(Kind::View, View::default())
            .liquid
            .then(|| {
                let l = crate::liquid::Liquid::new("");
                self.defaults.apply(Kind::Liquid, l)
            })
    }

    /// Put a loaded mesh in place of the open one and fit the view. The
    /// surface built in advance (`Loaded::prepare`) is used when the
    /// display and the tokens are still the ones it was built for.
    fn install(&mut self, mut l: Loaded) -> &OpenMesh {
        self.journal.clear();
        self.sight.clear();
        self.patches = None;
        self.flow_ready = None;
        if let Some(h) = self.hashing.take() {
            h.stop();
        }
        self.stop_blocks();
        if l.pending {
            let dir = self.checked_dir().map(Path::to_path_buf);
            self.hashing = Some(Hashing::start(l.mesh.files.clone(), dir, l.hash));
        }
        self.display.start_style = self.start_style();
        self.display.start_liquid = self.start_liquid();
        let mut base = display_for_new_mesh(
            &self.display,
            &l.mesh,
            &l.fields,
            &self.tokens,
            &self.patch_memory,
        );
        // Geometries and spray files opened while no mesh was open stay
        // beside the first one that opens.
        if self.mesh.is_none() {
            base.added = self.display.added.clone();
            base.parcels = self.display.parcels.clone();
            base.parcel_data = self.display.parcel_data.clone();
            base.devices = self.display.devices.clone();
            base.device_data = self.display.device_data.clone();
        }
        let (display, surface) = match l.prepared.take() {
            Some(p) if p.base == base && p.tokens == self.tokens => (p.display, p.surface),
            _ => prepare(base, &l.mesh, &l.fields, l.overview.as_ref(), &self.tokens),
        };
        // The projection the image along the line of sight kept
        // orthographic comes back with the new mesh.
        if let Some(p) = self
            .display
            .schlieren
            .as_ref()
            .and_then(|x| x.projection_before)
        {
            self.camera.projection = p;
        }
        self.display = display;
        self.forget_ride();
        if let Some(b) = &surface.bounds {
            self.camera.fit(b, self.aspect());
        }
        self.scene = None;
        self.surface_revision += 1;
        self.preview = None;
        self.clip_base = None;
        let block_file = l
            .overview
            .is_some()
            .then(|| Arc::new(murmel_mesh::vtkhdf::BlockFile::new(&l.path)));
        // A surface model's patches are the definitions a volume mesh
        // made of it takes its colours from.
        if l.mesh.cell_count() == 0 && l.overview.is_none() && !l.mesh.boundary.is_empty() {
            self.remember_names(&l.mesh, None);
        }
        let open = OpenMesh {
            path: l.path,
            built_for: self.display.clone(),
            mesh: Arc::new(l.mesh),
            evidence: l.evidence,
            evidence_problem: l.evidence_problem,
            surface,
            hash: l.hash,
            digest: l.digest,
            files: l.files,
            validity: l.validity,
            fields: Arc::new(l.fields),
            block_file,
            overview: l.overview.map(Arc::new),
            blocks: None,
            unit_set: None,
        };
        // The spaces a flow space file makes are walked and measured once,
        // not each time somebody asks for them.
        if (open.mesh.step.as_ref()).is_some_and(|m| m.flow_file.is_some()) {
            self.patches = Some(crate::patches::Editor::of(&open));
        }
        self.mesh.insert(open)
    }

    /// Read the patch colours remembered in `config_dir`, when the
    /// session keeps them there (`remember_colors`, the window).
    pub fn load_patch_colors(&mut self) {
        if let Some(dir) = self.colors_dir() {
            self.patch_memory = crate::patch_colors::load(dir);
        }
    }

    /// Where the patch colours are remembered, if anywhere.
    pub fn colors_dir(&self) -> Option<&Path> {
        self.config_dir.as_deref().filter(|_| self.remember_colors)
    }

    /// Remember, by name, the colour the open mesh's patches `only` (all
    /// of them when `None`) show in colour mode patch, and write the
    /// memory when the session keeps it in a file. A file that cannot be
    /// written is left as it was: it is a convenience.
    pub fn remember_patch_colors(&mut self, only: Option<&[u32]>) {
        let Some(mesh) = self.mesh.as_ref().map(|m| m.mesh.clone()) else {
            return;
        };
        self.remember_names(&mesh, only);
    }

    fn remember_names(&mut self, mesh: &Mesh, only: Option<&[u32]>) {
        let mut changed = false;
        for (i, p) in mesh.patches.iter().enumerate() {
            if only.is_some_and(|o| !o.contains(&(i as u32))) {
                continue;
            }
            let c = self.display.patch_color(&self.tokens, i as u32);
            changed |= self.patch_memory.set(&p.name, c);
        }
        if changed {
            self.save_patch_colors();
        }
    }

    /// Write the memory of patch colours, when the session keeps it in a
    /// file; the file's path.
    pub fn save_patch_colors(&self) -> Option<PathBuf> {
        let dir = self.colors_dir()?;
        crate::patch_colors::save(dir, &self.patch_memory).ok()
    }

    /// The mesh the ride goes through is gone.
    fn forget_ride(&mut self) {
        self.riding = None;
        self.ride_kept = None;
        self.ride_walls = None;
        self.route_marked.clear();
        self.ride_profile = None;
        self.ride_own = None;
    }

    pub fn close(&mut self) {
        self.mesh = None;
        self.patches = None;
        self.flow_ready = None;
        self.preview = None;
        self.clip_base = None;
        self.stop_blocks();
        if let Some(h) = self.hashing.take() {
            h.stop();
        }
        self.journal.clear();
        self.display.hidden.clear();
        self.display.selection.clear();
        self.display.isolated.clear();
        self.display.colors.clear();
        self.display.patch_colors.clear();
        self.display.color_off.clear();
        self.display.sides.forget_items();
        self.display.surface_model = false;
        self.display.mesh_surface = self.display.mesh_surface.for_new_mesh(false);
        self.display.inner_faces = None;
        self.display.clips.clear();
        self.display.threshold = None;
        self.display.quality = None;
        self.display.views.clear();
        self.display.measurements.clear();
        self.display.probes.clear();
        self.display.slices.clear();
        self.display.isos.clear();
        self.display.arrows = None;
        self.display.streams.clear();
        self.display.stream_traces = None;
        self.display.ride = None;
        self.display.ride_draw = None;
        self.display.routes.clear();
        self.forget_ride();
        self.display.field_values = None;
        self.display.regions.clear();
        self.display.region_cells = None;
        self.display.block_boxes = None;
        self.display.probe_findings = None;
        self.particles = None;
        self.display.particles_shown = false;
        self.display.parcels = None;
        self.display.parcel_data = None;
        self.display.devices = None;
        self.display.device_data = None;
        // What stands without a mesh goes with the case it was put
        // beside, or it would stay behind alone.
        self.display.added.clear();
        self.display.cutouts.clear();
        self.display.datums.clear();
        self.display.surfaces.clear();
        self.display.color_before = None;
        self.display.schlieren = None;
        self.display.liquid = None;
        self.display.gas = None;
        self.display
            .materials
            .retain(|&i, _| matches!(i, Item::Mesh | Item::MeshSurface));
        self.display.opacity.retain(|&i, _| i == Item::Mesh);
        self.scene = None;
        self.scene_box = None;
        self.series = None;
        self.surface_revision += 1;
    }

    /// Replace the user's mesh colours: the built-in tokens with `colors`
    /// laid over them, and the surface rebuilt. Refused colours change
    /// nothing.
    pub fn set_colors(&mut self, colors: MeshColors) -> Result<(), String> {
        self.tokens = Tokens::builtin()?.with_colors(&colors)?;
        self.colors = colors;
        self.redraw();
        Ok(())
    }

    /// Build the surface again after a change of `display`. With
    /// [`Session::defer_clips`], a change that only moves or turns clip
    /// planes starts a [`ClipPreview`] instead and returns at once.
    pub fn redraw(&mut self) {
        // The line-of-sight image's view is orthographic while it shows.
        self.settle_sight();
        self.display.settle_colouring();
        // The first results shown set the geometry's look, once
        // ([`crate::geometry`]).
        let results = self.display.extracts_shown();
        let on_results = self.display.mesh_look;
        self.display
            .geometry
            .switch_for_results(results, on_results);
        self.display
            .mesh_surface
            .switch_for_results(results, on_results);
        self.redraw_surface();
        self.prefetch_grids();
    }

    /// The preview grids the next drag of a slice or iso value in the
    /// window draws from, started on threads of their own now, so the
    /// drag seldom waits for them.
    fn prefetch_grids(&mut self) {
        if !self.defer_clips || self.preview_grids_wait {
            return;
        }
        // An overview's volume cells are not read: no grids to make.
        let Some(m) = self.mesh.as_ref().filter(|m| m.mesh.cell_count() > 0) else {
            return;
        };
        let d = &self.display;
        let iso = d.isos.iter().find(|i| i.enabled);
        let colours = d.slices.iter().any(|x| x.enabled)
            || iso.is_some_and(|i| i.color == crate::IsoColor::Field);
        if colours
            && let Some(v) = d
                .field_values
                .as_ref()
                .filter(|_| d.field_values().is_some())
        {
            slice_grid(&mut self.slice_grid, m, v, false);
        }
        if let Some(v) = iso.and_then(|i| m.fields.values_cached(&m.mesh, &i.field)) {
            iso_grid(&mut self.iso_grid, m, &v, false);
        }
    }

    /// The grids the preview in `extras_preview` draws from: taken once
    /// built, their builds started where none runs. True when one came
    /// in since the last call.
    fn preview_grids(&mut self) -> bool {
        let (Some(p), Some(m)) = (&mut self.extras_preview, &self.mesh) else {
            return false;
        };
        let d = &self.display;
        let wait = self.preview_grids_wait;
        let iso = p.isos.first().and_then(|&k| d.isos.get(k));
        // The field shown colours the planes, and an iso-surface
        // coloured by it.
        let colours =
            !p.slices.is_empty() || iso.is_some_and(|i| i.color == crate::IsoColor::Field);
        let grid = d
            .field_values
            .as_ref()
            .filter(|_| colours && d.field_values().is_some())
            .and_then(|v| slice_grid(&mut self.slice_grid, m, v, wait));
        let iso_grid = iso
            .and_then(|i| m.fields.values_cached(&m.mesh, &i.field))
            .and_then(|v| iso_grid(&mut self.iso_grid, m, &v, wait));
        fn came<T>(old: &Option<Arc<T>>, new: &Option<Arc<T>>) -> bool {
            match (old, new) {
                (None, Some(_)) => true,
                (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                _ => false,
            }
        }
        let mut new = came(&p.grid, &grid) || came(&p.iso_grid, &iso_grid);
        p.grid = grid;
        let value = iso.map(|i| i.value);
        p.iso_texels = match (&iso_grid, value) {
            (Some(g), Some(v)) => match p.iso_texels.take() {
                Some((w, t))
                    if w == v && p.iso_grid.as_ref().is_some_and(|o| Arc::ptr_eq(o, g)) =>
                {
                    Some((w, t))
                }
                _ => {
                    let _phase = murmel_mesh::profile::span("iso.texels");
                    new = true;
                    Some((v, Arc::new(g.texels(v))))
                }
            },
            _ => None,
        };
        p.iso_grid = iso_grid;
        new
    }

    fn redraw_surface(&mut self) {
        let swapped = self.sync_blocks() | self.sync_preview();
        self.sync_probes();
        self.sync_streams();
        self.sync_cuts();
        self.solid_follow();
        let Some(m) = &mut self.mesh else {
            self.preview = None;
            self.extras_preview = None;
            self.scene = scene_surface(&self.tokens, &self.display);
            self.scene_box = scene_box(&self.display);
            self.surface_revision += 1;
            return;
        };
        self.scene = None;
        crate::block_boxes::ensure(&mut self.display, m.overview.as_deref());
        self.display.surface_model = m.mesh.cell_count() == 0 && m.overview.is_none();
        settle_surface(&mut self.display);
        crate::mesh_surface::ensure(&mut self.display, &m.mesh);
        crate::features::ensure(
            &mut self.display,
            self.patches.as_ref(),
            m.mesh.features.as_ref(),
            crate::patches::editable(m),
        );
        if crate::zones::stale(&self.display) {
            let surface = if crate::zones::wanted(&self.display) {
                match self.patches.as_mut() {
                    Some(e) => crate::features::lines_surface(&m.mesh, e).ok(),
                    None => crate::features::surface_of(&m.mesh).ok().map(Arc::new),
                }
            } else {
                None
            };
            crate::zones::ensure(&mut self.display, surface.as_ref(), m.mesh.boundary.len());
        }
        find_regions(&mut self.display, m);
        ensure_quality(&mut self.display, &m.mesh);
        crate::field::ensure_field(&mut self.display, &m.mesh, &m.fields);
        // (an overview's lines go through the blocks of its file)
        if m.overview.is_none() || m.blocks.is_some() {
            crate::stream::ensure(&mut self.display, &m.mesh, &m.fields);
        }
        if self.defer_clips
            && !swapped
            && let Some(moving) = clip_moves(&m.built_for, &self.display)
        {
            let p = self.preview.get_or_insert_with(ClipPreview::default);
            p.moving = moving;
            p.changed = Some(Instant::now());
            return;
        }
        let faces_kept = self.preview.is_none()
            && !swapped
            && self
                .built_from
                .as_ref()
                .is_some_and(|b| b.is(m, &self.tokens));
        // Only slices moved or an iso value changed, in the window: drawn
        // from the fields' grids until their exact faces are built
        // ([`crate::slice_preview`]).
        if self.defer_clips
            && faces_kept
            && m.mesh.cell_count() > 0
            && let Some((slices, isos)) = extras_moves(&m.built_for, &self.display)
        {
            let p = self
                .extras_preview
                .get_or_insert_with(ExtrasPreview::default);
            p.slices = slices;
            p.isos = isos;
            p.changed = Some(Instant::now());
            self.preview_grids();
            return;
        }
        self.extras_preview = None;
        // Only opacities changed: the renderer takes the geometry's as a
        // uniform and the results' per vertex; nothing is built again.
        if faces_kept && crate::surface::opacity_only(&m.built_for, &self.display) {
            let base = m.surface.extras_at.vertices;
            m.surface.alpha = m.surface.extras_alpha(base, &self.display);
            m.built_for = self.display.clone();
            self.surface_revision += 1;
            return;
        }
        // Only the cutouts changed: the renderer takes them as uniforms,
        // and picking reads them from the surface.
        if faces_kept && crate::surface::cutouts_only(&m.built_for, &self.display) {
            m.surface.cutouts = self.display.active_cutouts().copied().collect();
            m.built_for = self.display.clone();
            return;
        }
        // Only the slices, iso-surfaces, arrows and the like changed: the
        // mesh's own faces stay (and a renderer keeps them uploaded).
        if faces_kept && crate::surface::extras_only(&m.built_for, &self.display) {
            m.surface
                .rebuild_extras(&m.mesh, Some(&m.fields), &self.tokens, &self.display);
            m.built_for = self.display.clone();
            self.surface_revision += 1;
            return;
        }
        self.preview = None;
        m.surface = Surface::build_with(&m.mesh, Some(&m.fields), &self.tokens, &self.display);
        m.built_for = self.display.clone();
        self.built_from = Some(BuiltFrom::of(m, &self.tokens));
        self.surface_revision += 1;
    }

    /// Find the probes the cells shown do not hold in the blocks of the
    /// open overview's file ([`crate::probe_blocks`]), each probe's point
    /// once, again when it moved or a field was made: with
    /// `defer_blocks`, one point at a time on a thread of its own, put in
    /// place by a later call; otherwise all of them now. True when a
    /// finding was put in place.
    pub fn sync_probes(&mut self) -> bool {
        use crate::probe_blocks::{Findings, ProbeJob, is_current};
        let budget = self.budget_bytes();
        let Some(src) = self
            .mesh
            .as_ref()
            .and_then(|m| crate::probe_blocks::source(m, budget))
        else {
            return false;
        };
        let wanted = crate::probe_blocks::wanted(&self.display.probes);
        let old = self.display.probe_findings.clone();
        let same = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| a[k].to_bits() == b[k].to_bits());
        // Nothing to do: every point found for the fields made, no other.
        if self.probe_blocks.job.is_none()
            && let Some(f) = &old
            && f.0.len() == wanted.len()
            && wanted.iter().all(|&p| {
                f.get(p)
                    .is_some_and(|f| is_current(f, &src.made, src.budget))
            })
        {
            return false;
        }
        let mut found = old.as_deref().map(|f| f.0.clone()).unwrap_or_default();
        found.retain(|f| wanted.iter().any(|&p| same(p, f.point)));
        let keep = crate::probe_blocks::keep_count(&src);
        let mut changed = false;
        loop {
            if let Some(job) = self.probe_blocks.job.take() {
                if !wanted.iter().any(|&p| same(p, job.point)) {
                    // No probe is there any more.
                    job.stop();
                } else {
                    match job.take(!self.defer_blocks) {
                        None => {
                            self.probe_blocks.job = Some(job);
                            break;
                        }
                        Some(r) => {
                            let f = match r {
                                Ok((f, used)) => {
                                    self.probe_blocks.keep(used, keep);
                                    f
                                }
                                Err(e) => crate::probe_blocks::Found {
                                    point: job.point,
                                    made: job.made.clone(),
                                    budget: job.budget,
                                    cell: None,
                                    problem: Some(e),
                                },
                            };
                            found.retain(|g| !same(g.point, f.point));
                            found.push(f);
                            changed = true;
                        }
                    }
                }
            }
            let next = wanted.iter().copied().find(|&p| {
                !found
                    .iter()
                    .any(|f| same(f.point, p) && is_current(f, &src.made, src.budget))
            });
            let Some(p) = next else {
                break;
            };
            self.probe_blocks.job = Some(ProbeJob::start(
                src.clone(),
                p,
                self.probe_blocks.kept.clone(),
            ));
            if self.defer_blocks {
                break;
            }
        }
        let new = Some(Arc::new(Findings(found)));
        if new != old {
            self.display.probe_findings = new;
        }
        changed
    }

    /// Trace the enabled streamline sets of the open overview through the
    /// blocks of its file while no region's cells show
    /// ([`crate::stream_blocks`]): the sets not traced as they are now,
    /// with `defer_blocks` on a thread of their own, put in place by a
    /// later call; otherwise now. True when a trace was put in place.
    pub fn sync_streams(&mut self) -> bool {
        use crate::probe_blocks::Kept;
        use crate::stream_blocks::{StreamJob, install, most_blocks, same_sets, todo};
        let budget = self.budget_bytes();
        let open = self.mesh.as_ref().filter(|m| m.blocks.is_none());
        let found =
            open.and_then(|m| Some((crate::probe_blocks::source(m, budget)?, m.mesh.clone())));
        let c = &mut self.probe_blocks;
        let overview = found.is_some();
        let Some((src, domain)) = found.filter(|_| !self.display.streams.is_empty()) else {
            // The cells shown hold the lines ([`crate::stream::ensure`]),
            // or there are none.
            for j in [c.stream_job.take(), c.stream_ending.take()]
                .into_iter()
                .flatten()
            {
                j.stop();
            }
            if overview {
                self.display.stream_traces = None;
            }
            return false;
        };
        let most = most_blocks(&src);
        let keep = |kept: &mut Vec<Arc<Kept>>, used: Vec<Arc<Kept>>| {
            for b in used {
                kept.retain(|x| x.block != b.block);
                kept.push(b);
            }
            let over = kept.len().saturating_sub(most);
            kept.drain(..over);
        };
        // The blocks a trace stopped for other sets read, once it ends.
        if let Some(j) = c.stream_ending.take() {
            match j.take(false) {
                Some(out) => keep(&mut c.stream_kept, out.kept),
                None => c.stream_ending = Some(j),
            }
        }
        let mut changed = false;
        loop {
            let want = todo(
                &self.display.streams,
                self.display.stream_traces.as_deref(),
                budget,
            );
            if let Some(job) = c.stream_job.take() {
                let alike = job.budget == budget && same_sets(&job.sets, &want);
                match job.take(alike && !self.defer_blocks) {
                    Some(out) => {
                        changed |= install(&mut self.display, out.traced);
                        c.stream_kept = out.kept;
                        c.stream_problem = out.problem;
                        continue;
                    }
                    None if alike => {
                        c.stream_job = Some(job);
                        break;
                    }
                    None => {
                        // Other sets now: what it read is kept once it ends.
                        job.stop();
                        c.stream_ending = Some(job);
                    }
                }
            }
            if want.is_empty() {
                break;
            }
            let mut kept = c.kept.clone();
            for b in &c.stream_kept {
                if !kept.iter().any(|x| x.block == b.block) {
                    kept.push(b.clone());
                }
            }
            c.stream_job = Some(StreamJob::start(src.clone(), domain.clone(), want, kept));
            if self.defer_blocks {
                break;
            }
        }
        changed
    }

    /// Cut the enabled slices and iso-surfaces of the open overview
    /// through the blocks of its file ([`crate::cut_blocks`]): forget the
    /// cuts no longer wanted, put those cut in place, and cut those not
    /// yet cut (with `defer_blocks`, on a thread of their own once they
    /// have rested [`crate::cut_blocks::REST`], put in place by a later
    /// call). True when the cuts shown changed.
    fn sync_cuts(&mut self) -> bool {
        use crate::cut_blocks::{Cut, CutJob, Cuts, REST, STOPPED, Want, wanted};
        let budget = self.budget_bytes();
        let open = self
            .mesh
            .as_ref()
            .filter(|m| m.blocks.is_none() && m.overview.is_some());
        let c = &mut self.probe_blocks;
        let Some((m, src)) = open.and_then(|m| Some((m, crate::probe_blocks::source(m, budget)?)))
        else {
            if let Some(j) = c.cut_job.take() {
                j.stop();
            }
            c.cut_rest = None;
            let had = self.display.block_cuts.take().is_some();
            return had;
        };
        crate::field::ensure_field(&mut self.display, &m.mesh, &m.fields);
        let origin = m.mesh.bounds().center();
        let value_origin = self.display.field_values().map_or(0.0, |f| f.origin);
        let want = wanted(&self.display, origin, value_origin, &src.made, &self.tokens);
        // The cuts no longer wanted go at once: their items show on the
        // preview grid until cut again.
        let mut have: Vec<Arc<Cut>> = self
            .display
            .block_cuts
            .as_deref()
            .map(|c| c.0.clone())
            .unwrap_or_default();
        let before = have.len();
        have.retain(|c| want.iter().any(|w| c.serves(w, budget)));
        let mut changed = have.len() != before;
        loop {
            let todo: Vec<Want> = want
                .iter()
                .filter(|w| !have.iter().any(|c| c.serves(w, budget)))
                .cloned()
                .collect();
            if let Some(job) = c.cut_job.take() {
                let alike = job.budget == budget && job.todo == todo;
                match job.take(alike && !self.defer_blocks) {
                    Some(out) => {
                        c.cut_kept = out.kept;
                        c.cut_problem = out
                            .cuts
                            .iter()
                            .filter_map(|x| x.problem.clone())
                            .find(|p| p.message != STOPPED);
                        for cut in out.cuts {
                            let fresh = !have.iter().any(|h| h.want == cut.want);
                            if fresh && want.iter().any(|w| cut.serves(w, budget)) {
                                have.push(Arc::new(cut));
                                changed = true;
                            }
                        }
                        continue;
                    }
                    None if alike => {
                        c.cut_job = Some(job);
                        break;
                    }
                    // Other cuts wanted now: this one is dropped.
                    None => job.stop(),
                }
            }
            if todo.is_empty() {
                c.cut_rest = None;
                break;
            }
            if self.defer_blocks {
                // In the window: once the items have rested.
                match &c.cut_rest {
                    Some((w, t)) if *w == todo && t.elapsed() >= REST => c.cut_rest = None,
                    Some((w, _)) if *w == todo => break,
                    _ => {
                        c.cut_rest = Some((todo, Instant::now()));
                        break;
                    }
                }
            }
            let mut kept = c.kept.clone();
            for b in c.stream_kept.iter().chain(&c.cut_kept) {
                if !kept.iter().any(|x| x.block == b.block) {
                    kept.push(b.clone());
                }
            }
            c.cut_job = Some(CutJob::start(src.clone(), todo, kept));
            if self.defer_blocks {
                break;
            }
        }
        if changed {
            self.display.block_cuts = (!have.is_empty()).then(|| Arc::new(Cuts(have)));
        }
        changed
    }

    /// Follow the cut of the open overview's slices and iso-surfaces
    /// through its blocks (`defer_blocks`): start it once they have
    /// rested, and put it in place and draw again once cut. True while
    /// it waits or runs (the window asks again).
    pub fn poll_cuts(&mut self) -> bool {
        let c = &self.probe_blocks;
        match (&c.cut_job, &c.cut_rest) {
            (Some(j), _) if j.is_done() => {
                self.redraw();
                true
            }
            (Some(_), _) => true,
            (None, Some((_, t))) => {
                if t.elapsed() >= crate::cut_blocks::REST {
                    self.redraw();
                }
                true
            }
            (None, None) => false,
        }
    }

    /// Stop cutting the slices and iso-surfaces through the blocks: they
    /// stay on the preview grid and are not cut again until they or the
    /// memory budget change.
    pub fn cancel_cuts(&mut self) {
        if let Some(j) = &self.probe_blocks.cut_job {
            j.stop();
        }
    }

    /// Put the streamlines traced through the open overview's blocks in
    /// place once traced (`defer_blocks`) and draw again. True while they
    /// are traced, or when they were put in place now (the window draws
    /// again).
    pub fn poll_streams(&mut self) -> bool {
        match &self.probe_blocks.stream_job {
            Some(j) if j.is_done() => {
                self.redraw();
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    /// Stop tracing the streamlines through the blocks: the lines end
    /// where the blocks read so far end, and those sets are not traced
    /// again until they or the memory budget change.
    pub fn cancel_streams(&mut self) {
        if let Some(j) = &self.probe_blocks.stream_job {
            j.stop();
        }
    }

    /// The blocks the enabled box, sphere and slab regions of the open
    /// overview touch; `None` when the open mesh is not an overview.
    pub fn blocks_wanted(&self) -> Option<Vec<usize>> {
        let o = self.mesh.as_ref()?.overview.as_deref()?;
        Some(crate::blocks::wanted(o, &self.display.regions))
    }

    /// Show the cells the regions of the open overview need: read the
    /// blocks they touch that are not read (with `defer_blocks`, on a
    /// thread of their own, put in place by a later call once read), or
    /// show the overview again once no region needs a block. True when
    /// the mesh shown changed.
    fn sync_blocks(&mut self) -> bool {
        let Some(m) = &self.mesh else {
            return false;
        };
        let Some(o) = m.overview.clone() else {
            return false;
        };
        let wanted = crate::blocks::wanted(&o, &self.display.regions);
        let loaded: &[usize] = m.blocks.as_ref().map_or(&[], |b| &b.subset.blocks);
        let running = self.block_job.take();
        // The blocks read hold every cell the regions take: a region made
        // smaller keeps them, none at all shows the overview again.
        if crate::blocks::within(&wanted, loaded) {
            if let Some(j) = running {
                j.stop();
            }
            self.blocks_problem = None;
            return wanted.is_empty() && m.blocks.is_some() && self.show_blocks(None);
        }
        let job = match running {
            // A read of blocks that hold these goes on.
            Some(j) if crate::blocks::within(&wanted, &j.blocks) => j,
            other => {
                if let Some(j) = other {
                    j.stop();
                }
                if let Err(e) = crate::blocks::fits(&o, &wanted, self.budget_bytes()) {
                    self.blocks_problem = Some((wanted, Some(e)));
                    return false;
                }
                // Not again the read that failed or was stopped (beyond
                // the budget, it was not tried).
                if self.blocks_problem.as_ref().is_some_and(|(b, e)| {
                    *b == wanted && e.as_ref().is_none_or(|e| e.code != "BLOCK006")
                }) {
                    return false;
                }
                self.blocks_problem = None;
                let cells = crate::blocks::cells_of(&o, &wanted);
                crate::blocks::BlockJob::start(
                    m.file(),
                    wanted,
                    cells,
                    m.evidence.clone(),
                    crate::blocks::volume_ranges(&o),
                )
            }
        };
        match job.take(!self.defer_blocks) {
            None => {
                self.block_job = Some(job);
                false
            }
            Some(Ok(read)) => self.show_blocks(Some(read)),
            Some(Err(e)) => {
                let stopped = e.code == "MESH019";
                self.blocks_problem = Some((job.blocks, (!stopped).then_some(e)));
                false
            }
        }
    }

    /// Show the blocks `read`, or the overview again (`None`): the fields
    /// derived and calculated are made again on the cells shown, and what
    /// names cells of the mesh shown before (picked cells and faces, the
    /// cells of probes, the quality, the values found) is dropped or found
    /// again. True when the mesh shown changed.
    fn show_blocks(&mut self, read: Option<crate::blocks::Read>) -> bool {
        let Some(m) = &mut self.mesh else {
            return false;
        };
        let (mesh, mut fields, blocks) = match read {
            Some(r) => {
                let overview = match &m.blocks {
                    Some(b) => b.overview.clone(),
                    None => (m.mesh.clone(), m.fields.clone()),
                };
                let blocks = crate::blocks::Blocks {
                    subset: Arc::new(r.subset),
                    overview,
                };
                (Arc::new(r.mesh), r.fields, Some(blocks))
            }
            None => match m.blocks.take() {
                Some(b) => (b.overview.0, (*b.overview.1).clone(), None),
                None => return false,
            },
        };
        for made in m.fields.made() {
            if let Ok((set, _)) = fields.remake(&mesh, made.clone()) {
                fields = set;
            }
        }
        let d = &mut self.display;
        let halo = blocks.as_ref().map(|b| b.subset.halo.as_slice());
        forget_cells(d, &mesh, halo);
        keep_field(d, &fields);
        m.mesh = mesh;
        m.fields = Arc::new(fields);
        m.blocks = blocks;
        self.preview = None;
        self.clip_base = None;
        true
    }

    /// Put the blocks read for the regions in place once they are read
    /// (`defer_blocks`) and draw again. True while they are read, or when
    /// they were put in place now (the window draws again).
    pub fn poll_blocks(&mut self) -> bool {
        match &self.block_job {
            Some(j) if j.is_done() => {
                self.redraw();
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    /// Stop reading the blocks for the regions; the mesh shown stays, and
    /// those blocks are not read again until the regions need others.
    pub fn cancel_blocks(&mut self) {
        if let Some(j) = self.block_job.take() {
            j.stop();
            self.blocks_problem = Some((j.blocks, None));
        }
    }

    fn stop_blocks(&mut self) {
        if let Some(j) = self.block_job.take() {
            j.stop();
        }
        self.probe_blocks.clear();
        self.blocks_problem = None;
        if let Some(j) = self.preview_job.take() {
            j.stop();
        }
        self.preview_problem = None;
    }

    /// How many slices, iso-surfaces and arrows show.
    fn extracts_showing(&self) -> usize {
        let d = &self.display;
        d.slices.iter().filter(|s| s.enabled).count()
            + d.isos.iter().filter(|i| i.enabled).count()
            + usize::from(d.arrows_shown())
    }

    /// Read the preview grid of the open overview the first time a
    /// slice, an iso-surface or the arrows show on it (with
    /// `defer_blocks`, on a thread of its own, put in place by a later
    /// call once read). True when it was put in place now.
    fn sync_preview(&mut self) -> bool {
        let Some(m) = &self.mesh else {
            return false;
        };
        let Some(o) = m.overview.as_deref() else {
            return false;
        };
        // the overview's fields, shown or kept while blocks show
        let fields = match &m.blocks {
            Some(b) => b.overview.1.clone(),
            None => m.fields.clone(),
        };
        let showing = self.extracts_showing();
        if fields.preview().is_some() || (m.blocks.is_some() && self.preview_job.is_none()) {
            return false;
        }
        let job = match self.preview_job.take() {
            Some(j) => j,
            None => {
                if showing == 0 {
                    return false;
                }
                match &self.preview_problem {
                    Some((_, Some(_))) => return false,
                    Some((at, None)) if showing <= *at => return false,
                    _ => {}
                }
                self.preview_problem = None;
                crate::preview::PreviewJob::start(
                    m.path.clone(),
                    self.preview_cells,
                    crate::blocks::volume_ranges(o),
                    self.cache_dir.clone(),
                    self.preview_hold.clone(),
                )
            }
        };
        match job.take(!self.defer_blocks) {
            None => {
                self.preview_job = Some(job);
                false
            }
            Some(Ok(p)) => {
                fields.set_preview(Arc::new(p));
                m.blocks.is_none()
            }
            Some(Err(e)) => {
                let stopped = e.code == "MESH019";
                self.preview_problem = Some((showing, (!stopped).then_some(e)));
                false
            }
        }
    }

    /// Put the preview grid of the open overview in place once it is read
    /// (`defer_blocks`) and draw again. True while it is read, or when it
    /// was put in place now (the window draws again).
    pub fn poll_preview(&mut self) -> bool {
        match &self.preview_job {
            Some(j) if j.is_done() => {
                self.redraw();
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    /// The offer to convert the mesh at `path` to a blocked copy: when it
    /// is not a blocked VTKHDF file and its whole read needs more than the
    /// memory budget ([`crate::convert`], card 4).
    pub fn convert_offer(&self, path: &Path) -> Option<crate::convert::Offer> {
        crate::convert::offer(path, self.budget_bytes())
    }

    /// Convert the mesh of `offer` to its blocked copy on a thread of its
    /// own (one at a time: a conversion running is stopped).
    pub fn start_converting(&mut self, offer: &crate::convert::Offer) {
        if let Some(j) = self.convert_job.take() {
            j.stop();
        }
        self.convert_job = Some(crate::convert::ConvertJob::start(
            offer.path.clone(),
            offer.out.clone(),
        ));
    }

    /// The conversion's end once it ended: the blocked copy to open, or
    /// why there is none (MESH019 when stopped); `None` while it runs or
    /// when none does. With `wait`, waits for it.
    pub fn poll_convert(&mut self, wait: bool) -> Option<Result<PathBuf, MeshError>> {
        let j = self.convert_job.as_ref()?;
        let r = j.take(wait)?;
        let out = j.out.clone();
        self.convert_job = None;
        Some(r.map(|_| out))
    }

    /// Stop converting; nothing is left behind and the window stays as
    /// it is.
    pub fn cancel_convert(&mut self) {
        if let Some(j) = &self.convert_job {
            j.stop();
        }
    }

    /// Stop reading the preview grid; it is read again once more slices,
    /// iso-surfaces or arrows show.
    pub fn cancel_preview(&mut self) {
        if let Some(j) = self.preview_job.take() {
            j.stop();
            self.preview_problem = Some((self.extracts_showing(), None));
        }
    }

    /// Compute the derived field of `recipe` ([`crate::derive`]) on the
    /// open mesh and add it to the mesh's fields, in place of one the
    /// recipe made before, then draw again; the name of the field made.
    pub fn derive(
        &mut self,
        recipe: crate::derive::Recipe,
    ) -> Result<&'static str, crate::derive::Refusal> {
        let name = recipe.field();
        self.make(crate::derive::Made::Quantity(Box::new(recipe)))?;
        Ok(name)
    }

    /// Compute the field of `formula` ([`crate::calc`]) on the open mesh
    /// and add it to the mesh's fields, as [`Session::derive`]; the names
    /// of the fields made, the formula's first, then those made from it
    /// again.
    pub fn calculate(
        &mut self,
        formula: crate::calc::Formula,
    ) -> Result<Vec<String>, crate::derive::Refusal> {
        self.make(crate::derive::Made::Formula(formula))
    }

    /// Make the field of `made` (again), and every field made from it,
    /// then draw again; the names of the fields made. Refused, with
    /// nothing changed, when a field made again changes between scalar
    /// and vector while items are made from it.
    pub fn make(
        &mut self,
        made: crate::derive::Made,
    ) -> Result<Vec<String>, crate::derive::Refusal> {
        use crate::derive::Refusal;
        let Some(m) = &self.mesh else {
            return Err(Refusal::NoFields);
        };
        let (set, names) = m.fields.remake(&m.mesh, made)?;
        for n in &names {
            let before = m.fields.get(n).map(|f| f.components);
            let after = set.get(n).map(|f| f.components);
            if before.is_some() && before != after {
                let users = self.users_of(n);
                if !users.is_empty() {
                    return Err(Refusal::InUse(n.clone(), users));
                }
            }
        }
        if let Some(m) = &mut self.mesh {
            m.fields = Arc::new(set);
        }
        for n in &names {
            self.forget_values(n);
        }
        self.redraw();
        Ok(names)
    }

    /// The ids of the items made from field `name`: iso-surfaces, the
    /// arrows, streamline sets.
    fn users_of(&self, name: &str) -> Vec<String> {
        let Some(m) = &self.mesh else {
            return Vec::new();
        };
        let d = &self.display;
        let mut users: Vec<Item> = Vec::new();
        for (k, iso) in d.isos.iter().enumerate() {
            if iso.field.name == name {
                users.push(Item::Iso(k as u32));
            }
        }
        if d.arrows.as_ref().is_some_and(|a| a.field == name) {
            users.push(Item::Arrows);
        }
        for (k, st) in d.streams.iter().enumerate() {
            if st.field == name || st.color.as_ref().is_some_and(|c| c.name == name) {
                users.push(Item::Stream(k as u32));
            }
        }
        users.iter().map(|i| i.id(&m.mesh)).collect()
    }

    /// Remove derived or calculated field `name` from the open mesh's
    /// fields. Refused while an iso-surface, the arrows, a streamline
    /// set or another made field is made from it (their ids and names
    /// are given); colouring by it moves on to the result's first field.
    pub fn underive(&mut self, name: &str) -> Result<(), crate::derive::Refusal> {
        if name == crate::schlieren::FIELD && self.display.schlieren.is_some() {
            return self.clear_schlieren();
        }
        self.unmake(name)
    }

    /// [`Session::underive`], the schlieren image's field too.
    pub(crate) fn unmake(&mut self, name: &str) -> Result<(), crate::derive::Refusal> {
        use crate::derive::Refusal;
        let Some(m) = &self.mesh else {
            return Err(Refusal::NotDerived(name.into()));
        };
        let set = m.fields.unmake(name)?;
        let users = self.users_of(name);
        if !users.is_empty() {
            return Err(Refusal::InUse(name.into(), users));
        }
        let first = set.names().first().map(|n| n.to_string());
        if let Some(m) = &mut self.mesh {
            m.fields = Arc::new(set);
        }
        let d = &mut self.display;
        if d.field.as_ref().is_some_and(|c| c.name == name) {
            d.field = first.map(|name| crate::field::FieldChoice {
                name,
                component: Component::Magnitude,
            });
            if d.field.is_none() && d.color_by == ColorBy::Field {
                d.color_by = ColorBy::Solid;
            }
        }
        self.forget_values(name);
        self.redraw();
        Ok(())
    }

    /// Drop what the display computed from field `name` (it changed).
    fn forget_values(&mut self, name: &str) {
        let d = &mut self.display;
        if d.field_values
            .as_ref()
            .is_some_and(|v| v.choice.name == name)
        {
            d.field_values = None;
        }
        d.stream_traces = None;
    }

    /// Follow the clip preview: put a finished surface in place and start
    /// the builds it needs (the surface without the moving planes, and,
    /// once the planes have rested for [`ClipPreview::REST`], the exact
    /// cut; one of each at a time, the latest display winning). True
    /// while the preview goes on; the window asks every frame.
    pub fn poll_surface(&mut self) -> bool {
        if self.extras_preview.is_some() {
            let new = self.preview_grids();
            let going = self.poll_slices();
            if new && going {
                // A grid came in: the window draws the preview from it.
                self.surface_revision += 1;
            }
            return going;
        }
        let (Some(p), Some(m)) = (&mut self.preview, &mut self.mesh) else {
            self.preview = None;
            return false;
        };
        if let Some(surface) = p.exact_job.as_ref().and_then(|j| j.take(false)) {
            let job = p.exact_job.take();
            if let Some(job) = job.filter(|j| same_display(&j.display, &self.display)) {
                // The surface without the moving planes is kept for the
                // next drag of them (a plane switched off cuts nothing,
                // so it stands for any place of the plane).
                if let Some((_, base, _)) = p.base.take() {
                    self.clip_base = Some(ClipBase {
                        display: p.base_display(&job.display, &job.display),
                        job: None,
                        surface: Some(base),
                    });
                }
                m.surface = surface;
                m.built_for = job.display;
                self.surface_revision += 1;
                self.preview = None;
                return false;
            }
        }
        let base = p.base_display(&m.built_for, &self.display);
        if let Some(surface) = p.base_job.as_ref().and_then(|j| j.take(false))
            && let Some(job) = p
                .base_job
                .take()
                .filter(|j| same_display(&j.display, &base))
        {
            self.surface_revision += 1;
            p.base = Some((job.display, Arc::new(surface), self.surface_revision));
        }
        if p.base_job.is_none() && p.base.as_ref().is_none_or(|b| !same_display(&b.0, &base)) {
            // One built ahead of the drag, or kept from the last.
            match self.clip_base.take() {
                Some(ClipBase {
                    display,
                    job,
                    surface,
                }) if same_display(&display, &base) => {
                    if let Some(surface) = surface {
                        self.surface_revision += 1;
                        p.base = Some((display, surface, self.surface_revision));
                    } else {
                        p.base_job = job;
                    }
                }
                other => self.clip_base = other,
            }
            if p.base_job.is_none() && p.base.as_ref().is_none_or(|b| !same_display(&b.0, &base)) {
                p.base_job = Some(SurfaceJob::start(m, &self.tokens, base));
            }
        }
        // The thin layer: one build at a time, of the latest display.
        if let Some(surface) = p.layer_job.as_ref().and_then(|j| j.take(false))
            && let Some(job) = p.layer_job.take()
        {
            self.surface_revision += 1;
            p.layer = Some((job.display, Arc::new(surface), self.surface_revision));
        }
        if p.layer_job.is_none()
            && m.mesh.cell_count() > 0
            && p.layer
                .as_ref()
                .is_none_or(|l| !same_display(&l.0, &self.display))
        {
            p.layer_job = Some(SurfaceJob::layer(
                m,
                &self.tokens,
                self.display.clone(),
                p.moving.clone(),
            ));
        }
        let rested = p.changed.is_none_or(|t| t.elapsed() >= ClipPreview::REST);
        if rested && p.exact_job.is_none() {
            p.exact_job = Some(SurfaceJob::start(m, &self.tokens, self.display.clone()));
        }
        true
    }

    /// Get ready for a drag of clip plane `k` in the window (its handle
    /// is under the pointer): bin the cells for the thin layer and build
    /// the surface without the plane on threads of their own, so the drag
    /// draws the cut from its first steps. Nothing when one is built or
    /// building already, or without `defer_clips`.
    pub fn warm_clip(&mut self, k: usize) {
        if !self.defer_clips || self.preview.is_some() {
            return;
        }
        let Some(m) = &self.mesh else { return };
        if m.mesh.cell_count() == 0 || !same_display(&m.built_for, &self.display) {
            return;
        }
        let Some(&clip) = self.display.clips.get(k).filter(|c| c.enabled) else {
            return;
        };
        let mut d = self.display.clone();
        d.clips[k] = Clip {
            enabled: false,
            ..clip
        };
        if self
            .clip_base
            .as_ref()
            .is_some_and(|b| same_display(&b.display, &d))
        {
            return;
        }
        let (mesh, fields) = (m.mesh.clone(), m.fields.clone());
        std::thread::spawn(move || {
            fields.bins(&mesh);
        });
        self.clip_base = Some(ClipBase {
            job: Some(SurfaceJob::start(m, &self.tokens, d.clone())),
            display: d,
            surface: None,
        });
    }

    /// Follow the slice preview: put the moving slices' exact faces in
    /// place once built for the display now, and start their build once
    /// they have rested for [`ClipPreview::REST`]. True while the preview
    /// goes on.
    fn poll_slices(&mut self) -> bool {
        let (Some(p), Some(m)) = (&mut self.extras_preview, &mut self.mesh) else {
            self.extras_preview = None;
            return false;
        };
        let kept = self
            .built_from
            .as_ref()
            .is_some_and(|b| b.is(m, &self.tokens));
        if let Some(part) = p.job.as_ref().and_then(|j| j.take(false)) {
            let job = p.job.take();
            if let Some(job) = job.filter(|j| {
                kept && j.key == m.surface.key.0 && same_display(&j.display, &self.display)
            }) {
                m.surface.splice(part);
                m.built_for = job.display;
                self.surface_revision += 1;
                self.extras_preview = None;
                return false;
            }
        }
        let rested = p.changed.is_none_or(|t| t.elapsed() >= ClipPreview::REST);
        if rested && p.job.is_none() {
            p.job = Some(SurfaceJob::extras(m, &self.tokens, self.display.clone()));
        }
        true
    }

    /// What the renderer draws for the slices moving in the window
    /// ([`crate::slice_preview::SliceDraw`]); `None` without a slice
    /// preview.
    pub fn slice_drawn(&self) -> Option<SliceDraw> {
        let p = self
            .extras_preview
            .as_ref()
            .filter(|p| !p.slices.is_empty())?;
        let m = self.mesh.as_ref()?;
        let s = &m.surface;
        let d = &self.display;
        let o = s.origin;
        // Until the grid of the field shown is built the old faces stay.
        if d.field_values().is_some() && p.grid.is_none() {
            return None;
        }
        let b = m.mesh.bounds();
        let mut polygons = Vec::new();
        let mut picked = false;
        for &k in &p.slices {
            let Some(slice) = d.slices.get(k).filter(|x| x.enabled) else {
                continue;
            };
            picked |= d.selection.contains(&Item::Slice(k as u32));
            let n = slice.normal;
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let unit = n.map(|x| (x / len) as f32);
            for origin in slice.plane_origins() {
                let poly = crate::slice_preview::plane_in_box(origin, n, &b);
                if !poly.is_empty() {
                    let rel = poly
                        .iter()
                        .map(|q| [0, 1, 2].map(|i| (q[i] - o[i]) as f32))
                        .collect();
                    polygons.push((rel, unit));
                }
            }
        }
        let parts: Vec<&crate::surface::SlicePart> = s
            .slice_parts
            .iter()
            .filter(|x| p.slices.contains(&(x.slice as usize)))
            .collect();
        let mut hide_faces: Vec<std::ops::Range<u32>> =
            parts.iter().map(|x| x.faces.clone()).collect();
        // Arrows on the slices stay where the slices were: left out too.
        hide_faces.push(s.arrow_faces.clone());
        // (grouped by the clip planes' targets, they are in item_faces)
        hide_faces.extend(
            s.item_faces
                .iter()
                .filter(|(i, _)| *i == Item::Arrows)
                .map(|(_, r)| r.clone()),
        );
        let hide_edges = parts.iter().map(|x| x.edges.clone()).collect();
        let color = parts
            .iter()
            .find(|x| !x.faces.is_empty())
            .and_then(|x| s.indices.get(x.faces.start as usize))
            .and_then(|&i| s.colors.get(i as usize).copied())
            .unwrap_or_else(|| self.tokens.mesh.field.none.linear());
        Some(SliceDraw {
            polygons,
            grid: d.field_values().and(p.grid.clone()),
            color,
            selection_mix: if picked {
                self.tokens.mesh.selection_mix.clamp(0.0, 1.0)
            } else {
                0.0
            },
            hide_faces: crate::slice_preview::merged(hide_faces),
            hide_edges: crate::slice_preview::merged(hide_edges),
            clips: preview_clips(
                d,
                o,
                Item::Slice(p.slices.first().copied().unwrap_or(0) as u32),
            ),
        })
    }

    /// What the renderer draws for the iso-surface whose value changed in
    /// the window ([`crate::slice_preview::IsoDraw`]); `None` without
    /// one.
    pub fn iso_drawn(&self) -> Option<IsoDraw> {
        let p = self.extras_preview.as_ref()?;
        let m = self.mesh.as_ref()?;
        let s = &m.surface;
        let d = &self.display;
        let &k = p.isos.first()?;
        let iso = d.isos.get(k).filter(|i| i.enabled)?;
        let grid = p.iso_grid.clone()?;
        let texels = p.iso_texels.as_ref()?.1.clone();
        let field = match iso.color {
            crate::IsoColor::Field if d.field_values().is_some() => Some(p.grid.clone()?),
            crate::IsoColor::Field | crate::IsoColor::Solid => None,
        };
        let picked = d.selection.contains(&Item::Iso(k as u32));
        let rgb = crate::extract::iso_color(d, &self.tokens, k);
        let mix = self.tokens.mesh.selection_mix.clamp(0.0, 1.0);
        let rgb = if picked && field.is_none() {
            crate::extract::mixed(rgb, self.tokens.mesh.selection, mix)
        } else {
            rgb
        };
        Some(IsoDraw {
            grid,
            texels,
            color: rgb.linear(),
            field,
            selection_mix: if picked { mix } else { 0.0 },
            hide_faces: s
                .iso_parts
                .iter()
                .filter(|x| x.iso as usize == k)
                .map(|x| x.faces.clone())
                .collect(),
            clips: preview_clips(d, s.origin, Item::Iso(k as u32)),
        })
    }

    /// The flames, smoke and fog drawn now ([`crate::gas`]), relative to
    /// the surface's origin; `None` without any.
    pub fn gas_drawn(&self) -> Option<crate::gas::GasDraw> {
        let g = self.display.gas.as_ref().filter(|g| g.shown())?;
        let m = self.mesh.as_ref()?;
        let origin = m.surface.origin;
        Some(crate::gas::GasDraw {
            grid: self.gas.grid(&m.mesh, &m.fields, g, origin)?,
            clips: preview_clips(&self.display, origin, Item::Gas),
        })
    }

    /// The box around the porous structure as the view shows it.
    pub fn porous_bounds(&self) -> Option<murmel_mesh::Bounds> {
        let p = self.porous.as_ref()?;
        p.bounds(p.view_in(self.mesh.as_ref().map(|m| m.path.as_path())))
    }

    /// The porous structure's preview ([`crate::porous`]), relative to
    /// the open mesh's surface origin; `None` without one shown.
    pub fn porous_drawn(&self) -> Option<crate::porous::PorousDraw> {
        let p = self.porous.as_ref()?;
        let shift = self.mesh.as_ref().map_or([0.0; 3], |m| m.surface.origin);
        let view = p.view_in(self.mesh.as_ref().map(|m| m.path.as_path()));
        let d = &self.display;
        let clips = d
            .active_clips()
            .filter(|c| c.targets.kinds().0)
            .map(|c| {
                let n = c.normal;
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                let n = n.map(|x| x / len);
                let dd: f64 = (0..3).map(|k| n[k] * (shift[k] - c.origin[k])).sum();
                [n[0] as f32, n[1] as f32, n[2] as f32, dd as f32]
            })
            .collect();
        let mut d = p.drawn(shift, view, self.tokens.mesh.field.porous.linear(), clips)?;
        d.material = self.porous_material.unwrap_or(self.look.material);
        Some(d)
    }

    /// Show `p` in place of the particles shown. The mesh's look hangs
    /// on whether results show inside it, so its surface is built again
    /// when particles come or go, and only then.
    pub fn set_particles(&mut self, p: Option<crate::particles::Particles>) {
        self.particles = p;
        self.particles_changed();
    }

    /// After a change of the particles' settings: see
    /// [`Session::set_particles`].
    pub fn particles_changed(&mut self) {
        let shown = self.particles.as_ref().is_some_and(|p| p.view().enabled);
        if self.display.particles_shown != shown {
            self.display.particles_shown = shown;
            self.redraw();
        }
    }

    /// The particles as the renderer draws them, relative to the open
    /// mesh's surface origin; `None` without any shown.
    pub fn particles_drawn(&self) -> Option<crate::particles::ParticleDraw> {
        let origin = self.mesh.as_ref().map_or([0.0; 3], |m| m.surface.origin);
        let c = &self.tokens.mesh.field;
        // They are a result with no id of its own: planes that name their
        // targets leave them whole.
        let clips = self
            .display
            .active_clips()
            .filter(|c| {
                matches!(
                    c.targets,
                    crate::targets::Targets::All | crate::targets::Targets::Results
                )
            })
            .map(|c| {
                (
                    c.normal,
                    -(0..3).map(|k| c.normal[k] * c.origin[k]).sum::<f64>(),
                )
            });
        let p = self.particles.as_ref()?;
        let mut d = p.drawn(origin, c.particle, c.none, c.liquid_thin, clips)?;
        d.material = p.view().material.unwrap_or(self.look.material);
        Some(d)
    }

    /// Whether a clear body (water, glass) may be drawn, which bends the
    /// light: with a lit environment and a material that does.
    pub fn clear_bodies(&self) -> bool {
        let bends = |m: &crate::look::Material| m.bends().is_some();
        self.look.physical()
            && (bends(&self.look.material)
                || self.display.materials.values().any(bends)
                || self
                    .particles
                    .as_ref()
                    .and_then(|p| p.view().material.as_ref())
                    .is_some_and(bends)
                || self.rider_drawn().is_some_and(|d| bends(&d.material)))
    }

    /// The materials drawn ([`crate::look`]): slot 0 the look of every
    /// surface, then each item's own, at most [`MAX_MATERIALS`] in all
    /// (items past that take the look's), with the faces each covers in
    /// the surface's `indices` (the mesh's own faces are every face
    /// before the extras).
    pub fn material_slots(&self) -> MaterialSlots {
        let mut out = MaterialSlots {
            table: vec![self.look.material],
            mesh: 0,
            ranges: Vec::new(),
        };
        let Some(s) = self.surface() else {
            return out;
        };
        for (item, mat) in &self.display.materials {
            if out.table.len() >= MAX_MATERIALS {
                break;
            }
            let slot = out.table.len() as u8;
            let mut covers: Vec<std::ops::Range<u32>> = Vec::new();
            match *item {
                // the mesh's faces and those of its surface: one is drawn
                Item::Mesh | Item::MeshSurface => {
                    if (*item == Item::MeshSurface) != self.display.mesh_surface_on() {
                        continue;
                    }
                    out.mesh = slot;
                }
                Item::Slice(k) => covers.extend(
                    s.slice_parts
                        .iter()
                        .filter(|p| p.slice == k)
                        .map(|p| p.faces.clone()),
                ),
                Item::Iso(k) => covers.extend(
                    s.iso_parts
                        .iter()
                        .filter(|p| p.iso == k)
                        .map(|p| p.faces.clone()),
                ),
                other => covers.extend(
                    s.item_faces
                        .iter()
                        .filter(|(i, _)| *i == other)
                        .map(|(_, r)| r.clone()),
                ),
            }
            out.table.push(*mat);
            out.ranges.extend(covers.into_iter().map(|r| (r, slot)));
        }
        out
    }

    /// Put the exact surface of `display` in place now, waiting for the
    /// build of it already running or building it here; nothing to do
    /// without a preview. Tools call this first, so what they read or
    /// draw is the exact cut.
    pub fn settle(&mut self) {
        if let Some(p) = self.extras_preview.take()
            && let Some(m) = &mut self.mesh
        {
            let done = p
                .job
                .filter(|j| j.key == m.surface.key.0 && same_display(&j.display, &self.display))
                .and_then(|j| j.take(true));
            match done {
                Some(part) => m.surface.splice(part),
                None => {
                    m.surface
                        .rebuild_extras(&m.mesh, Some(&m.fields), &self.tokens, &self.display)
                }
            }
            m.built_for = self.display.clone();
            self.surface_revision += 1;
        }
        let Some(p) = self.preview.take() else {
            return;
        };
        let Some(m) = &mut self.mesh else {
            return;
        };
        let done = p
            .exact_job
            .filter(|j| same_display(&j.display, &self.display))
            .and_then(|j| j.take(true));
        m.surface = done.unwrap_or_else(|| {
            Surface::build_with(&m.mesh, Some(&m.fields), &self.tokens, &self.display)
        });
        m.built_for = self.display.clone();
        self.surface_revision += 1;
    }

    /// The open mesh, or one with nothing in it: what names, selects and
    /// draws the things that stand without a mesh (clip planes, cutouts,
    /// added geometries, spray files) reads this, so it need not ask
    /// whether a mesh is open.
    pub fn mesh_or_empty(&self) -> &Mesh {
        match &self.mesh {
            Some(m) => &m.mesh,
            None => empty_mesh(),
        }
    }

    /// The surface drawn: the open mesh's, or without one that of the
    /// added geometries and the spray files (`None` when none shows).
    pub fn surface(&self) -> Option<&Surface> {
        match &self.mesh {
            Some(m) => Some(&m.surface),
            None => self.scene.as_ref(),
        }
    }

    /// The point the picture is drawn relative to and the radius about
    /// it, for overlays that project points: the surface's, else the
    /// world's origin and as far as what is there reaches.
    pub fn frame(&self) -> ([f64; 3], f64) {
        match self.surface() {
            Some(s) => (s.origin, s.radius),
            None => ([0.0; 3], reach(&self.scene_bounds()).max(1e-9)),
        }
    }

    /// Whether there is anything to look at: a mesh, a porous structure,
    /// particles, an added geometry or a spray file.
    pub fn has_scene(&self) -> bool {
        let d = &self.display;
        self.mesh.is_some()
            || self.porous.is_some()
            || self.particles.is_some()
            || self.flat.is_some()
            || !d.added.is_empty()
            || d.parcel_data.is_some()
            || d.device_data.is_some()
    }

    /// The box clip planes and cutouts are placed in: the open mesh's,
    /// or without one that of everything there is; empty with nothing.
    pub fn scene_bounds(&self) -> Bounds {
        if let Some(m) = &self.mesh {
            return m.mesh.bounds();
        }
        [
            self.scene_box,
            self.porous_bounds(),
            self.particles.as_ref().and_then(|p| p.bounds()),
            self.flat.as_ref().map(|f| f.bounds()),
        ]
        .into_iter()
        .fold(None, joined)
        .unwrap_or_else(Bounds::empty)
    }

    /// What the renderer draws ([`Drawn`]): the surface, and during a
    /// clip drag the surface without the moving planes, the planes that
    /// cut it on the GPU and the thin layer drawn over it uncut. The
    /// planes are those the layer was built for, so the two fit while the
    /// layer follows a step behind the pointer; before the first layer,
    /// those of the display.
    pub fn drawn(&self) -> Option<Drawn<'_>> {
        let Some(m) = self.mesh.as_ref() else {
            return self.scene.as_ref().map(|surface| Drawn {
                surface,
                revision: self.surface_revision,
                planes: Vec::new(),
                kinds: Vec::new(),
                layer: None,
            });
        };
        let Some(p) = &self.preview else {
            return Some(Drawn {
                surface: &m.surface,
                revision: self.surface_revision,
                planes: Vec::new(),
                kinds: Vec::new(),
                layer: None,
            });
        };
        let base = p.base_display(&m.built_for, &self.display);
        let (surface, revision) = match &p.base {
            Some((d, s, r)) if same_display(d, &base) => (s.as_ref(), *r),
            _ => (&m.surface, self.surface_revision),
        };
        let o = surface.origin;
        let at = p.layer.as_ref().map_or(&self.display, |l| &l.0);
        let moving: Vec<_> = p
            .moving
            .iter()
            .filter_map(|&k| at.clips.get(k))
            .filter(|c| c.enabled)
            .collect();
        let planes = moving
            .iter()
            .map(|c| {
                let n = c.normal;
                let d: f64 = (0..3).map(|k| n[k] * (o[k] - c.origin[k])).sum();
                [n[0] as f32, n[1] as f32, n[2] as f32, d as f32]
            })
            .collect();
        let kinds = moving
            .iter()
            .map(|c| {
                let (geo, res) = c.targets.kinds();
                u8::from(geo) | u8::from(res) << 1
            })
            .collect();
        Some(Drawn {
            surface,
            revision,
            planes,
            kinds,
            layer: p.layer.as_ref().map(|(_, s, r)| (s.as_ref(), *r)),
        })
    }

    /// Frame the faces shown (or the whole mesh when everything is
    /// hidden).
    pub fn fit(&mut self) -> bool {
        let aspect = self.aspect();
        let shown = self.porous.as_ref().is_some_and(|p| p.shown);
        let porous = self.porous_bounds().filter(|_| shown);
        let surface = self.surface().and_then(|s| s.visible_bounds.or(s.bounds));
        // The particles beside or around the mesh are framed with it.
        let particles = self
            .particles
            .as_ref()
            .filter(|p| p.view().enabled)
            .and_then(|p| p.bounds());
        let mut all = joined(surface, particles);
        all = joined(all, self.flat.as_ref().map(|f| f.bounds()));
        // Without a mesh everything shown is framed; with one, a porous
        // structure only when there is nothing else.
        if self.mesh.is_none() || all.is_none() {
            all = joined(all, porous);
        }
        match all {
            Some(b) => {
                self.camera.fit(&b, aspect);
                true
            }
            None => false,
        }
    }

    /// Frame the shown faces of `item`; false when it has none.
    pub fn fit_item(&mut self, item: Item) -> bool {
        let aspect = self.aspect();
        match self.display.bounds(self.mesh_or_empty(), Some(item)) {
            Some(b) => {
                self.camera.fit(&b, aspect);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(p: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures")
            .join(p)
    }

    /// Invariant (the maintainer's ask of 2026-12-29): in the window
    /// (`Display::start_color`) a result opens coloured by the magnitude of
    /// its velocity, a chosen field stays when the next result has it, and
    /// a mesh without results opens in the start colouring; the surface
    /// built in advance is the one shown. Without a start colouring, as in
    /// scripts, opening changes nothing. Breaks when either is lost.
    #[test]
    fn a_result_opens_coloured_by_its_velocity() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        let result = fixture("vtkhdf/channel_fields.vtkhdf");
        s.open(&result).unwrap();
        assert_eq!(s.display.color_by, ColorBy::Solid, "a script");

        s.display.color_by = ColorBy::Patch;
        s.display.start_color = Some(ColorBy::Patch);
        s.open(&fixture("channel/foehncraft.vtu")).unwrap();
        assert_eq!(s.display.color_by, ColorBy::Patch, "no results");

        let mut l = load(&result).unwrap();
        l.prepare(&s.display, &s.tokens, &s.patch_memory);
        assert_eq!(
            l.prepared.as_ref().unwrap().display.color_by,
            ColorBy::Field
        );
        s.install(l);
        assert_eq!(s.display.color_by, ColorBy::Field);
        let v = s.field_values().unwrap();
        assert_eq!(v.choice.title(v.vector), "|velocity|");

        s.display.field.as_mut().unwrap().name = "pressure".into();
        s.redraw();
        s.open(&result).unwrap();
        assert_eq!(s.display.field.as_ref().unwrap().name, "pressure");

        s.open(&fixture("channel/foehncraft.vtu")).unwrap();
        assert_eq!(s.display.color_by, ColorBy::Patch, "back to the start");
    }

    /// Invariant: the channel matches the evidence KoflCraft wrote beside
    /// it (green badge), the box has none (amber), and a file whose bytes
    /// differ from the recorded SHA-256 fails (red), so a stale evidence
    /// file never shows green.
    #[test]
    fn validity_badge() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        let m = s.open(&fixture("channel/foehncraft.vtu")).unwrap();
        assert_eq!(m.validity, Validity::Valid);
        let (mesh, ev) = (m.mesh.clone(), m.evidence.clone());
        let stale = Validity::check(
            &[("foehncraft.vtu".into(), "00".into())],
            &mesh,
            mesh.cell_count(),
            ev.as_ref(),
            None,
        );
        assert!(matches!(stale, Validity::Failed(w) if w.len() == 1));
        let m = s.open(&fixture("box/foehncraft.vtu")).unwrap();
        assert_eq!(m.validity, Validity::NoEvidence);
    }

    /// Invariant (fields on large meshes): a change of the slices,
    /// iso-surfaces, arrows or streamlines alone builds only those again
    /// ([`Surface::rebuild_extras`]): the mesh's own faces keep their
    /// build key (a renderer keeps them uploaded) and the surface is the
    /// one a whole build of the display gives, bit for bit, pick boxes
    /// included. Anything else (a colour, a clip, the first slice, which
    /// makes the mesh an outline) builds the whole surface with a new
    /// key. Breaks when a rebuild leaves stale extras or counts behind,
    /// or when a change of the mesh's faces takes the short path. The
    /// other session tests do not look at the key.
    #[test]
    fn extras_alone_are_built_again_alone() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open(&fixture("vtkhdf/channel_fields.vtkhdf")).unwrap();
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        let c = b.center();
        let check = |s: &mut Session, short: bool, what: &str| {
            let key = s.mesh.as_ref().unwrap().surface.key.0;
            s.redraw();
            let m = s.mesh.as_ref().unwrap();
            let whole = Surface::build_with(&m.mesh, Some(&m.fields), &s.tokens, &s.display);
            assert_eq!(m.surface, whole, "{what}");
            assert_eq!(m.surface.tri_boxes, whole.tri_boxes, "{what}");
            assert_eq!(m.surface.key.0 == key, short, "{what}");
        };
        let p = crate::field::FieldChoice {
            name: "pressure".into(),
            component: Component::Magnitude,
        };
        s.display.color_by = ColorBy::Field;
        s.display.field = Some(p.clone());
        check(&mut s, false, "colour by a field");
        s.display.slices.push(crate::Slice::new(c, [1.0, 0.0, 0.0]));
        check(&mut s, false, "the first slice makes the mesh an outline");
        s.display.slices[0].origin[0] += 0.1 * (b.max[0] - b.min[0]);
        check(&mut s, true, "a slice moved");
        s.display.isos.push(crate::Iso {
            field: p.clone(),
            value: 0.0,
            enabled: true,
            color: crate::IsoColor::Field,
        });
        check(&mut s, true, "an iso-surface added");
        s.display.isos[0].value = 0.5;
        check(&mut s, true, "its value changed");
        s.display.arrows = Some(crate::Arrows::new("velocity"));
        check(&mut s, true, "arrows");
        s.display.selection = vec![Item::Slice(0)];
        check(&mut s, true, "the slice selected");
        let line = crate::Seed::Line {
            from: [b.min[0], c[1], c[2]],
            to: [b.min[0], b.max[1], c[2]],
        };
        s.display.streams.push(crate::Stream::new("velocity", line));
        check(&mut s, true, "streamlines");
        s.display.slices[0].count = 3;
        check(&mut s, true, "a series");
        check(&mut s, true, "nothing changed");
        let set = (*s.mesh.as_ref().unwrap().fields).clone();
        s.mesh.as_mut().unwrap().fields = Arc::new(set);
        check(&mut s, false, "the fields made again, the display the same");
        s.colors.solid = Some(crate::Rgb([200, 30, 30]));
        s.tokens = Tokens::builtin().unwrap().with_colors(&s.colors).unwrap();
        check(&mut s, false, "other colours, the display the same");
        s.display.selection = vec![Item::Cell(3)];
        check(&mut s, false, "a cell selected");
        s.display.clips.push(crate::Clip {
            targets: Default::default(),
            origin: c,
            normal: [0.0, 0.0, 1.0],
            mode: crate::ClipMode::Flat,
            enabled: true,
        });
        check(&mut s, false, "a clip");
        s.display.slices[0].origin[1] += 0.01;
        check(&mut s, true, "a slice moved under the clip");
        s.display.mesh_look = crate::MeshLook::Faces;
        check(&mut s, false, "the mesh's faces asked for");
        s.display.isos.clear();
        s.display.arrows = None;
        s.display.slices.clear();
        s.display.streams.clear();
        check(&mut s, false, "nothing extra left");
    }

    /// Invariant: with `defer_clips`, moving a slice leaves the surface as
    /// it was and starts a slice preview: the planes to draw from the
    /// field's grid, and the moving slice's triangles and outline to leave
    /// out; polling ends it with exactly the surface a whole build gives
    /// (the mesh's faces kept), and so does `settle`; any other change
    /// ends it at once. Breaks when the preview hides the wrong
    /// triangles, ends with a slice built for an older position, or
    /// outlives a change that is not a move.
    #[test]
    fn slice_moves_are_previewed_then_built_exactly() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open(&fixture("vtkhdf/channel_fields.vtkhdf")).unwrap();
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        let c = b.center();
        let dx = b.max[0] - b.min[0];
        s.display.color_by = ColorBy::Field;
        s.display.field = Some(crate::field::FieldChoice {
            name: "pressure".into(),
            component: Component::Magnitude,
        });
        s.display.slices.push(crate::Slice::new(c, [1.0, 0.0, 0.0]));
        s.redraw();
        let whole = |s: &Session| {
            let m = s.mesh.as_ref().unwrap();
            Surface::build_with(&m.mesh, Some(&m.fields), &s.tokens, &s.display)
        };
        let surface = |s: &Session| s.mesh.as_ref().unwrap().surface.clone();
        let key = surface(&s).key.0;
        s.defer_clips = true;
        s.preview_grids_wait = true;
        let before = surface(&s);
        let part = before.slice_parts[0].clone();
        assert!(!part.faces.is_empty() && !part.edges.is_empty());
        s.display.slices[0].origin[0] += 0.2 * dx;
        s.redraw();
        assert!(s.extras_preview.is_some());
        assert_eq!(surface(&s), before);
        let d = s.slice_drawn().unwrap();
        assert_eq!(d.polygons.len(), 1);
        assert!(d.polygons[0].0.len() >= 4);
        assert_eq!(d.hide_faces, vec![part.faces.clone()]);
        assert_eq!(d.hide_edges, vec![part.edges.clone()]);
        let g = d.grid.expect("a field's grid");
        let shown = g
            .texels
            .iter()
            .filter(|t| t[0] != crate::slice_preview::OUTSIDE)
            .count();
        assert!(shown * 2 > g.texels.len(), "{shown} of {}", g.texels.len());
        assert_eq!(
            g.texels.len(),
            g.dims.iter().map(|&n| n as usize).product::<usize>()
        );
        // Polling ends it with the exact slice, the mesh's faces kept.
        let start = Instant::now();
        while s.poll_surface() {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "the preview never ended"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(s.extras_preview.is_none());
        assert_eq!(surface(&s), whole(&s));
        assert_eq!(surface(&s).tri_boxes, whole(&s).tri_boxes);
        assert_eq!(surface(&s).key.0, key);
        assert_eq!(s.mesh.as_ref().unwrap().built_for, s.display);
        // settle ends it at once, with the same slice.
        s.display.slices[0].normal = [1.0, 0.2, 0.0];
        s.redraw();
        assert!(s.extras_preview.is_some());
        s.settle();
        assert!(s.extras_preview.is_none());
        assert_eq!(surface(&s), whole(&s));
        // Another change ends it and builds at once.
        s.display.slices[0].origin[0] -= 0.1 * dx;
        s.redraw();
        assert!(s.extras_preview.is_some());
        s.display.arrows = Some(crate::Arrows::new("velocity"));
        s.redraw();
        assert!(s.extras_preview.is_none());
        assert_eq!(surface(&s), whole(&s));
        // Without colour by a field, the planes take the slice's colour.
        s.display.color_by = ColorBy::Patch;
        s.redraw();
        s.display.slices[0].origin[0] += 0.05 * dx;
        s.redraw();
        let d = s.slice_drawn().unwrap();
        assert!(d.grid.is_none());
        s.settle();
        assert_eq!(surface(&s), whole(&s));
    }

    /// Invariant: with `defer_clips`, a new value of an iso-surface (or
    /// a new iso-surface) leaves the surface as it was and starts a
    /// preview: the iso field's grid, relative to the value, to ray cast, and the old
    /// surface's triangles to leave out; polling ends it with exactly the
    /// surface a whole build gives. Two iso-surfaces changed at once, or
    /// a change of anything else, build at once. Breaks when the texels are
    /// not relative to the value, the wrong triangles are hidden, or the
    /// preview outlives the change.
    #[test]
    fn iso_values_are_previewed_then_built_exactly() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open(&fixture("vtkhdf/channel_fields.vtkhdf")).unwrap();
        let p = crate::field::FieldChoice {
            name: "pressure".into(),
            component: Component::Magnitude,
        };
        s.display.color_by = ColorBy::Field;
        s.display.field = Some(p.clone());
        s.redraw();
        let (lo, hi) = s.display.field_values().unwrap().range.unwrap();
        let at = |f: f64| lo + f * (hi - lo);
        s.display.isos.push(crate::Iso {
            field: p.clone(),
            value: at(0.5),
            enabled: true,
            color: crate::IsoColor::Solid,
        });
        s.redraw();
        let whole = |s: &Session| {
            let m = s.mesh.as_ref().unwrap();
            Surface::build_with(&m.mesh, Some(&m.fields), &s.tokens, &s.display)
        };
        let surface = |s: &Session| s.mesh.as_ref().unwrap().surface.clone();
        let before = surface(&s);
        let part = before.iso_parts[0].clone();
        assert!(!part.faces.is_empty());
        s.defer_clips = true;
        s.preview_grids_wait = true;
        s.display.isos[0].value = at(0.3);
        s.redraw();
        assert!(s.extras_preview.is_some());
        assert_eq!(surface(&s), before);
        assert!(s.slice_drawn().is_none());
        let d = s.iso_drawn().unwrap();
        assert_eq!(d.hide_faces, vec![part.faces.clone()]);
        assert!(d.field.is_none());
        let g = &d.grid;
        assert!(g.min < at(0.3) && at(0.3) < g.max);
        let t = &d.texels.texels;
        assert_eq!(
            t.len(),
            g.dims.iter().map(|&n| n as usize).product::<usize>()
        );
        // Inside texels on both sides of the value (f16 sign bit).
        let inside = |neg: bool| {
            t.iter()
                .any(|t| t[1] != 0 && (t[0] & 0x8000 != 0) == neg && t[0] & 0x7fff != 0)
        };
        assert!(inside(true) && inside(false));
        let start = Instant::now();
        while s.poll_surface() {
            assert!(start.elapsed() < Duration::from_secs(60), "never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(s.extras_preview.is_none());
        assert_eq!(surface(&s), whole(&s));
        // A new iso-surface, coloured by the field shown: previewed too.
        s.display.isos.push(crate::Iso {
            field: p.clone(),
            value: at(0.7),
            enabled: true,
            color: crate::IsoColor::Field,
        });
        s.redraw();
        let d = s.iso_drawn().unwrap();
        assert!(d.hide_faces.is_empty() && d.field.is_some());
        s.settle();
        assert_eq!(surface(&s), whole(&s));
        // Two at once: built at once.
        s.display.isos[0].value = at(0.4);
        s.display.isos[1].value = at(0.6);
        s.redraw();
        assert!(s.extras_preview.is_none());
        assert_eq!(surface(&s), whole(&s));
    }

    /// Invariant: in the window (`defer_clips`, not
    /// `preview_grids_wait`) the preview grids are built on threads of
    /// their own: a redraw with an iso-surface starts the build of its
    /// grid at once, so a value change after it is done draws from it
    /// with no wait; a change before the grid is built shows nothing new
    /// (the old faces stay) until polling brings the grid in. Breaks when
    /// a grid is built on the window's thread, never comes in, or is
    /// built again for the same values.
    #[test]
    fn preview_grids_are_built_on_threads() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open(&fixture("vtkhdf/channel_fields.vtkhdf")).unwrap();
        let p = crate::field::FieldChoice {
            name: "pressure".into(),
            component: Component::Magnitude,
        };
        s.display.color_by = ColorBy::Field;
        s.display.field = Some(p.clone());
        s.redraw();
        let (lo, hi) = s.display.field_values().unwrap().range.unwrap();
        let at = |f: f64| lo + f * (hi - lo);
        s.defer_clips = true;
        s.display.isos.push(crate::Iso {
            field: p.clone(),
            value: at(0.5),
            enabled: true,
            color: crate::IsoColor::Solid,
        });
        s.redraw();
        // The new iso-surface itself is previewed: its grid was started.
        let slot = s.iso_grid.clone().expect("the iso grid's build started");
        let start = Instant::now();
        while slot.done.lock().unwrap().is_none() {
            assert!(start.elapsed() < Duration::from_secs(60), "never built");
            std::thread::sleep(Duration::from_millis(2));
        }
        s.settle();
        s.display.isos[0].value = at(0.3);
        s.redraw();
        let d = s.iso_drawn().expect("drawn at once from the built grid");
        assert!(Arc::ptr_eq(
            &d.grid,
            slot.done.lock().unwrap().as_ref().unwrap()
        ));
        s.settle();
        // The grid gone (as for new values): the change waits for it.
        s.iso_grid = None;
        s.display.isos[0].value = at(0.4);
        s.redraw();
        let start = Instant::now();
        while s.iso_drawn().is_none() {
            assert!(s.extras_preview.is_some(), "ended before the grid came");
            assert!(start.elapsed() < Duration::from_secs(60), "never came");
            s.preview_grids();
            std::thread::sleep(Duration::from_millis(2));
        }
        let again = s.iso_grid.clone().unwrap();
        s.display.isos[0].value = at(0.45);
        s.redraw();
        assert!(Arc::ptr_eq(&again.done, &s.iso_grid.as_ref().unwrap().done));
        s.settle();
    }

    /// Invariant: with `defer_clips`, moving a clip plane leaves the
    /// surface as it was and starts a preview that the renderer cuts on
    /// the GPU; polling ends it with exactly the surface a direct build
    /// gives, and so does `settle`; any change other than a plane move
    /// builds at once and ends the preview. A preview that never ends, or
    /// ends with a surface built for an older position, would leave the
    /// window showing a cut the plane has left.
    #[test]
    fn clip_moves_are_previewed_then_cut_exactly() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open(&fixture("channel/foehncraft.vtu")).unwrap();
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        let at = |f: f64| Clip {
            targets: Default::default(),
            origin: [b.min[0] + f * (b.max[0] - b.min[0]), 0.0, 0.0],
            normal: [1.0, 0.0, 0.0],
            mode: crate::ClipMode::Crinkle,
            enabled: true,
        };
        let exact = |s: &Session| {
            let m = s.mesh.as_ref().unwrap();
            Surface::build_with(&m.mesh, Some(&m.fields), &s.tokens, &s.display)
        };
        s.defer_clips = true;
        s.preview_grids_wait = true;
        // A new plane is not a move: it is cut at once.
        s.display.clips = vec![at(0.8)];
        s.redraw();
        assert!(s.preview.is_none());
        let before = s.mesh.as_ref().unwrap().surface.clone();
        assert_eq!(before, exact(&s));
        // A move previews: the surface stays, the renderer gets the plane.
        s.display.clips = vec![at(0.4)];
        s.redraw();
        assert!(s.preview.is_some());
        assert_eq!(s.mesh.as_ref().unwrap().surface, before);
        let planes = s.drawn().unwrap().planes;
        assert_eq!(planes.len(), 1);
        assert_eq!(planes[0][..3], [1.0, 0.0, 0.0]);
        // Polling ends it with the exact cut.
        let start = Instant::now();
        while s.poll_surface() {
            assert!(
                start.elapsed() < Duration::from_secs(60),
                "the preview never ended"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(s.mesh.as_ref().unwrap().surface, exact(&s));
        assert_eq!(s.mesh.as_ref().unwrap().built_for, s.display);
        assert!(s.drawn().unwrap().planes.is_empty());
        // settle ends it at once, with the same cut.
        s.display.clips = vec![at(0.6)];
        s.redraw();
        s.poll_surface();
        s.display.clips = vec![at(0.3)];
        s.redraw();
        s.settle();
        assert!(s.preview.is_none());
        assert_eq!(s.mesh.as_ref().unwrap().surface, exact(&s));
        // Anything but a move builds at once and ends the preview.
        s.display.clips = vec![at(0.5)];
        s.redraw();
        assert!(s.preview.is_some());
        s.display.hidden.insert(Item::Zone(0));
        s.redraw();
        assert!(s.preview.is_none());
        assert_eq!(s.mesh.as_ref().unwrap().surface, exact(&s));
        // Colouring by quality keeps its values across moves (shared, not
        // copied), so a move still previews.
        s.display.color_by = ColorBy::Quality;
        s.redraw();
        assert!(s.preview.is_none());
        s.display.clips = vec![at(0.45)];
        s.redraw();
        assert!(s.preview.is_some());
        s.settle();
        assert_eq!(s.mesh.as_ref().unwrap().surface, exact(&s));
        // Without defer_clips (the command line, agents) a move cuts at once.
        s.defer_clips = false;
        s.display.clips = vec![at(0.2)];
        s.redraw();
        assert!(s.preview.is_none());
        assert_eq!(s.mesh.as_ref().unwrap().surface, exact(&s));
    }

    /// Invariant (the maintainer's cards of 2026-11-25, live cut in a thin
    /// layer, a slow step lags and stays exact): during a clip drag the
    /// window draws the thin layer of the latest display it was built
    /// for, the very one `Surface::clip_layer` gives, with the preview
    /// planes at that layer's place (so the two fit); a surface without
    /// the plane built ahead of the drag (`warm_clip`) is the drag's base
    /// at once, and the drag's base is kept for the next drag of the same
    /// plane. Breaks when the layer is not drawn, is drawn for another
    /// place than the planes, or the warm base is built again.
    #[test]
    fn clip_drag_draws_the_thin_layer() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open(&fixture("channel/foehncraft.vtu")).unwrap();
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        let at = |f: f64| Clip {
            targets: Default::default(),
            origin: [b.min[0] + f * (b.max[0] - b.min[0]), 0.0, 0.0],
            normal: [1.0, 0.0, 0.0],
            mode: crate::ClipMode::Crinkle,
            enabled: true,
        };
        s.defer_clips = true;
        s.display.clips = vec![at(0.6)];
        s.redraw();
        // Built ahead: the base of the drag without a build of its own.
        s.warm_clip(0);
        let warm = s.clip_base.clone().unwrap().job.unwrap();
        while !warm.ready() {
            std::thread::sleep(Duration::from_millis(2));
        }
        s.display.clips = vec![at(0.4)];
        s.redraw();
        s.poll_surface();
        let p = s.preview.as_ref().unwrap();
        let job = p
            .base_job
            .as_ref()
            .expect("the warm build is the drag's base");
        assert!(Arc::ptr_eq(&job.done, &warm.done));
        s.poll_surface();
        assert!(s.preview.as_ref().unwrap().base.is_some());
        // The layer comes in for the display it was asked for.
        let start = Instant::now();
        while s.preview.as_ref().is_some_and(|p| p.layer.is_none()) {
            assert!(start.elapsed() < Duration::from_secs(60));
            s.poll_surface();
            std::thread::sleep(Duration::from_millis(2));
        }
        if let Some(p) = &s.preview {
            let (d, layer, r) = p.layer.clone().unwrap();
            let m = s.mesh.as_ref().unwrap();
            let want = Surface::clip_layer(&m.mesh, &m.fields, &s.tokens, &d, &[0]);
            assert_eq!(*layer, want);
            assert!(layer.triangles() > 0);
            let drawn = s.drawn().unwrap();
            assert_eq!(drawn.layer.map(|l| l.1), Some(r));
            let c = d.clips[0];
            let o = drawn.surface.origin;
            let off: f64 = (0..3).map(|k| c.normal[k] * (o[k] - c.origin[k])).sum();
            assert_eq!(drawn.planes, vec![[1.0, 0.0, 0.0, off as f32]]);
        }
        // Once exact, the base stays for the next drag of the plane.
        while s.poll_surface() {
            assert!(start.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(s.clip_base.as_ref().is_some_and(|b| b.surface.is_some()));
        s.display.clips = vec![at(0.3)];
        s.redraw();
        s.poll_surface();
        let p = s.preview.as_ref().unwrap();
        assert!(p.base.is_some() && p.base_job.is_none(), "kept base reused");
        s.settle();
        let m = s.mesh.as_ref().unwrap();
        assert_eq!(
            m.surface,
            Surface::build_with(&m.mesh, Some(&m.fields), &s.tokens, &s.display)
        );
    }

    /// Invariant: with `hash_after_open` a mesh opens before its files are
    /// hashed: the badge is checking and the digest empty, and once the
    /// digest is taken it is the one a direct open gives, with the same
    /// badge. Counts the evidence contradicts fail at once, without the
    /// hash; another open or a close drops the old hashing, so its digest
    /// never lands on the next mesh. A digest put on the wrong mesh would
    /// show green for a file never checked; the window test only checks
    /// that the badge ends up set.
    /// Invariant: with `remember_checked`, a mesh file hashed once is
    /// not hashed again while it is unchanged, whether the open hashes it
    /// at once (the command line) or afterwards (the window), and the
    /// digest it remembered is still checked against the evidence; a
    /// changed file, or a session that does not remember, hashes again;
    /// the files of a polyMesh folder are remembered one by one. Breaks
    /// when an open skips the list (the iMac waits 17 s again for a 4 M
    /// cell mesh) or trusts it for a changed file. `checked`'s own tests
    /// see the list without a session.
    #[test]
    fn remembers_checked_files() {
        use crate::checked::{Stamp, lookup, remember};
        // The channel's evidence is format 1.0: its files are checked
        // with SHA-256.
        const SHA: FileHash = FileHash::Sha256;
        const FAKE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let dir = std::env::temp_dir().join(format!("murmel-remember-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Files written a while ago (`checked::SETTLED`).
        let age = |f: &Path| {
            let t = SystemTime::now() - Duration::from_secs(3600);
            let file = std::fs::File::options().write(true).open(f).unwrap();
            file.set_modified(t).unwrap();
        };
        for f in ["foehncraft.vtu", "mesh-evidence.json"] {
            std::fs::copy(fixture("channel").join(f), dir.join(f)).unwrap();
            age(&dir.join(f));
        }
        let mesh = dir.join("foehncraft.vtu");
        let list = dir.join("settings");
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = Some(list.clone());
        s.remember_checked = true;

        let real = s.open(&mesh).unwrap().digest.clone();
        assert_eq!(real, file_digest(SHA, &mesh));
        assert_eq!(lookup(&list, &mesh, SHA), Some(real.clone()));
        // A remembered digest is taken as it is, and checked: one the
        // evidence does not list fails.
        remember(&list, &mesh, &Stamp::of(&mesh).unwrap(), SHA, FAKE);
        let m = s.open(&mesh).unwrap();
        assert_eq!(m.digest, FAKE);
        assert!(matches!(m.validity, Validity::Failed(_)));
        // The same after the open, as the window hashes.
        s.hash_after_open = true;
        s.open(&mesh).unwrap();
        s.wait_digest();
        assert_eq!(s.mesh.as_ref().unwrap().digest, FAKE);

        // Changed: hashed again, and remembered anew.
        let mut text = std::fs::read(&mesh).unwrap();
        text.extend_from_slice(b"\n");
        std::fs::write(&mesh, &text).unwrap();
        age(&mesh);
        s.open(&mesh).unwrap();
        s.wait_digest();
        let changed = file_digest(SHA, &mesh);
        assert_ne!(changed, real);
        assert_eq!(s.mesh.as_ref().unwrap().digest, changed);
        assert_eq!(lookup(&list, &mesh, SHA), Some(changed.clone()));

        // A session that does not remember hashes every time.
        remember(&list, &mesh, &Stamp::of(&mesh).unwrap(), SHA, FAKE);
        s.remember_checked = false;
        s.hash_after_open = false;
        assert_eq!(s.open(&mesh).unwrap().digest, changed);

        // The files of a polyMesh folder, hashed after the open.
        s.remember_checked = true;
        s.hash_after_open = true;
        let case = fixture("openfoam/box");
        s.open(&case).unwrap();
        s.wait_digest();
        let m = s.mesh.as_ref().unwrap();
        assert!(m.mesh.files.len() > 1);
        for f in &m.mesh.files {
            assert_eq!(
                lookup(&list, f, SHA),
                Some(file_digest(SHA, f)),
                "{}",
                f.display()
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Invariant: a mesh with KoflCraft's evidence 1.1 is checked with
    /// BLAKE3 (green, on open and after it), its reader's digest is
    /// remembered as BLAKE3, and the same digests under evidence 1.0
    /// (SHA-256) fail. Breaks when the evidence's `file_hash` is ignored,
    /// in either direction: every new bundle red, or old evidence
    /// compared with BLAKE3. The fixtures' evidence is 1.0 only.
    #[test]
    fn blake3_evidence() {
        let dir = std::env::temp_dir().join(format!("murmel-b3-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mesh = dir.join("foehncraft.vtu");
        std::fs::copy(fixture("channel/foehncraft.vtu"), &mesh).unwrap();
        let t = SystemTime::now() - Duration::from_secs(3600);
        let f = std::fs::File::options().write(true).open(&mesh).unwrap();
        f.set_modified(t).unwrap();
        let b3 = file_digest(FileHash::Blake3, &mesh);
        let text = std::fs::read_to_string(fixture("channel/mesh-evidence.json")).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
        v["format_version"] = "1.1".into();
        v["file_hash"] = "blake3".into();
        for f in v["files"].as_array_mut().unwrap() {
            if f[0] == "foehncraft.vtu" {
                f[1] = b3.clone().into();
            }
        }
        let evidence = dir.join("mesh-evidence.json");
        std::fs::write(&evidence, v.to_string()).unwrap();

        let list = dir.join("settings");
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = Some(list.clone());
        s.remember_checked = true;
        let m = s.open(&mesh).unwrap();
        assert_eq!(m.hash, FileHash::Blake3);
        assert_eq!(m.digest, b3);
        assert_eq!(m.validity, Validity::Valid, "{:?}", m.validity);
        assert_eq!(
            crate::checked::lookup(&list, &mesh, FileHash::Blake3),
            Some(b3.clone())
        );
        s.hash_after_open = true;
        s.remember_checked = false;
        s.open(&mesh).unwrap();
        s.wait_digest();
        let m = s.mesh.as_ref().unwrap();
        assert_eq!(
            (m.digest.as_str(), &m.validity),
            (b3.as_str(), &Validity::Valid)
        );
        assert_eq!(
            s.digest_as(FileHash::Sha256),
            file_digest(FileHash::Sha256, &mesh)
        );

        // The same digests named SHA-256 (evidence 1.0) do not match.
        v.as_object_mut().unwrap().remove("file_hash");
        std::fs::write(&evidence, v.to_string()).unwrap();
        s.hash_after_open = false;
        let m = s.open(&mesh).unwrap();
        assert_eq!(m.hash, FileHash::Sha256);
        assert!(matches!(m.validity, Validity::Failed(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hash_after_open() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        let channel = fixture("channel/foehncraft.vtu");
        let direct = s.open(&channel).unwrap().clone();
        assert!(s.hashing.is_none());
        s.hash_after_open = true;
        let m = s.open(&channel).unwrap();
        assert_eq!(m.validity, Validity::Checking);
        assert!(m.digest.is_empty());
        assert!(m.files.iter().all(|(_, d)| d.is_empty()));
        assert!(s.hashing.is_some());
        s.wait_digest();
        let m = s.mesh.as_ref().unwrap();
        assert_eq!(m.digest, direct.digest);
        assert_eq!(m.files, direct.files);
        assert_eq!(m.validity, Validity::Valid);
        assert!(s.hashing.is_none());
        assert!(!s.poll_digest(), "nothing left to put in place");

        // Polled until done, as the window does.
        s.open(&channel).unwrap();
        while !s.poll_digest() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(s.mesh.as_ref().unwrap().validity, Validity::Valid);

        // A count the evidence contradicts fails before the hash.
        let mut wrong = direct.evidence.clone().unwrap();
        wrong.cells = Some(1);
        let cells = direct.mesh.cell_count();
        let early = Validity::before_hash(&direct.mesh, cells, Some(&wrong), None);
        assert!(matches!(early, Validity::Failed(w) if w.len() == 1));
        assert_eq!(
            Validity::before_hash(&direct.mesh, cells, None, None),
            Validity::NoEvidence
        );

        // The hashing of the channel ends with the next open.
        s.open(&channel).unwrap();
        let first = s.hashing.clone().unwrap();
        let m = s.open(&fixture("box/foehncraft.vtu")).unwrap();
        assert_eq!(m.validity, Validity::NoEvidence);
        assert!(first.stop.load(Ordering::Relaxed));
        s.wait_digest();
        let m = s.mesh.as_ref().unwrap();
        assert_eq!(m.hash, FileHash::Blake3);
        assert_eq!(
            m.digest,
            file_digest(FileHash::Blake3, &fixture("box/foehncraft.vtu"))
        );
        s.open(&channel).unwrap();
        let h = s.hashing.clone().unwrap();
        s.close();
        assert!(h.stop.load(Ordering::Relaxed) && s.hashing.is_none());
    }

    /// Invariant: KoflCraft's OpenFOAM export is checked file by file
    /// against the evidence in its polyMesh folder (green), one changed
    /// file turns it red, and a polyMesh without evidence is amber. A
    /// check of only one file, or of the folder path, would show green on
    /// an edited `owner`.
    #[test]
    fn validity_of_a_polymesh() {
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        let m = s.open(&fixture("openfoam/box")).unwrap();
        assert_eq!(m.validity, Validity::Valid, "{:?}", m.validity);
        assert_eq!(m.files.len(), 6);
        assert_eq!(m.digest.len(), 64);
        let (mesh, ev) = (m.mesh.clone(), m.evidence.clone());
        let mut files = m.files.clone();
        files[2].1 = "00".into();
        let stale = Validity::check(&files, &mesh, mesh.cell_count(), ev.as_ref(), None);
        assert!(
            matches!(stale, Validity::Failed(w) if w == ["owner differs from the file the evidence describes"])
        );
        let m = s.open(&fixture("openfoam/channel_ascii")).unwrap();
        assert_eq!(m.validity, Validity::NoEvidence);
    }

    /// Invariant: a mesh loaded in advance opens with the surface built
    /// for it while the display and tokens are unchanged; a changed display
    /// builds the surface again, and a file changed since it was read, a
    /// removed evidence file, another path or another fit (whole, or
    /// within the memory budget) reads the mesh again. A
    /// reused stale surface would show the old colouring, or a mesh no
    /// longer on disk under a green badge; the window test only checks
    /// that a large mesh opens at all.
    #[test]
    fn preloaded_mesh() {
        let dir = std::env::temp_dir().join(format!("murmel-preload-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["foehncraft.vtu", "mesh-evidence.json"] {
            std::fs::copy(fixture("channel").join(f), dir.join(f)).unwrap();
        }
        let path = dir.join("foehncraft.vtu");
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        let direct = s.open(&path).unwrap().clone();
        // Marked, to tell the loaded mesh and its surface from a new read.
        let marked = |s: &Session| {
            let mut l =
                load_checked(&path, true, None, s.budget_fit(), Resolution::default()).unwrap();
            l.prepare(&s.display, &s.tokens, &s.patch_memory);
            if let Some(p) = &mut l.prepared {
                p.surface.cells = 7;
            }
            l.mesh.metadata.insert("preloaded".into(), "yes".into());
            l
        };
        let preloaded = |m: &OpenMesh| m.mesh.metadata.contains_key("preloaded");

        // Read for another fit (whole whatever it needs), it is read again.
        s.preloaded = Some(marked(&s));
        let m = s.open_as(&path, Fit::Whole).unwrap();
        assert!(!preloaded(m));

        s.preloaded = Some(marked(&s));
        let m = s.open(&path).unwrap();
        assert!(preloaded(m));
        assert_eq!(m.surface.cells, 7);
        assert_eq!(m.digest, direct.digest);
        assert_eq!(m.validity, Validity::Valid);
        assert!(s.preloaded.is_none());

        let l = marked(&s);
        s.display.color_by = ColorBy::Quality;
        s.preloaded = Some(l);
        let m = s.open(&path).unwrap();
        assert!(preloaded(m));
        assert_eq!(m.surface.cells, direct.surface.cells);
        assert!(s.display.quality.is_some());
        s.display.color_by = ColorBy::Solid;

        let l = marked(&s);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000))
            .unwrap();
        assert!(!l.is_fresh());
        s.preloaded = Some(l);
        let m = s.open(&path).unwrap();
        assert!(!preloaded(m));
        assert_eq!(m.surface.cells, direct.surface.cells);

        let l = marked(&s);
        assert!(l.is_fresh());
        std::fs::remove_file(dir.join("mesh-evidence.json")).unwrap();
        assert!(!l.is_fresh());

        s.preloaded = Some(marked(&s));
        let m = s.open(&fixture("box/foehncraft.vtu")).unwrap();
        assert!(!preloaded(m));
        assert!(s.preloaded.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: the next step of a series read ahead
    /// ([`Session::step_ahead`]) is what `open_step` shows, its read and
    /// its surface taken as they are while the display is unchanged; a
    /// display changed since builds the surface again from the step read
    /// ahead; another path reads the file; a memory budget too small for
    /// two steps reads nothing ahead. Breaks if playing read every step
    /// twice, or showed a surface built for a display no longer shown.
    #[test]
    fn step_read_ahead() {
        let dir = std::env::temp_dir().join(format!("murmel-ahead-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let steps: Vec<PathBuf> = (1..=3)
            .map(|k| {
                let p = dir.join(format!("step{k}.vtu"));
                std::fs::copy(fixture("channel/foehncraft.vtu"), &p).unwrap();
                p
            })
            .collect();
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        let cells = s.open(&steps[0]).unwrap().surface.cells;
        let ahead = |s: &Session, p: &Path| {
            let mut l = s.step_ahead(p).unwrap().load().unwrap();
            if let Some(p) = &mut l.prepared {
                p.surface.cells = 7;
            }
            l.mesh.metadata.insert("ahead".into(), "yes".into());
            l
        };
        let marked = |s: &Session| s.mesh.as_ref().unwrap().mesh.metadata.contains_key("ahead");
        s.preloaded = Some(ahead(&s, &steps[1]));
        s.open_step(&steps[1]).unwrap();
        assert!(marked(&s));
        assert_eq!(s.mesh.as_ref().unwrap().surface.cells, 7, "built ahead");
        assert!(s.preloaded.is_none());
        // The display changed after the step was read ahead.
        let l = ahead(&s, &steps[2]);
        s.display.color_by = ColorBy::Quality;
        s.preloaded = Some(l);
        s.open_step(&steps[2]).unwrap();
        assert!(marked(&s), "the read is used");
        assert_eq!(s.mesh.as_ref().unwrap().surface.cells, cells, "built again");
        // Another path: read from the file.
        s.preloaded = Some(ahead(&s, &steps[1]));
        s.open_step(&steps[0]).unwrap();
        assert!(!marked(&s));
        s.memory_budget = Some(1e-6);
        assert!(s.step_ahead(&steps[1]).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: a blocked VTKHDF file whose whole read needs more than
    /// the memory budget opens as an overview (the boundary with the
    /// cell fields on it, the cells counted from the file, and the badge
    /// checking those against the evidence, each cell field coloured
    /// over the volume's range, the Properties counting the file's cells
    /// and blocks); within the budget, or asked
    /// whole, it opens whole; a file without a block index opens whole
    /// whatever the budget and fails as an overview (BLOCK004). Breaks
    /// when the budget is ignored, the badge counts the overview's own
    /// none of the cells (a red badge on a good mesh), the colour range
    /// is the boundary's alone, or a plain file
    /// is taken for blocked. The mesh tests read overviews but never
    /// decide when one is read.
    #[test]
    fn a_mesh_beyond_the_budget_opens_as_an_overview() {
        let dir = std::env::temp_dir().join(format!("murmel-overview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let plain = fixture("vtkhdf/channel_fields.vtkhdf");
        let (whole, results) = murmel_mesh::read_results(&plain).unwrap();
        let path = dir.join("blocked.vtkhdf");
        murmel_mesh::blocks::write_blocked(&path, &whole, &results, 100).unwrap();
        std::fs::copy(
            fixture("channel/mesh-evidence.json"),
            dir.join("mesh-evidence.json"),
        )
        .unwrap();
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.hash_after_open = true;

        // A budget of a byte: the blocked file opens as an overview.
        s.memory_budget = Some(1e-9);
        assert_eq!(s.budget_fit(), Fit::Within(1));
        let m = s.open(&path).unwrap();
        let ov = m.overview.clone().unwrap();
        assert_eq!(m.mesh.cell_count(), 0);
        assert_eq!(m.cells(), whole.cell_count());
        assert_eq!(ov.cells, whole.cell_count() as u64);
        assert_eq!(m.mesh.boundary.len(), whole.boundary.len());
        assert_eq!(m.validity, Validity::Checking);
        for f in results
            .fields
            .iter()
            .filter(|f| f.location == murmel_mesh::Location::Cell)
        {
            let g = m.fields.results.get(&f.name).unwrap();
            assert_eq!(g.location, murmel_mesh::Location::Boundary, "{}", f.name);
            // Its colour range is the volume's, from the block ranges.
            let choice = crate::field::FieldChoice {
                name: f.name.clone(),
                component: Component::Magnitude,
            };
            let (lo, hi) = m.fields.values(&m.mesh, &choice).unwrap().range.unwrap();
            let (wlo, whi) = FieldSet::new(results.clone())
                .values(&whole, &choice)
                .unwrap()
                .range
                .unwrap();
            let near = |a: f64, b: f64| (a - b).abs() <= 1e-12 * (1.0 + b.abs());
            assert!(
                near(lo, wlo) && near(hi, whi),
                "{}: {lo} {hi} {wlo} {whi}",
                f.name
            );
            assert!(m.fields.volume_range(&f.name).is_some());
        }
        assert!(m.surface.bounds.is_some());
        // Properties count the file's cells, in its blocks.
        let m = s.mesh.as_ref().unwrap();
        let rows = crate::inspect::rows(m, &s.display, crate::display::Item::Mesh);
        let value = |k: &str| rows.iter().find(|r| r.key == k).map(|r| r.value.clone());
        assert_eq!(value("cells"), Some(serde_json::json!(whole.cell_count())));
        assert_eq!(value("blocks"), Some(serde_json::json!(ov.blocks.len())));

        // Asked whole, or within the budget, it reads the cells.
        let m = s.open_as(&path, s.fit_for(OpenMode::Whole)).unwrap();
        assert!(m.overview.is_none());
        assert_eq!(m.mesh.cell_count(), whole.cell_count());
        s.memory_budget = None;
        let m = s.open(&path).unwrap();
        assert!(m.overview.is_none());

        // A file without a block index opens whole, and never as an
        // overview.
        s.memory_budget = Some(1e-9);
        let m = s.open(&plain).unwrap();
        assert!(m.overview.is_none());
        assert_eq!(m.mesh.cell_count(), whole.cell_count());
        let e = s
            .open_as(&plain, s.fit_for(OpenMode::Overview))
            .unwrap_err();
        assert_eq!(e.code, "BLOCK004");
        let m = s.open_as(&path, s.fit_for(OpenMode::Overview)).unwrap();
        assert!(m.overview.is_some());
        s.close();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A blocked copy of the channel (776 cells in blocks of 100) in a
    /// folder of its own, with its evidence, the whole read of it, and a
    /// session open on it as an overview.
    fn overview_session(name: &str) -> (PathBuf, PathBuf, Mesh, Session) {
        let dir = std::env::temp_dir().join(format!("murmel-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (mesh, results) =
            murmel_mesh::read_results(&fixture("vtkhdf/channel_fields.vtkhdf")).unwrap();
        let path = dir.join("blocked.vtkhdf");
        murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
        std::fs::copy(
            fixture("channel/mesh-evidence.json"),
            dir.join("mesh-evidence.json"),
        )
        .unwrap();
        let (whole, _) = murmel_mesh::read_results(&path).unwrap();
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open_as(&path, Fit::Overview).unwrap();
        (dir, path, whole, s)
    }

    /// A small box near a corner of the channel (x 0.2 to 0.6, y 0.05 to
    /// 0.3, z 0.05 to 0.15 of 4 by 2 by 1), which touches two of its
    /// eight blocks.
    fn corner_box(m: &Mesh) -> crate::Region {
        let b = m.bounds();
        let e: [f64; 3] = std::array::from_fn(|k| b.max[k] - b.min[k]);
        let at = [0.1, 0.0875, 0.1];
        let size = [0.1, 0.125, 0.1];
        crate::Region::new(crate::Shape::Box {
            center: std::array::from_fn(|k| b.min[k] + at[k] * e[k]),
            size: std::array::from_fn(|k| size[k] * e[k]),
        })
    }

    /// Invariant: on an overview the mesh surface draws the faces, the
    /// outer shell and the hollow cut it draws on the whole mesh, and
    /// blocks read for a region add no walls between blocks. Breaks if
    /// it needs the cells an overview has not got, or takes the end of a
    /// block for the end of the mesh.
    #[test]
    fn the_mesh_surface_on_an_overview_is_that_of_the_whole_mesh() {
        let (dir, _path, whole, mut s) = overview_session("overview-surface");
        let mid = whole.bounds().center();
        for outer in [false, true] {
            for cut in [false, true] {
                s.display.show_mesh_surface(true);
                s.display.mesh_surface.look = crate::MeshLook::Faces;
                s.display.mesh_surface.outer_only = outer;
                s.display.clips = cut
                    .then_some(crate::Clip {
                        origin: mid,
                        normal: [0.0, 0.0, 1.0],
                        mode: crate::ClipMode::Flat,
                        enabled: true,
                        targets: Default::default(),
                    })
                    .into_iter()
                    .collect();
                s.redraw();
                let mut d = s.display.clone();
                d.block_boxes = None;
                crate::mesh_surface::ensure(&mut d, &whole);
                let w = Surface::build(&whole, &s.tokens, &d);
                let o = &s.mesh.as_ref().unwrap().surface;
                assert!(o.faces > 0);
                assert_eq!(o.faces, w.faces, "outer {outer}, cut {cut}");
                assert_eq!(o.open_faces, 0);
            }
        }
        // a region reads blocks
        s.display.clips.clear();
        let region = corner_box(&whole);
        s.display.regions.push(region.clone());
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        assert!(m.blocks.is_some());
        let mut d = s.display.clone();
        d.block_boxes = None;
        d.region_cells =
            crate::RegionCells::of(&whole, std::slice::from_ref(&region)).map(Arc::new);
        crate::mesh_surface::ensure(&mut d, &whole);
        let w = Surface::build(&whole, &s.tokens, &d);
        assert!(w.faces > 0);
        assert_eq!(m.surface.faces, w.faces, "no walls between blocks");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Invariant (the maintainer's card 1 of 2026-11-24, overview plus
    /// regions): a box drawn on an overview reads the blocks it touches,
    /// with their halo, and shows the cells, surface and probe values the
    /// whole mesh shows for it: the same cells (by their number in the
    /// file), as many faces drawn, no halo cell among them, the volume's
    /// cell count and colour range kept. A probe in the box finds its
    /// cell. Turned off, the overview shows again; beyond the memory
    /// budget the blocks are not read (BLOCK006), and within it they are.
    /// Breaks when a block the box touches is not read (cells or faces
    /// missing), when the box takes cells of another numbering, when the
    /// probe keeps the overview's no cell, when the overview is not given
    /// back, or when the budget is ignored or a refusal for it sticks. The
    /// mesh tests read blocks but never choose them; the region test of
    /// the halo covers what a halo cell would do.
    #[test]
    fn a_region_on_an_overview_reads_the_blocks_it_touches() {
        let (dir, _path, whole, mut s) = overview_session("region-blocks");
        let overview_faces = s.mesh.as_ref().unwrap().surface.faces;
        let region = corner_box(&whole);
        // A probe in the middle of the box, before its blocks are read.
        let middle = match &region.shape {
            crate::Shape::Box { center, .. } => *center,
            _ => unreachable!(),
        };
        s.display.probes.push(crate::measure::Probe {
            n: 1,
            name: None,
            at: crate::measure::Anchor::typed(middle),
            visible: true,
        });
        s.display.regions.push(region.clone());
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        let o = m.overview.clone().unwrap();
        let b = m.blocks.as_ref().expect("the box's blocks are read");
        let wanted = crate::blocks::wanted(&o, &s.display.regions);
        assert!(
            !wanted.is_empty() && wanted.len() < o.blocks.len(),
            "{wanted:?}"
        );
        assert_eq!(b.subset.blocks, wanted);
        assert!(b.halo_cells() > 0);
        assert_eq!(m.cells(), whole.cell_count());

        // The same cells as on the whole mesh, by their number in the file.
        let rc = s.display.region_cells.clone().unwrap();
        let shown: std::collections::BTreeSet<u64> = (0..m.mesh.cell_count())
            .filter(|&c| rc.contains(c))
            .map(|c| b.subset.file_cells[c])
            .collect();
        let on_whole = crate::RegionCells::of(&whole, std::slice::from_ref(&region)).unwrap();
        let expected: std::collections::BTreeSet<u64> = (0..whole.cell_count())
            .filter(|&c| on_whole.contains(c))
            .map(|c| c as u64)
            .collect();
        assert!(!expected.is_empty() && expected.len() < whole.cell_count());
        assert_eq!(shown, expected);
        assert!(
            (0..m.mesh.cell_count()).all(|c| !(b.subset.halo[c] && rc.contains(c))),
            "a halo cell shows"
        );
        // As many cells and faces drawn as the whole mesh draws for it.
        let mut d = s.display.clone();
        d.region_cells = Some(Arc::new(on_whole));
        let full = FieldSet::new(murmel_mesh::read_results(&_path).unwrap().1);
        let w = Surface::build_with(&whole, Some(&full), &s.tokens, &d);
        assert_eq!((m.surface.cells, m.surface.faces), (w.cells, w.faces));
        // The probe found its cell, the one the whole mesh has there.
        let at = s.display.probes[0].at.cell.expect("the probe's cell");
        assert_eq!(
            Some(b.subset.file_cells[at as usize] as u32),
            crate::measure::locate(&whole, middle)
        );
        // The colour range stays the volume's.
        for f in &o.fields {
            assert_eq!(
                m.fields.volume_range(&f.name),
                o.range(&f.name).map(|[a, b]| (a, b)),
                "{}",
                f.name
            );
        }

        // Turned off: the overview again.
        s.display.regions[0].enabled = false;
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        assert!(m.blocks.is_none());
        assert_eq!(m.mesh.cell_count(), 0);
        assert_eq!(m.surface.faces, overview_faces);
        assert_eq!(s.display.probes[0].at.cell, None);

        // Beyond the budget: not read, and why.
        s.memory_budget = Some(1e-9);
        s.display.regions[0].enabled = true;
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        assert!(m.blocks.is_none());
        let (blocks, why) = s.blocks_problem.clone().unwrap();
        assert_eq!(blocks, wanted);
        assert_eq!(why.unwrap().code, "BLOCK006");
        // A budget large enough reads them.
        s.memory_budget = None;
        s.redraw();
        assert!(s.mesh.as_ref().unwrap().blocks.is_some());
        assert!(s.blocks_problem.is_none());
        s.close();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The values a probe at `point` in `cell` of the whole mesh reads,
    /// by name.
    fn whole_values(
        whole: &Mesh,
        full: &FieldSet,
        cell: u32,
        point: [f64; 3],
    ) -> Vec<(String, Vec<f64>)> {
        full.probe_values(whole, cell as usize, point, None)
            .into_iter()
            .map(|v| (v.name, v.value))
            .collect()
    }

    /// Whether two lists of values are the same up to rounding.
    fn same_values(a: &[(String, Vec<f64>)], b: &[(String, Vec<f64>)]) -> bool {
        a.len() == b.len()
            && a.iter().zip(b).all(|((n, x), (m, y))| {
                n == m
                    && x.len() == y.len()
                    && x.iter()
                        .zip(y)
                        .all(|(p, q)| (p - q).abs() <= 1e-9 * (1.0 + p.abs().max(q.abs())))
            })
    }

    /// Invariant (the maintainer's card 8 of 2026-11-24, a block cache
    /// for probes): a probe on an overview reads the block of the file
    /// holding its point and shows what the whole mesh shows there: the
    /// same cell (its number in the file), type and zone, the same field
    /// values (the cell's value plus its gradient towards the point) and
    /// the same value of the field colouring the mesh, for points all
    /// over the mesh (with blocks of 100 cells, most cells touch another
    /// block's). A point outside the volume is outside; drawing again
    /// reads nothing; at most `KEEP` blocks stay; a probe moved is found
    /// again; beyond the memory budget its block is not read (BLOCK006)
    /// until the budget changes. Breaks when the halo is not read (a border cell's gradient
    /// misses neighbours), when a halo cell is taken for the point, when
    /// the block holding it is not among those read, or when findings
    /// are not kept. No other test reads probe values on an overview.
    #[test]
    fn a_probe_on_an_overview_reads_the_block_holding_it() {
        use crate::probe_blocks::KEEP;
        let (dir, path, whole, mut s) = overview_session("probe-blocks");
        let full = FieldSet::new(murmel_mesh::read_results(&path).unwrap().1);
        let name = full.fields().first().unwrap().name.clone();
        s.display.color_by = ColorBy::Field;
        s.display.field = Some(crate::field::FieldChoice {
            name: name.clone(),
            component: Component::Magnitude,
        });
        // Off each cell's centroid, towards its first node, so the
        // gradient counts.
        let cells: Vec<u32> = (0..whole.cell_count() as u32).step_by(7).collect();
        let points: Vec<[f64; 3]> = cells
            .iter()
            .map(|&c| {
                let m = crate::inspect::cell_centroid(&whole, c as usize);
                let n = whole.cell_points(c as usize).next().unwrap() as usize;
                let q = whole.points[n];
                std::array::from_fn(|k| 0.7 * m[k] + 0.3 * q[k])
            })
            .collect();
        let b = whole.bounds();
        let outside = [b.max[0] + 1.0, b.max[1], b.max[2]];
        for (k, &p) in points.iter().chain([&outside]).enumerate() {
            s.display.probes.push(crate::measure::Probe {
                n: k as u32 + 1,
                name: None,
                at: crate::measure::Anchor::typed(p),
                visible: true,
            });
        }
        s.redraw();
        assert!(s.probe_blocks.job.is_none());
        assert!(!s.probe_blocks.kept.is_empty() && s.probe_blocks.kept.len() <= KEEP);
        let m = s.mesh.as_ref().unwrap();
        assert_eq!(m.mesh.cell_count(), 0, "the overview shows");
        let d = &s.display;
        for (j, (&c, &p)) in cells.iter().zip(&points).enumerate() {
            let at_whole = crate::measure::locate(&whole, p).unwrap();
            assert_eq!(at_whole, c);
            let probe = &d.probes[j];
            let found = d.probe_found(&probe.at).expect("found");
            let cell = found.cell.as_ref().expect("inside");
            assert_eq!(cell.file_cell, c as u64, "point {j}");
            let got: Vec<(String, Vec<f64>)> = crate::inspect::probe_values(m, d, &probe.at)
                .into_iter()
                .map(|v| (v.name, v.value))
                .collect();
            let want = whole_values(&whole, &full, c, p);
            assert!(!want.is_empty());
            assert!(same_values(&got, &want), "point {j}: {got:?} vs {want:?}");
            let shown = crate::inspect::probe_shown(m, d, probe).unwrap();
            let exact = full
                .probe_value(&whole, &name, Component::Magnitude, c as usize, p)
                .unwrap();
            assert!((shown.value - exact).abs() <= 1e-9 * (1.0 + exact.abs()));
            // the cell's rows, as the whole mesh gives them
            let rows = crate::inspect::probe_rows(&m.mesh, d, &probe.at);
            let on_whole = crate::inspect::probe_rows(
                &whole,
                &Display::default(),
                &crate::measure::Anchor {
                    cell: Some(c),
                    ..probe.at.clone()
                },
            );
            for key in ["inside", "type", "zone"] {
                let of = |r: &[crate::inspect::Row]| {
                    r.iter().find(|r| r.key == key).map(|r| r.value.clone())
                };
                assert_eq!(of(&rows), of(&on_whole), "{key}");
            }
            assert!(rows.iter().any(|r| r.key == "file_cell"));
        }
        let last = d.probes.last().unwrap();
        let f = d.probe_found(&last.at).unwrap();
        assert!(f.cell.is_none() && f.problem.is_none(), "outside");
        assert!(crate::inspect::probe_values(m, d, &last.at).is_empty());

        // Drawing again reads nothing.
        let before = s.display.probe_findings.clone().unwrap();
        s.redraw();
        assert!(s.probe_blocks.job.is_none());
        assert!(Arc::ptr_eq(
            &before,
            s.display.probe_findings.as_ref().unwrap()
        ));

        // Moved: found again, the old point forgotten.
        let (c, p) = (cells[1], points[1]);
        s.display.probes.truncate(1);
        s.display.probes[0].at = crate::measure::Anchor::typed(p);
        s.redraw();
        let d = &s.display;
        assert_eq!(d.probe_findings.as_ref().unwrap().0.len(), 1);
        let cell = d
            .probe_found(&d.probes[0].at)
            .unwrap()
            .cell
            .clone()
            .unwrap();
        assert_eq!(cell.file_cell, c as u64);

        // Beyond the memory budget: not read, and why; not tried again
        // until the budget changes.
        s.memory_budget = Some(1e-9);
        s.probe_blocks.kept.clear();
        s.display.probes[0].at = crate::measure::Anchor::typed(points[2]);
        s.redraw();
        let f = s.display.probe_found(&s.display.probes[0].at).unwrap();
        assert!(f.cell.is_none());
        assert_eq!(f.problem.as_ref().unwrap().code, "BLOCK006");
        assert!(!s.sync_probes(), "a refusal is not tried again");
        s.memory_budget = None;
        assert!(s.sync_probes());
        let f = s.display.probe_found(&s.display.probes[0].at).unwrap();
        assert_eq!(f.cell.as_ref().unwrap().file_cell, cells[2] as u64);
        s.close();
        assert!(s.display.probe_findings.is_none() && s.probe_blocks.kept.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: a probe in a halo cell of the blocks read for a region
    /// is not taken as in that cell (its neighbours are partly missing,
    /// so its gradient is not the whole mesh's) but reads the block that
    /// owns it, and shows the whole mesh's values; typed coordinates
    /// there find no cell of the mesh shown either. Breaks when the halo
    /// is left in the search when the blocks show ([`anchor_to`],
    /// `OpenMesh::locate`). The test above finds probes on the overview
    /// alone.
    #[test]
    fn a_probe_in_the_halo_reads_its_own_block() {
        let (dir, path, whole, mut s) = overview_session("probe-halo");
        let full = FieldSet::new(murmel_mesh::read_results(&path).unwrap().1);
        s.display.regions.push(corner_box(&whole));
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        let b = m.blocks.as_ref().expect("the box's blocks");
        let h = (0..m.mesh.cell_count())
            .find(|&c| b.subset.halo[c])
            .expect("a halo cell");
        let p = crate::inspect::cell_centroid(&m.mesh, h);
        let file_cell = b.subset.file_cells[h];
        assert_eq!(m.locate(p), None, "typed coordinates in the halo");
        assert_eq!(crate::measure::locate(&m.mesh, p), Some(h as u32));
        s.display.probes.push(crate::measure::Probe {
            n: 1,
            name: None,
            at: crate::measure::Anchor::typed(p),
            visible: true,
        });
        // The overview again, then the blocks: the probe is pointed at
        // their cells.
        s.display.regions[0].enabled = false;
        s.redraw();
        s.display.regions[0].enabled = true;
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        assert!(m.blocks.is_some());
        let at = &s.display.probes[0].at;
        assert_eq!(at.cell, None, "not the halo cell");
        let found = s.display.probe_found(at).unwrap().cell.clone().unwrap();
        assert_eq!(found.file_cell, file_cell);
        let got: Vec<(String, Vec<f64>)> = crate::inspect::probe_values(m, &s.display, at)
            .into_iter()
            .map(|v| (v.name, v.value))
            .collect();
        let want = whole_values(&whole, &full, file_cell as u32, p);
        assert!(same_values(&got, &want), "{got:?} vs {want:?}");
        s.close();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A blocked copy of the channel (blocks of 100 cells) whose velocity
    /// is linear in space, in a folder of its own: the folder, the whole
    /// read of it with its fields, and a session open on it as an
    /// overview. A linear field's least-squares gradients are exact in
    /// any cell, so a block's values match the whole mesh's to rounding.
    fn linear_overview(name: &str) -> (PathBuf, Mesh, FieldSet, Session) {
        use murmel_mesh::field::{Field, Location, Results};
        let dir = std::env::temp_dir().join(format!("murmel-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (mesh, _) =
            murmel_mesh::read_results(&fixture("vtkhdf/channel_fields.vtkhdf")).unwrap();
        let b = mesh.bounds();
        let e: [f64; 3] = std::array::from_fn(|k| b.max[k] - b.min[k]);
        let none = FieldSet::new(Results::default());
        let mut values = Vec::with_capacity(3 * mesh.cell_count());
        for c in 0..mesh.cell_count() {
            let p = none.centroid(&mesh, c);
            let q: [f64; 3] = std::array::from_fn(|k| (p[k] - b.min[k]) / e[k]);
            values.extend([1.0 + 0.3 * q[1], 0.08 * (q[0] - 0.4), 0.1 * (0.5 - q[2])]);
        }
        let results = Results {
            fields: vec![Field {
                name: "velocity".into(),
                unit: Some("m/s".into()),
                location: Location::Cell,
                components: 3,
                values,
            }],
            ..Results::default()
        };
        let path = dir.join("blocked.vtkhdf");
        murmel_mesh::blocks::write_blocked(&path, &mesh, &results, 100).unwrap();
        let (whole, r) = murmel_mesh::read_results(&path).unwrap();
        let mut s = Session::new(Tokens::builtin().unwrap());
        s.config_dir = None;
        s.open_as(&path, Fit::Overview).unwrap();
        (dir, whole, FieldSet::new(r), s)
    }

    /// The trace of set `st` on the whole mesh.
    fn whole_trace(
        whole: &Mesh,
        full: &FieldSet,
        st: &crate::Stream,
    ) -> Arc<crate::stream::Traced> {
        let mut d = Display {
            streams: vec![st.clone()],
            ..Display::default()
        };
        crate::stream::ensure(&mut d, whole, full);
        d.stream_traces.unwrap().0[0].clone().unwrap()
    }

    /// The trace of set `k` shown.
    fn shown_trace(s: &Session, k: usize) -> Arc<crate::stream::Traced> {
        s.display.stream_traces.as_ref().unwrap().0[k]
            .clone()
            .expect("traced")
    }

    /// Whether traces `a` (on the whole mesh) and `b` (through the
    /// blocks) hold the same lines, to `tol` of the mesh's size: their
    /// points, colour values and the cell values a flat colour shows.
    fn same_lines(
        a: &crate::stream::Traced,
        b: &crate::stream::Traced,
        cells: &crate::field::FieldValues,
        tol: f64,
    ) -> Result<(), String> {
        if (a.seeds, a.outside, a.lines.len()) != (b.seeds, b.outside, b.lines.len()) {
            return Err(format!("{a:?} vs {b:?}"));
        }
        for (j, (x, y)) in a.lines.iter().zip(&b.lines).enumerate() {
            if x.points.len() != y.points.len() {
                return Err(format!(
                    "line {j}: {} vs {} points",
                    x.points.len(),
                    y.points.len()
                ));
            }
            for i in 0..x.points.len() {
                let (p, q) = (x.points[i], y.points[i]);
                if (0..3).any(|k| (p[k] - q[k]).abs() > tol) {
                    return Err(format!("line {j} point {i}: {p:?} vs {q:?}"));
                }
                if (x.values[i] - y.values[i]).abs() > 1e-9 * (1.0 + x.values[i].abs()) {
                    return Err(format!(
                        "line {j} value {i}: {} vs {}",
                        x.values[i], y.values[i]
                    ));
                }
                let flat = cells.cell[x.cells[i] as usize];
                if (flat - y.cell_values[i]).abs() > 1e-9 * (1.0 + flat.abs()) {
                    return Err(format!(
                        "line {j} cell value {i}: {flat} vs {}",
                        y.cell_values[i]
                    ));
                }
            }
        }
        Ok(())
    }

    /// Invariant (the maintainer's card 8 of 2026-11-24, a block cache
    /// for streamlines): on an overview a streamline set is traced
    /// through the blocks of the file, each read the first time a line
    /// reaches it, and gives the lines the whole mesh gives: the same
    /// seeds, the same points (a field linear in space, so every block's
    /// values are exact) and the same colour values, also when seeded
    /// both ways across blocks of 100 cells. The lines draw; drawing
    /// again traces nothing; the blocks gone through stay for the next
    /// trace, within a quarter of the memory budget; with room for fewer
    /// blocks, lines end where they reach one not read (`unread`, and
    /// BLOCK006 says why), until the budget changes. Breaks when a walk
    /// stays in a halo cell (its values are a border's), when a block is
    /// not read as a line reaches it, when the overview draws no lines,
    /// when a trace is made again unchanged, or when the budget is
    /// ignored or its limit sticks. The stream tests trace the whole
    /// mesh only.
    #[test]
    fn streamlines_on_an_overview_go_through_the_blocks() {
        let (dir, whole, full, mut s) = linear_overview("stream-blocks");
        // Coloured by a component (linear too; a magnitude's node values
        // differ in the sixth digit at block borders).
        let choice = crate::field::FieldChoice {
            name: "velocity".into(),
            component: Component::X,
        };
        let cells = full.values_cached(&whole, &choice).unwrap();
        let diag = 2.0 * whole.bounds().radius();
        let mut st = crate::Stream::new(
            "velocity",
            crate::Seed::default_for("line", &whole).unwrap(),
        );
        st.count = 12;
        st.color = Some(choice.clone());
        let want = whole_trace(&whole, &full, &st);
        assert_eq!(want.lines.len(), 12);
        s.display.streams.push(st.clone());
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        assert_eq!(m.mesh.cell_count(), 0, "the overview shows");
        assert!(s.probe_blocks.stream_job.is_none());
        let got = shown_trace(&s, 0);
        assert_eq!(got.ends.unread, 0, "{:?}", got.ends);
        assert_eq!(got.ends, want.ends);
        same_lines(&want, &got, &cells, 1e-9 * diag).unwrap();
        assert_eq!(got.color_range.is_some(), want.color_range.is_some());
        assert!(!m.surface.stream_positions.is_empty(), "the lines draw");
        let src = crate::probe_blocks::source(m, s.budget_bytes()).unwrap();
        let most = crate::stream_blocks::most_blocks(&src);
        let kept = s.probe_blocks.stream_kept.len();
        assert!(kept > 1 && kept <= most, "{kept} of at most {most}");

        // Drawing again traces nothing; with a slice on the preview
        // grid the lines still draw.
        s.display.slices.push(crate::extract::Slice::new(
            whole.bounds().center(),
            [0.0, 0.0, 1.0],
        ));
        s.redraw();
        assert!(Arc::ptr_eq(&got, &shown_trace(&s, 0)));
        let m = s.mesh.as_ref().unwrap();
        assert!(m.fields.preview().is_some());
        assert!(
            !m.surface.stream_positions.is_empty(),
            "the lines draw by the slice"
        );
        s.display.slices.clear();

        // A seed moved: traced again, the same as the whole mesh's.
        let crate::Seed::Line { from, to } = st.seed.clone() else {
            unreachable!()
        };
        let mid: [f64; 3] = std::array::from_fn(|k| 0.5 * (from[k] + to[k]));
        st.seed = crate::Seed::Line {
            from: [mid[0] + 0.3, from[1], from[2]],
            to: [mid[0] + 0.3, to[1], to[2]],
        };
        st.direction = crate::Direction::Both;
        s.display.streams[0] = st.clone();
        s.redraw();
        let got = shown_trace(&s, 0);
        same_lines(&whole_trace(&whole, &full, &st), &got, &cells, 1e-9 * diag).unwrap();

        // Room for two blocks: the lines end at the third.
        let one = (0..s
            .mesh
            .as_ref()
            .unwrap()
            .overview
            .as_ref()
            .unwrap()
            .blocks
            .len())
            .map(|k| crate::blocks::bytes_for(&src.overview, &[k]))
            .max()
            .unwrap();
        s.memory_budget = Some((8 * one + 4) as f64 / (1u64 << 30) as f64);
        s.probe_blocks.stream_kept.clear();
        st.count = 13;
        s.display.streams[0] = st.clone();
        s.redraw();
        let cut = shown_trace(&s, 0);
        assert!(cut.ends.unread > 0, "{:?}", cut.ends);
        assert_eq!(
            s.probe_blocks.stream_problem.as_ref().unwrap().code,
            "BLOCK006"
        );
        assert!(s.probe_blocks.stream_kept.len() <= 2);
        s.redraw();
        assert!(Arc::ptr_eq(&cut, &shown_trace(&s, 0)), "not traced again");
        s.memory_budget = None;
        s.redraw();
        let got = shown_trace(&s, 0);
        assert_eq!(got.ends.unread, 0);
        same_lines(&whole_trace(&whole, &full, &st), &got, &cells, 1e-9 * diag).unwrap();
        s.close();
        assert!(s.probe_blocks.stream_kept.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: with `defer_blocks` (the window), streamlines on an
    /// overview are traced on a thread of their own: the call returns at
    /// once, the overview shows without them meanwhile, and once traced
    /// `poll_streams` puts the lines the whole mesh gives in place; a set
    /// changed while traced takes the latest settings; one stopped is not
    /// traced again until it changes. A trace stopped before it starts
    /// reads no block and says so. Breaks when the trace blocks the call,
    /// when an outdated trace is put in place, or when a stopped set is
    /// traced again on the next redraw. The test above traces in the
    /// call.
    #[test]
    fn streamlines_on_an_overview_trace_on_their_own_thread() {
        let (dir, whole, full, mut s) = linear_overview("stream-thread");
        s.defer_blocks = true;
        let wait = |s: &Session| {
            let t = Instant::now();
            while s
                .probe_blocks
                .stream_job
                .as_ref()
                .is_some_and(|j| !j.is_done())
            {
                assert!(t.elapsed().as_secs() < 60, "traced in a minute");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let mut st = crate::Stream::new(
            "velocity",
            crate::Seed::default_for("line", &whole).unwrap(),
        );
        st.count = 10;
        s.display.streams.push(st.clone());
        s.redraw();
        assert!(s.probe_blocks.stream_job.is_some(), "traced on a thread");
        assert!(
            s.display
                .stream_traces
                .as_ref()
                .is_none_or(|t| t.0[0].is_none())
        );
        wait(&s);
        assert!(s.poll_streams());
        assert!(s.probe_blocks.stream_job.is_none());
        let want = whole_trace(&whole, &full, &st);
        let got = shown_trace(&s, 0);
        assert!(got.fits(&st));
        assert_eq!((got.lines.len(), got.ends), (want.lines.len(), want.ends));

        // Changed twice while traced: the latest settings win.
        st.count = 11;
        s.display.streams[0] = st.clone();
        s.redraw();
        st.count = 7;
        s.display.streams[0] = st.clone();
        s.redraw();
        wait(&s);
        s.poll_streams();
        wait(&s);
        s.poll_streams();
        let got = shown_trace(&s, 0);
        assert!(got.fits(&st));
        assert_eq!(got.lines.len(), whole_trace(&whole, &full, &st).lines.len());

        // Stopped: not traced again until it changes.
        st.count = 9;
        s.display.streams[0] = st.clone();
        s.probe_blocks.stream_kept.clear();
        s.redraw();
        s.cancel_streams();
        wait(&s);
        s.poll_streams();
        let stopped = shown_trace(&s, 0);
        assert!(stopped.fits(&st));
        if stopped.problem.is_some() {
            assert_eq!(
                stopped.problem.as_deref(),
                Some(crate::stream_blocks::STOPPED)
            );
        }
        assert!(!s.sync_streams());
        assert!(s.probe_blocks.stream_job.is_none(), "not traced again");

        // Stopped before it starts: no block read.
        let m = s.mesh.as_ref().unwrap();
        let src = crate::probe_blocks::source(m, s.budget_bytes()).unwrap();
        let stop = Arc::new(murmel_mesh::profile::Progress::default());
        stop.cancel();
        let read = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let t = crate::stream_blocks::trace(&src, &m.mesh, &st, &[], stop, read.clone());
        assert_eq!(read.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(t.used.is_empty() && t.traced.lines.is_empty());
        assert_eq!(
            t.traced.problem.as_deref(),
            Some(crate::stream_blocks::STOPPED)
        );
        s.close();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: with `defer_blocks` (the window), a region on an
    /// overview reads its blocks on a thread of its own: the overview
    /// shows whole meanwhile (its regions have no cells yet), and
    /// `poll_blocks` shows the blocks once read; a read stopped is not
    /// started again until the regions need other blocks. Breaks when
    /// the read blocks the call, when the overview goes blank while it
    /// runs, or when a stopped read starts again on the next redraw. The
    /// test above reads at once.
    #[test]
    fn the_window_reads_the_blocks_in_the_background() {
        let (dir, _path, whole, mut s) = overview_session("region-blocks-bg");
        s.defer_blocks = true;
        let overview_faces = s.mesh.as_ref().unwrap().surface.faces;
        s.display.regions.push(corner_box(&whole));
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        assert!(m.blocks.is_none());
        assert!(s.display.region_cells.is_none());
        assert_eq!(m.surface.faces, overview_faces);
        let job = s.block_job.clone().expect("a read in the background");
        let until = Instant::now() + Duration::from_secs(30);
        while !job.is_done() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(s.poll_blocks());
        assert!(s.block_job.is_none());
        let m = s.mesh.as_ref().unwrap();
        assert_eq!(m.blocks.as_ref().unwrap().subset.blocks, job.blocks);
        assert!(s.display.region_cells.as_ref().unwrap().filtering());
        assert!(!s.poll_blocks());

        // Another box elsewhere: a new read, which is stopped.
        let b = whole.bounds();
        s.display.regions[0] = crate::Region::new(crate::Shape::Box {
            center: b.min,
            size: [1e-3; 3],
        });
        s.redraw();
        let wanted = s.blocks_wanted().unwrap();
        if crate::blocks::within(&wanted, &job.blocks) {
            // The corner is in the blocks read: nothing to read.
            assert!(s.block_job.is_none());
        } else {
            assert!(s.block_job.is_some());
            s.cancel_blocks();
            assert_eq!(s.blocks_problem, Some((wanted, None)));
            s.redraw();
            assert!(s.block_job.is_none(), "a stopped read starts again");
        }
        s.close();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The area of the triangles of `s`.
    fn area_of(s: &Surface) -> f64 {
        s.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] =
                    t.map(|i| glam::DVec3::from(s.positions[i as usize].map(f64::from)));
                0.5 * (b - a).cross(c - a).length()
            })
            .sum()
    }

    fn slice_by_pressure(s: &mut Session, at: [f64; 3]) {
        s.display.color_by = ColorBy::Field;
        s.display.field = Some(crate::field::FieldChoice {
            name: "pressure".into(),
            component: Component::Magnitude,
        });
        s.display
            .slices
            .push(crate::Slice::new(at, [1.0, 0.0, 0.0]));
        s.redraw();
    }

    /// Invariant (the maintainer's card 7 of 2026-11-24: the overview is
    /// the surface, the block ranges and a preview grid): a slice on an
    /// overview draws on its preview grid, read the first time a slice
    /// shows (not for colouring alone), and covers the section the whole
    /// mesh's slice covers, in the field's colours; its triangles name no
    /// cell. Once a region's blocks show, the slice draws on their cells,
    /// and the preview stays with the overview's fields, given back as it
    /// was when the region goes. Breaks when the slice draws on the
    /// boundary (nothing), when its triangles name cells of the grid,
    /// when the grid is read before anything cuts the volume or again
    /// after the blocks, or when it is dropped with them. The mesh test
    /// reads the grid but nothing draws on it there.
    #[test]
    fn slices_on_an_overview_draw_on_its_preview_grid() {
        let (dir, path, whole, mut s) = overview_session("preview-slices");
        s.preview_cells = 16;
        let mid = whole.bounds().center();
        s.display.color_by = ColorBy::Field;
        s.redraw();
        assert!(s.mesh.as_ref().unwrap().fields.preview().is_none());
        slice_by_pressure(&mut s, mid);
        let m = s.mesh.as_ref().unwrap();
        let p = m.fields.preview().expect("read for the slice").clone();
        assert_eq!(p.grid.shape, [16, 8, 4]);
        assert!(m.surface.triangles() > 0);
        assert!(
            m.surface
                .tri_cell
                .iter()
                .all(|&c| c == murmel_mesh::NO_CELL)
        );
        assert!(
            m.surface.values.iter().all(|v| v[3] == 1.0),
            "coloured by the field"
        );
        // the section the whole mesh's slice covers
        let mut w = Session::new(Tokens::builtin().unwrap());
        w.config_dir = None;
        w.open_as(&path, Fit::Whole).unwrap();
        slice_by_pressure(&mut w, mid);
        let (a, b) = (
            area_of(&m.surface),
            area_of(&w.mesh.as_ref().unwrap().surface),
        );
        assert!((a - b).abs() < 0.02 * b, "preview {a}, whole {b}");

        // A region's blocks: the slice draws on their cells.
        s.display.regions.push(corner_box(&whole));
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        let blocks = m.blocks.as_ref().expect("the blocks read");
        assert!(Arc::ptr_eq(blocks.overview.1.preview().unwrap(), &p));
        assert!(m.fields.preview().is_none());
        assert!(
            m.surface
                .tri_cell
                .iter()
                .all(|&c| (c as usize) < m.mesh.cell_count())
        );
        // and the overview comes back with its grid
        s.display.regions.clear();
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        assert!(m.blocks.is_none());
        assert!(Arc::ptr_eq(m.fields.preview().unwrap(), &p));
        assert!((area_of(&m.surface) - a).abs() < 1e-9 * a);
        s.close();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: the eye of `blocks` on an overview draws the twelve
    /// edges of each block's box in the lines that hide behind faces (the
    /// mesh then draws as its faint outline), the blocks a region reads
    /// in their own colour and last, the others in the item's colour; the
    /// boxes stay while the region's blocks show, nothing is drawn on a
    /// mesh read whole (the setting kept for the next overview), and they
    /// go with the mesh. Breaks when the boxes draw while off, take the
    /// mesh's faces from it in no way, miss a corner, colour the wrong
    /// blocks as read or draw them under the others, or outlive the
    /// overview. No other test draws the boxes.
    #[test]
    fn an_overview_draws_the_boxes_of_its_blocks() {
        let (dir, path, whole, mut s) = overview_session("block-boxes");
        let t = Tokens::builtin().unwrap();
        let o = s.mesh.as_ref().unwrap().overview.clone().unwrap();
        let n = o.blocks.iter().filter(|b| !b.bounds.is_empty()).count();
        assert!(n > 2);
        // off: listed, not drawn
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        assert_eq!(s.display.block_boxes.as_ref().unwrap().count(), n);
        assert!(s.display.has(Item::Blocks));
        assert_eq!(m.surface.block_boxes, 0);
        assert!(m.surface.stream_positions.is_empty());
        assert!(m.surface.triangles() > 0);
        // on: every box, the mesh a faint outline (asked for: results
        // turn it see-through unless the look they take is changed)
        s.display.mesh_look = crate::extract::MeshLook::Outline;
        let blocks = [Item::Blocks];
        s.display
            .set_visibility(crate::display::Visibility::Show, &blocks, &whole);
        s.redraw();
        let m = s.mesh.as_ref().unwrap();
        let sf = &m.surface;
        assert_eq!(sf.block_boxes, n);
        assert_eq!(sf.stream_positions.len(), 24 * n);
        assert_eq!(sf.stream_colors.len(), 24 * n);
        assert_eq!(sf.triangles(), 0, "the mesh draws as its outline");
        let plain = t.mesh.field.block.linear();
        assert!(sf.stream_colors.iter().all(|&c| c == plain));
        // each box's edges run along one axis between its corners
        let corners = |k: usize| -> Vec<[f64; 3]> {
            let b = o.blocks[k].bounds;
            (0..8)
                .map(|i| {
                    std::array::from_fn(|a| {
                        if i & (1 << a) == 0 {
                            b.min[a]
                        } else {
                            b.max[a]
                        }
                    })
                })
                .collect()
        };
        let back =
            |p: [f32; 3]| -> [f64; 3] { std::array::from_fn(|a| p[a] as f64 + sf.origin[a]) };
        let drawn: Vec<usize> = (0..o.blocks.len())
            .filter(|&k| !o.blocks[k].bounds.is_empty())
            .collect();
        for (j, &k) in drawn.iter().enumerate() {
            let c = corners(k);
            let mut seen = [false; 8];
            for e in sf.stream_positions[24 * j..24 * (j + 1)].chunks(2) {
                let (a, b) = (back(e[0]), back(e[1]));
                let differ = (0..3).filter(|&x| (a[x] - b[x]).abs() > 1e-6).count();
                assert_eq!(differ, 1, "an edge of box {k}");
                for p in [a, b] {
                    let i = c
                        .iter()
                        .position(|q| (0..3).all(|x| (p[x] - q[x]).abs() < 1e-5))
                        .expect("a corner of the box");
                    seen[i] = true;
                }
            }
            assert!(seen.iter().all(|&x| x), "all corners of box {k}");
        }
        // a region: its blocks take their own colour, drawn last
        s.display.regions.push(corner_box(&whole));
        s.redraw();
        let read = crate::blocks::wanted(&o, &s.display.regions);
        assert!(!read.is_empty() && read.len() < n);
        assert_eq!(s.display.block_boxes.as_ref().unwrap().read, read);
        let m = s.mesh.as_ref().unwrap();
        assert!(m.blocks.is_some(), "the region's blocks show");
        let sf = &m.surface;
        assert_eq!(sf.block_boxes, n);
        let split = 24 * (n - read.len());
        let hi = t.mesh.field.block_read.linear();
        assert!(sf.stream_colors[..split].iter().all(|&c| c == plain));
        assert!(sf.stream_colors[split..].iter().all(|&c| c == hi));
        // the item's colour: the others take it
        let violet = crate::theme::Rgb([0x70, 0x40, 0xC0]);
        s.display.colors.insert(Item::Blocks, violet);
        s.redraw();
        let sf = &s.mesh.as_ref().unwrap().surface;
        assert!(
            sf.stream_colors[..split]
                .iter()
                .all(|&c| c == violet.linear())
        );
        assert!(sf.stream_colors[split..].iter().all(|&c| c == hi));
        // a mesh read whole has none; the setting stays
        s.display.regions.clear();
        s.open_as(&path, Fit::Whole).unwrap();
        s.redraw();
        assert!(s.display.show_blocks);
        assert!(s.display.block_boxes.is_none());
        assert!(!s.display.has(Item::Blocks));
        assert_eq!(s.mesh.as_ref().unwrap().surface.block_boxes, 0);
        // the next overview shows them at once
        s.open_as(&path, Fit::Overview).unwrap();
        assert_eq!(s.mesh.as_ref().unwrap().surface.block_boxes, n);
        s.close();
        assert!(s.display.block_boxes.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: with a cache folder, the preview grid sampled for an
    /// overview is kept, and the same file opened again unchanged takes
    /// it from there (here a value altered in the kept file shows, so it
    /// was not sampled again); without one nothing is kept. Breaks when
    /// the session does not hand its cache folder to the read, or the
    /// read samples again despite a kept grid. The cache's own tests do
    /// not go through a session.
    #[test]
    fn an_overview_opened_again_takes_its_kept_preview() {
        let (dir, path, whole, mut s) = overview_session("preview-keep");
        let old = SystemTime::now() - std::time::Duration::from_secs(60);
        std::fs::File::options()
            .append(true)
            .open(&path)
            .unwrap()
            .set_modified(old)
            .unwrap();
        let cache = dir.join("cache");
        s.cache_dir = Some(cache.clone());
        s.preview_cells = 16;
        let mid = whole.bounds().center();
        slice_by_pressure(&mut s, mid);
        let first = s.mesh.as_ref().unwrap().fields.preview().unwrap().clone();
        let kept: Vec<PathBuf> = std::fs::read_dir(cache.join(crate::preview_cache::DIR))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        // the last value of the last field, altered in the kept file
        let mut bytes = std::fs::read(&kept[0]).unwrap();
        let n = bytes.len();
        bytes[n - 8..].copy_from_slice(&12345.0f64.to_le_bytes());
        std::fs::write(&kept[0], bytes).unwrap();

        let mut t = Session::new(Tokens::builtin().unwrap());
        t.config_dir = None;
        t.cache_dir = Some(cache.clone());
        t.preview_cells = 16;
        t.open_as(&path, Fit::Overview).unwrap();
        slice_by_pressure(&mut t, mid);
        let again = t.mesh.as_ref().unwrap().fields.preview().unwrap().clone();
        assert_eq!(again.grid, first.grid);
        let last = |p: &crate::preview::Preview| {
            p.fields
                .fields()
                .last()
                .and_then(|f| f.values.last().copied())
        };
        assert_eq!(last(&again), Some(12345.0), "taken from the cache");
        assert_ne!(last(&first), Some(12345.0));
        assert!(t.mesh.as_ref().unwrap().surface.triangles() > 0);
        // no cache folder: sampled, nothing kept
        let mut u = Session::new(Tokens::builtin().unwrap());
        u.config_dir = None;
        u.preview_cells = 16;
        u.open_as(&path, Fit::Overview).unwrap();
        slice_by_pressure(&mut u, mid);
        let p = u.mesh.as_ref().unwrap().fields.preview().unwrap().clone();
        assert_eq!(last(&p), last(&first));
        s.close();
        t.close();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant: with `defer_blocks` (the window), the preview grid is
    /// read on a thread of its own while the overview shows, and put in
    /// place by `poll_preview`; Cancel stops it until one more slice,
    /// iso-surface or the arrows show, and opening the mesh again
    /// forgets the stop. Breaks when the window waits for the grid, when
    /// a stopped read starts again at the next redraw, or when it never
    /// does. The test above reads the grid at once.
    #[test]
    fn the_window_reads_the_preview_in_the_background() {
        let (dir, path, whole, mut s) = overview_session("preview-bg");
        s.preview_cells = 16;
        s.defer_blocks = true;
        // held, a read surely still runs when the test looks at it
        let hold = Arc::new(std::sync::Mutex::new(()));
        s.preview_hold = Some(hold.clone());
        let held = hold.lock().unwrap();
        s.display.mesh_look = crate::extract::MeshLook::Outline;
        let mid = whole.bounds().center();
        slice_by_pressure(&mut s, mid);
        assert!(s.mesh.as_ref().unwrap().fields.preview().is_none());
        assert_eq!(s.mesh.as_ref().unwrap().surface.triangles(), 0);
        let job = s.preview_job.clone().expect("a read in the background");
        drop(held);
        let until = Instant::now() + Duration::from_secs(30);
        while !job.is_done() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(s.poll_preview());
        assert!(s.preview_job.is_none());
        assert!(s.mesh.as_ref().unwrap().fields.preview().is_some());
        assert!(s.mesh.as_ref().unwrap().surface.triangles() > 0);
        assert!(!s.poll_preview());

        // Opened again (which drops the slices), sliced and stopped: not
        // read again until another slice.
        let _held = hold.lock().unwrap();
        s.open_as(&path, Fit::Overview).unwrap();
        assert!(s.display.slices.is_empty());
        assert!(s.preview_job.is_none());
        slice_by_pressure(&mut s, mid);
        assert!(s.preview_job.is_some());
        s.cancel_preview();
        assert_eq!(s.preview_problem.as_ref().map(|p| p.0), Some(1));
        s.redraw();
        assert!(s.preview_job.is_none(), "a stopped read stays stopped");
        s.display
            .slices
            .push(crate::Slice::new(mid, [0.0, 1.0, 0.0]));
        s.redraw();
        assert!(s.preview_job.is_some(), "one more slice reads it");
        s.cancel_preview();
        s.open_as(&path, Fit::Overview).unwrap();
        assert!(s.preview_problem.is_none(), "a new open forgets the stop");
        slice_by_pressure(&mut s, mid);
        assert!(s.preview_job.is_some());
        s.close();
        assert!(s.preview_job.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The triangles the extras of `s` draw, each by its corners sorted:
    /// position and value (absolute, NaN without one), linear colour and
    /// selection share.
    fn extra_tris(s: &Surface) -> Vec<[[f64; 8]; 3]> {
        let at = s.extras_at.indices;
        let corner = |k: u32| -> [f64; 8] {
            let k = k as usize;
            let (p, v, c) = (s.positions[k], s.values[k], s.colors[k]);
            let value = if v[3] > 0.0 {
                v[1] as f64 + s.value_origin
            } else {
                f64::NAN
            };
            [
                p[0] as f64 + s.origin[0],
                p[1] as f64 + s.origin[1],
                p[2] as f64 + s.origin[2],
                value,
                c[0] as f64,
                c[1] as f64,
                c[2] as f64,
                v[2] as f64,
            ]
        };
        let order =
            |a: &[f64; 8], b: &[f64; 8]| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal);
        let mut v: Vec<[[f64; 8]; 3]> = s.indices[at..]
            .chunks(3)
            .map(|t| {
                let mut c = [corner(t[0]), corner(t[1]), corner(t[2])];
                c.sort_by(order);
                c
            })
            .collect();
        v.sort_by(|a, b| {
            (0..3)
                .map(|i| order(&a[i], &b[i]))
                .find(|o| o.is_ne())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        v
    }

    /// Whether triangles `a` and `b` ([`extra_tris`]) are the same, their
    /// positions to `tol`, values to `vtol`, colours exactly.
    fn same_tris(
        a: &[[[f64; 8]; 3]],
        b: &[[[f64; 8]; 3]],
        tol: f64,
        vtol: f64,
    ) -> Result<(), String> {
        if a.len() != b.len() {
            return Err(format!("{} vs {} triangles", a.len(), b.len()));
        }
        for (j, (x, y)) in a.iter().zip(b).enumerate() {
            for i in 0..3 {
                let (p, q) = (x[i], y[i]);
                let near = (0..3).all(|k| (p[k] - q[k]).abs() <= tol)
                    && ((p[3].is_nan() && q[3].is_nan()) || (p[3] - q[3]).abs() <= vtol)
                    && (4..8).all(|k| p[k] == q[k]);
                if !near {
                    return Err(format!("triangle {j} corner {i}: {p:?} vs {q:?}"));
                }
            }
        }
        Ok(())
    }

    /// The display `d` of an overview as drawn on the whole mesh `whole`
    /// with `full`: its surface.
    fn whole_surface(s: &Session, whole: &Mesh, full: &FieldSet) -> Surface {
        let mut d = s.display.clone();
        d.block_cuts = None;
        d.block_boxes = None;
        d.probe_findings = None;
        d.field_values = None;
        crate::field::ensure_field(&mut d, whole, full);
        Surface::build_with(whole, Some(full), &s.tokens, &d)
    }

    /// Invariant (the maintainer's card 8 of 2026-11-24, "stream slices
    /// and iso-surfaces"): on an overview a slice (a series of two
    /// oblique planes) and an iso-surface are cut through the blocks of
    /// the file (blocks of 100 cells) and draw the triangles the whole
    /// mesh draws: the same corners, values (a field linear in space, so
    /// every block's are exact) and colours, coloured by the field or by
    /// the mesh's colour, in place of the preview grid's. A slice cuts
    /// only the blocks its planes cross, an iso-surface only those its
    /// value can lie in (never one the whole mesh's iso-surface lies in).
    /// Selecting the slice colours it as the whole mesh does without
    /// cutting again; moving it cuts again, through the blocks the last
    /// cut kept without reading them, and the old faces go at once.
    /// Breaks when a halo cell is cut too (faces twice), when a block a
    /// plane crosses is skipped, when the span-space test skips a block
    /// the iso-surface passes through, when the faces are put in the
    /// wrong frame or colours, when the preview's faces stay as well,
    /// when a selection cuts again, or when kept blocks are read again. The extract tests cut whole meshes
    /// only.
    #[test]
    fn slices_and_iso_surfaces_on_an_overview_are_cut_through_the_blocks() {
        let (dir, whole, full, mut s) = linear_overview("cuts");
        let o = s.mesh.as_ref().unwrap().overview.clone().unwrap();
        let b = whole.bounds();
        let mid = b.center();
        let mut slice = crate::extract::Slice::new(mid, [0.3, 1.0, 0.2]);
        slice.count = 2;
        slice.spacing = 0.2 * (b.max[1] - b.min[1]);
        let x = crate::field::FieldChoice {
            name: "velocity".into(),
            component: Component::X,
        };
        // velocity x is 1 + 0.3 y (y from 0 to 1 across the box): near
        // its middle, apart from the mesh's planes of nodes (a level
        // through nodes makes faces either cell beside them may draw)
        let iso = crate::extract::Iso {
            field: x.clone(),
            value: 1.1537,
            enabled: true,
            color: crate::extract::IsoColor::Field,
        };
        for by in [ColorBy::Field, ColorBy::Solid] {
            s.display.color_by = by;
            s.display.field = Some(x.clone());
            s.display.slices = vec![slice];
            s.display.isos = vec![iso.clone()];
            s.redraw();
            let cuts = s.display.block_cuts.clone().expect("cut");
            assert_eq!(cuts.0.len(), 2, "{by:?}");
            assert!(
                cuts.0.iter().all(|c| c.problem.is_none()
                    && c.faces.as_ref().is_some_and(|f| !f.indices.is_empty()))
            );
            let want = extra_tris(&whole_surface(&s, &whole, &full));
            let got = extra_tris(&s.mesh.as_ref().unwrap().surface);
            assert!(!want.is_empty());
            let size = b.radius();
            same_tris(&want, &got, 1e-6 * size, 1e-9).unwrap_or_else(|e| panic!("{by:?}: {e}"));
        }

        // Only the blocks a plane crosses; an iso-surface only where its
        // value can be (velocity's magnitude: the file has its ranges).
        let key = |d: &Display, item| crate::cut_blocks::key_of(d, item, mid, 0.0).unwrap();
        let speed = crate::field::FieldChoice {
            name: "velocity".into(),
            component: Component::Magnitude,
        };
        let starts: Vec<u64> = o
            .blocks
            .iter()
            .scan(0, |at, b| {
                let s = *at;
                *at += b.cells;
                Some(s)
            })
            .collect();
        let block_of = |c: u32| starts.partition_point(|&s| s <= c as u64) - 1;
        let full_speed = full.values_cached(&whole, &speed).unwrap();
        let (lo, hi) = full_speed.range.unwrap();
        // Blocks of 20 cells, so that some lie apart.
        let fine = dir.join("fine.vtkhdf");
        let (m, r) = murmel_mesh::read_results(&dir.join("blocked.vtkhdf")).unwrap();
        murmel_mesh::blocks::write_blocked(&fine, &m, &r, 20).unwrap();
        let mut f = Session::new(Tokens::builtin().unwrap());
        f.config_dir = None;
        f.open_as(&fine, Fit::Overview).unwrap();
        let fo = f.mesh.as_ref().unwrap().overview.clone().unwrap();
        let fine_starts: Vec<u64> = fo
            .blocks
            .iter()
            .scan(0, |at, b| {
                let s = *at;
                *at += b.cells;
                Some(s)
            })
            .collect();
        let fine_of = |c: u32| fine_starts.partition_point(|&s| s <= c as u64) - 1;
        let (fm, fr) = murmel_mesh::read_results(&fine).unwrap();
        let ff = FieldSet::new(fr);
        let mut skipped = false;
        for t in [0.1, 0.5, 0.9] {
            let v = lo + t * (hi - lo);
            let mut d = Display {
                isos: vec![crate::extract::Iso {
                    field: speed.clone(),
                    value: v,
                    enabled: true,
                    color: crate::extract::IsoColor::Solid,
                }],
                ..Display::default()
            };
            let picked = crate::cut_blocks::crossed(&o, &key(&d, Item::Iso(0)));
            let fine_picked = crate::cut_blocks::crossed(&fo, &key(&d, Item::Iso(0)));
            skipped |= fine_picked.len() < fo.blocks.len();
            d.field = Some(speed.clone());
            let w = Surface::build_with(&whole, Some(&full), &s.tokens, &d);
            let at = w.extras_at.indices / 3;
            assert!(w.tri_cell.len() > at, "{v}: an iso-surface");
            for &c in &w.tri_cell[at..] {
                assert!(picked.contains(&block_of(c)), "{v}: cell {c} in {picked:?}");
            }
            let w = Surface::build_with(&fm, Some(&ff), &s.tokens, &d);
            for &c in &w.tri_cell[w.extras_at.indices / 3..] {
                assert!(
                    fine_picked.contains(&fine_of(c)),
                    "{v}: cell {c} in {fine_picked:?}"
                );
            }
        }
        assert!(skipped, "the ranges skip blocks");
        // A plane near the end of the longest side crosses few blocks, and
        // every block the whole mesh's slice cuts cells of.
        let e: [f64; 3] = std::array::from_fn(|k| b.max[k] - b.min[k]);
        let long = (0..3).max_by(|&i, &j| e[i].total_cmp(&e[j])).unwrap();
        let mut at = mid;
        at[long] = b.min[long] + 0.07 * e[long];
        let mut normal = [0.0; 3];
        normal[long] = 1.0;
        let d = Display {
            slices: vec![crate::extract::Slice::new(at, normal)],
            ..Display::default()
        };
        let sliced = crate::cut_blocks::crossed(&o, &key(&d, Item::Slice(0)));
        assert!(
            !sliced.is_empty() && sliced.len() < o.blocks.len(),
            "{sliced:?}"
        );
        let w = Surface::build_with(&whole, Some(&full), &s.tokens, &d);
        for &c in &w.tri_cell[w.extras_at.indices / 3..] {
            assert!(sliced.contains(&block_of(c)), "cell {c} in {sliced:?}");
        }
        let beyond = Display {
            isos: vec![crate::extract::Iso {
                field: speed.clone(),
                value: hi + 1.0,
                enabled: true,
                color: crate::extract::IsoColor::Solid,
            }],
            ..Display::default()
        };
        assert!(crate::cut_blocks::crossed(&o, &key(&beyond, Item::Iso(0))).is_empty());

        // Selected: coloured again, not cut again.
        let before = s.display.block_cuts.clone().unwrap();
        s.display.selection = vec![Item::Slice(0)];
        s.redraw();
        let after = s.display.block_cuts.clone().unwrap();
        assert!(
            before
                .0
                .iter()
                .zip(&after.0)
                .all(|(a, b)| Arc::ptr_eq(a, b))
        );
        let want = extra_tris(&whole_surface(&s, &whole, &full));
        let got = extra_tris(&s.mesh.as_ref().unwrap().surface);
        same_tris(&want, &got, 1e-6 * b.radius(), 1e-9).unwrap();

        // Moved: cut again, through the blocks kept; the iso-surface's
        // cut stays.
        let kept = s.probe_blocks.cut_kept.clone();
        assert!(!kept.is_empty());
        s.display.slices[0].origin[1] += 0.1 * (b.max[1] - b.min[1]);
        s.redraw();
        let again = &s.probe_blocks.cut_kept;
        assert!(
            again
                .iter()
                .any(|x| kept.iter().any(|y| Arc::ptr_eq(&x.mesh, &y.mesh)))
        );
        for x in again {
            if let Some(y) = kept.iter().find(|y| y.block == x.block) {
                assert!(
                    Arc::ptr_eq(&x.mesh, &y.mesh),
                    "block {} read again",
                    x.block
                );
            }
        }
        let moved = s.display.block_cuts.clone().unwrap();
        assert!(moved.0.iter().any(|c| Arc::ptr_eq(c, &before.0[1])));
        assert!(!moved.0.iter().any(|c| Arc::ptr_eq(c, &before.0[0])));
        let want = extra_tris(&whole_surface(&s, &whole, &full));
        let got = extra_tris(&s.mesh.as_ref().unwrap().surface);
        same_tris(&want, &got, 1e-6 * b.radius(), 1e-9).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Invariant (card 8 of 2026-11-24, in the window): an overview's
    /// slice is cut through the blocks on a thread of its own once it has
    /// rested [`crate::cut_blocks::REST`], showing on the preview grid
    /// until then, and then draws the whole mesh's triangles; moved, its
    /// old faces go at once and the place it rests at last is cut;
    /// stopped, it stays on the grid and is not cut again until it
    /// changes; beyond the memory budget it says BLOCK006 and is cut again
    /// once the budget changes; closing the mesh stops a cut. Breaks when
    /// the window cuts while a slice still moves, when old faces stay at
    /// a new place, when a stopped or failed cut is made again and again,
    /// or when a budget change is ignored. The other cut test runs without
    /// a thread.
    #[test]
    fn slices_on_an_overview_are_cut_on_their_own_thread() {
        let (dir, whole, full, mut s) = linear_overview("cut-thread");
        s.defer_blocks = true;
        // The window's polls, until nothing is read or cut.
        let settle = |s: &mut Session| {
            let t = Instant::now();
            while s.poll_preview() | s.poll_cuts() {
                assert!(t.elapsed().as_secs() < 60, "cut in a minute");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let same = |s: &Session| {
            let want = extra_tris(&whole_surface(s, &whole, &full));
            let got = extra_tris(&s.mesh.as_ref().unwrap().surface);
            same_tris(&want, &got, 1e-6 * whole.bounds().radius(), 1e-9)
        };
        let b = whole.bounds();
        let side = b.max[1] - b.min[1];
        s.display
            .slices
            .push(crate::extract::Slice::new(b.center(), [0.0, 1.0, 0.0]));
        s.redraw();
        assert!(s.probe_blocks.cut_job.is_none() && s.probe_blocks.cut_rest.is_some());
        assert!(s.display.block_cuts.is_none(), "resting");
        settle(&mut s);
        let cut = s.display.block_cuts.clone().expect("cut");
        assert!(cut.0[0].faces.is_some());
        same(&s).unwrap();

        // Moved twice: the old faces go at once, the last place is cut.
        s.display.slices[0].origin[1] += 0.1 * side;
        s.redraw();
        assert!(s.display.block_cuts.is_none(), "the old faces go at once");
        assert!(same(&s).is_err(), "on the preview grid meanwhile");
        s.display.slices[0].origin[1] += 0.1 * side;
        s.redraw();
        settle(&mut s);
        same(&s).unwrap();

        // Stopped: on the grid, not cut again until it changes.
        s.display.slices[0].origin[1] -= 0.05 * side;
        s.redraw();
        std::thread::sleep(crate::cut_blocks::REST);
        assert!(s.poll_cuts());
        assert!(s.probe_blocks.cut_job.is_some(), "cut once rested");
        s.cancel_cuts();
        settle(&mut s);
        let c = s.display.block_cuts.clone().unwrap().0[0].clone();
        if c.faces.is_none() {
            assert_eq!(
                c.problem.as_ref().map(|p| p.message.as_str()),
                Some(crate::cut_blocks::STOPPED)
            );
            assert!(s.probe_blocks.cut_problem.is_none(), "stopping is no error");
            s.redraw();
            assert!(s.probe_blocks.cut_job.is_none() && s.probe_blocks.cut_rest.is_none());
            assert!(!extra_tris(&s.mesh.as_ref().unwrap().surface).is_empty());
        }

        // Beyond the budget: BLOCK006 until the budget changes.
        s.display.slices[0].origin[1] += 0.02 * side;
        s.memory_budget = Some(1e-9);
        s.redraw();
        settle(&mut s);
        let c = s.display.block_cuts.clone().unwrap().0[0].clone();
        assert!(c.faces.is_none());
        assert_eq!(c.problem.as_ref().map(|p| p.code), Some("BLOCK006"));
        assert_eq!(
            s.probe_blocks.cut_problem.as_ref().map(|p| p.code),
            Some("BLOCK006")
        );
        s.redraw();
        assert!(s.probe_blocks.cut_job.is_none() && s.probe_blocks.cut_rest.is_none());
        s.memory_budget = None;
        s.redraw();
        settle(&mut s);
        same(&s).unwrap();

        // Closing stops a cut.
        s.display.slices[0].origin[1] += 0.02 * side;
        s.redraw();
        std::thread::sleep(crate::cut_blocks::REST);
        s.poll_cuts();
        s.close();
        assert!(s.probe_blocks.cut_job.is_none() && s.display.block_cuts.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
