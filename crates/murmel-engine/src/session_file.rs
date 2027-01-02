//! Session files (UI spec, viewer tools: "`session.save`, `session.load`:
//! save or load the session (meshes, camera, display, clip) as JSON").
//!
//! A session file (`*.murmel`, format `murmelcraft.session`) names the
//! mesh by its path and digest (BLAKE3 since 1.15, SHA-256 before) and holds the camera, the display (colour
//! mode, render mode, quality metric and threshold, pick target, the
//! hidden, isolated and selected items and the colours set on items, all
//! by their tree ids), the clip planes (since 1.2), the saved views (named
//! cameras, since format 1.1), the measurements and probes (since 1.3),
//! the field shown and each field's style (since 1.4), the slices,
//! iso-surfaces and the mesh's look beside them (since 1.5), the
//! vector arrows (since 1.6), the regions of interest (since 1.7; their
//! flat cut since 1.8), the streamlines (since 1.9), the derived fields
//! as recipes, computed again on loading (since 1.11), the spray
//! parcels shown, their file read again on loading (since 1.12), the time
//! series walked and the step shown (since 1.13), the fields of your
//! formulas beside the derived ones (since 1.14), the mesh's BLAKE3
//! hash in place of its SHA-256 (since 1.15), whether an overview's
//! block boxes show (since 1.16), the colour range over every step of a
//! series (range `steps`, since 1.17), the category field and the
//! exploded view (since 1.18), the statistics, vortex and
//! intensity quantities of derived fields (since 1.19), the injector
//! devices shown, their file read again on loading (since 1.20), the
//! colours the patches started from and the patches whose colour is
//! switched off (since 1.21), the case geometry's eye and look apart
//! from the results (since 1.22; an older file's hidden `mesh` hides the
//! geometry only), the look see-through, the geometry's opacity and
//! the opacity of each result (since 1.23), the surface values (since
//! 1.24), the geometries added beside the case's, their files read
//! again on loading (since 1.25), what each clip plane cuts and the
//! cutouts (since 1.26), the datum surfaces (since 1.27), the schlieren
//! image and the density quantities of derived fields (since 1.28), the
//! schlieren image along the line of sight (since 1.29), whether the
//! plane handles and their outline are hidden (since 1.30), the chats
//! (since 1.31), the render settings and the items' own materials
//! (since 1.34), the sun, shadows and ambient occlusion (since 1.35), smooth shading
//! and its crease angle (since 1.36), the up direction and the floor (since
//! 1.37), scenery and scale factors among the added geometries (since 1.38), the
//! units chosen for now (since 1.55), the SPH particles shown, with or without a mesh (since 1.39; as the
//! liquid's surface and with a section since 1.40), the resolution the
//! faces of a STEP file are cut at (since 1.41), the openings marked on
//! it and whether its flow space is shown (since 1.42), the parts of an
//! assembly, their gaps and the names of its spaces (since 1.43), the open
//! blocking of the Blocking editor with its look and pick filter (since
//! 1.44), the unit said of a surface model's numbers (since 1.45), the
//! colour mode surface values took the place of (since 1.46), the inside
//! colours (since 1.47), the surface of the volume mesh (since 1.48), the
//! ride along a streamline with its stops (since 1.49), the object in
//! front of it, its own file read again on loading (since 1.50), and its readout (1.51), the
//! flight paths of your own (since 1.52), their shapes and where
//! they look (since 1.53), the ways a recorded one looks (since 1.54), the
//! liquid of a two-phase result (since 1.56), the fluid and the thin liquid
//! of SPH particles (since 1.57), what bends the light in a material and the
//! material of SPH particles (since 1.58), a sky of your own (since
//! 1.59), flames, smoke and fog (since 1.60), the user's mesh colours and the view cube placement. Loading puts all of it back; the colours and the
//! view cube apply to the session only and are not written to
//! `settings.toml` (decided 2026-11-24).
//!
//! The mesh path is kept twice: relative to the session file's folder, so
//! a case folder that moves as a whole still opens, and absolute, for a
//! session file moved on its own. Loading tries the relative one first.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use murmel_mesh::Mesh;
use murmel_mesh::step::Resolution;
use murmel_mesh::units::Units;
use serde::{Deserialize, Serialize};

use crate::camera::Camera;
use crate::clip::Clip;
use crate::cube::CubeSettings;
use crate::derive::Made;
use crate::device::DeviceView;
use crate::display::{ColorBy, Explode, Item, PickTarget, RenderMode, SavedView};
use crate::extract::{Iso, MeshLook, Slice};
use crate::field::{FieldChoice, FieldSet, FieldStyle, RangeMode};
use crate::glyph::Arrows;
use crate::measure::{Measurement, Probe};
use crate::mesh_surface::MeshSurface;
use crate::parcel::ParcelView;
use crate::quality::Metric;
use crate::region::Region;
use crate::session::Session;
use crate::stream::Stream;
use crate::theme::{MeshColors, Rgb, Tokens};

pub const SESSION_FORMAT: &str = "murmelcraft.session";
pub const SESSION_VERSION: &str = "1.60";
/// The extension of session files (JSON inside).
pub const EXTENSION: &str = "murmel";

/// The time series a session walks (1.13): its manifest or folder, kept
/// twice as the mesh is, the step shown and the player's rate and loop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeriesRef {
    pub path: PathBuf,
    pub absolute: PathBuf,
    pub step: u64,
    pub rate: f64,
    #[serde(rename = "loop")]
    pub looping: bool,
}

/// The blocking open in the Blocking editor (1.32): its topology file,
/// kept twice as the mesh is, its look and what a click picks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockingRef {
    pub path: PathBuf,
    pub absolute: PathBuf,
    pub look: crate::blocking::Look,
    pub filter: crate::blocking::Filter,
}

/// The mesh a session shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeshRef {
    /// Relative to the session file's folder when the mesh is on the same
    /// drive, else absolute.
    pub path: PathBuf,
    /// The absolute path when the session was saved.
    pub absolute: PathBuf,
    /// `OpenMesh::digest` when the session was saved, under the name of
    /// its hash: `blake3` since 1.15; `sha256` before, and since then
    /// for a mesh whose evidence recorded SHA-256.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blake3: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// The resolution the faces of a STEP file were cut at (1.41), when
    /// that is not the normal one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<Resolution>,
    /// The unit you said the numbers of a surface model are in (1.45).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<Units>,
    /// The openings marked on a part of a STEP file (1.42).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_space: Option<FlowRef>,
}

/// The flow space of a CAD part, as a session keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlowRef {
    /// The choices, as the flow space file (`koflcraft.flow-space`) holds
    /// them.
    pub choices: String,
    /// The flow space is shown, not the part.
    pub used: bool,
}

impl MeshRef {
    /// The digest saved and its hash; BLAKE3 when both are there.
    pub fn digest(&self) -> Option<(murmel_mesh::FileHash, &str)> {
        use murmel_mesh::FileHash;
        match (&self.blake3, &self.sha256) {
            (Some(d), _) => Some((FileHash::Blake3, d)),
            (None, Some(d)) => Some((FileHash::Sha256, d)),
            (None, None) => None,
        }
    }
}

/// What the viewport shows, by item ids.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplayState {
    pub color_by: ColorBy,
    /// The colour mode surface values took the place of (1.46).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_before: Option<ColorBy>,
    pub render_mode: RenderMode,
    pub metric: Metric,
    pub threshold: Option<f64>,
    pub pick: PickTarget,
    pub hidden: Vec<String>,
    pub isolated: Vec<String>,
    pub selection: Vec<String>,
    /// Colours set on items (`display.set_color`), by item id.
    pub colors: BTreeMap<String, Rgb>,
    /// The colours the patches started from (`Display::patch_colors`),
    /// by item id (1.21); without them the patches start as when the
    /// mesh opens.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub patch_colors: BTreeMap<String, Rgb>,
    /// The patches whose colour is switched off (1.21).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub color_off: Vec<String>,
    /// Which surfaces show an inside colour, and the choices for single
    /// items (1.47); an older file starts them as a new session does.
    #[serde(default, skip_serializing_if = "SidesState::is_default")]
    pub sides: SidesState,
    /// The one clip plane of format 1.0 and 1.1; read, never written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip: Option<Clip>,
    /// The clip planes, in order (1.2).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<Clip>,
    /// Distances and angles, in order (1.3).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub measurements: Vec<Measurement>,
    /// Probes, in order (1.3).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub probes: Vec<Probe>,
    /// The field colour mode field shows (1.4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<FieldChoice>,
    /// How each field is drawn, by field name (1.4).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub field_styles: BTreeMap<String, FieldStyle>,
    /// Slices and series of slices, in order (1.5).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub slices: Vec<Slice>,
    /// Iso-surfaces, in order (1.5).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub isos: Vec<Iso>,
    /// The look the geometry takes when results first show (1.5; until
    /// 1.22 the mesh's look while they show).
    #[serde(default = "outline", skip_serializing_if = "is_outline")]
    pub mesh_look: MeshLook,
    /// The case geometry's eye and look (1.22); an older file starts it
    /// as a new mesh does, which draws it as that file did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry: Option<crate::geometry::Geometry>,
    /// The surface of the volume mesh (1.48); an older file shows the
    /// mesh.
    #[serde(default, skip_serializing_if = "MeshSurface::is_default")]
    pub mesh_surface: MeshSurface,
    /// The opacity of results drawn see-through, by item id (1.23).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub opacity: BTreeMap<String, f32>,
    /// The materials set on items apart from the look, by item id
    /// (1.34).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub materials: BTreeMap<String, crate::look::Material>,
    /// The vector arrows (1.6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrows: Option<Arrows>,
    /// Regions of interest, in order (1.7).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<Region>,
    /// Sets of streamlines, in order (1.9).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub streams: Vec<Stream>,
    /// The ride along a streamline and its stops (1.49).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ride: Option<crate::ride::Ride>,
    /// Flight paths of your own, in order (1.52).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<crate::route::Route>,
    /// The file of the ride's object where it lay when saved; the ride
    /// has it relative to the session file's folder (1.50).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ride_object_absolute: Option<PathBuf>,
    /// Surface values, in order (1.24).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<crate::surface_values::SurfaceValues>,
    /// The geometries added beside the case's, in order (1.25): their
    /// paths relative to the session file's folder, the absolute ones
    /// beside, in the same order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<crate::geometry::Added>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added_absolute: Vec<PathBuf>,
    /// The cutouts, in order (1.26).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cutouts: Vec<crate::cutout::Cutout>,
    /// The datum surfaces, in order (1.27).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub datums: Vec<crate::datum::Datum>,
    /// The schlieren image and the colouring it took the place of
    /// (1.28); its field is among the derived ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schlieren: Option<crate::schlieren::Schlieren>,
    /// The liquid of a two-phase result (1.56).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub liquid: Option<crate::liquid::Liquid>,
    /// Flames, smoke and fog (1.60).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gas: Option<crate::gas::Gas>,
    /// The spray parcels shown (1.12): their path relative to the
    /// session file's folder (as the mesh's), the absolute one beside.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parcels: Option<ParcelView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parcels_absolute: Option<PathBuf>,
    /// The injector devices shown (1.20): their path relative to the
    /// session file's folder, the absolute one beside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub devices: Option<DeviceView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub devices_absolute: Option<PathBuf>,
    /// Whether the boxes of an overview's blocks show (1.16).
    #[serde(skip_serializing_if = "is_false")]
    pub show_blocks: bool,
    /// Whether the plane handles and their outline are hidden (1.30).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_handles: bool,
    /// The cell field colour mode category shows (1.18).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// The exploded view (1.18).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explode: Option<Explode>,
}

/// [`crate::sides::Sides`], by item ids.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SidesState {
    pub on: bool,
    pub mesh: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub inside: BTreeMap<String, Rgb>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub swapped: Vec<String>,
}

impl Default for SidesState {
    fn default() -> Self {
        let s = crate::sides::Sides::default();
        SidesState {
            on: s.on,
            mesh: s.mesh,
            inside: BTreeMap::new(),
            swapped: Vec::new(),
        }
    }
}

impl SidesState {
    fn is_default(&self) -> bool {
        *self == SidesState::default()
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A file without `mesh_look` meant the outline (written only when not);
/// the look see-through and its default came with 1.23.
fn outline() -> MeshLook {
    MeshLook::Outline
}

fn is_outline(l: &MeshLook) -> bool {
    *l == MeshLook::Outline
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionFile {
    pub format: String,
    pub format_version: String,
    #[serde(default)]
    pub mesh: Option<MeshRef>,
    pub camera: Camera,
    #[serde(default)]
    pub display: DisplayState,
    /// The user's mesh colours when the session was saved.
    #[serde(default)]
    pub colors: MeshColors,
    #[serde(default)]
    pub view_cube: CubeSettings,
    /// The saved views of the mesh, in the order they were saved (1.1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<SavedView>,
    /// The derived fields, as recipes (1.11), and the fields of your
    /// formulas (1.14), each after the fields it reads; loading computes
    /// them again before the display returns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub derived: Vec<Made>,
    /// The time series walked (1.13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<SeriesRef>,
    /// The chats with an assistant (1.31): what you wrote, the answers
    /// and each tool call with its result; never a key or a picture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chats: Vec<murmel_chat::Chat>,
    /// The render settings (1.34); a file without them leaves the look
    /// as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<crate::look::Look>,
    /// The file of a sky of your own (1.59), relative to the session
    /// file's folder, the absolute path beside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sky: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sky_absolute: Option<PathBuf>,
    /// The units chosen on the colour bars (1.55), by quantity; without
    /// them values show in your default units.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub units: crate::shown_units::Chosen,
    /// The SPH particles shown (1.39), with or without a mesh: their path
    /// relative to the session file's folder, the absolute one beside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub particles: Option<crate::particles::ParticleView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub particles_absolute: Option<PathBuf>,
    /// The blocking open in the Blocking editor (1.32).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocking: Option<BlockingRef>,
}

/// `path` made absolute from the working folder, without touching the
/// disk (`std::path::absolute`), and with `.` and `..` folded.
pub fn absolute(path: &Path) -> PathBuf {
    let p = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// `to` relative to the folder `from` (both absolute and folded); `None`
/// when they share no root (another drive on Windows).
pub fn relative(from: &Path, to: &Path) -> Option<PathBuf> {
    let f: Vec<Component> = from.components().collect();
    let t: Vec<Component> = to.components().collect();
    if f.first() != t.first() {
        return None;
    }
    let common = f.iter().zip(&t).take_while(|(a, b)| a == b).count();
    let mut out = PathBuf::new();
    for _ in common..f.len() {
        out.push("..");
    }
    for c in &t[common..] {
        out.push(c);
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    Some(out)
}

/// A session file that cannot be used, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused(pub String);

impl SessionFile {
    /// The state of `s`, to be written at `file`.
    pub fn of(s: &Session, file: &Path) -> SessionFile {
        let dir = absolute(file)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let mesh = s.mesh.as_ref().map(|m| {
            let abs = absolute(&m.path);
            let (blake3, sha256) = match m.hash {
                murmel_mesh::FileHash::Blake3 => (Some(m.digest.clone()), None),
                murmel_mesh::FileHash::Sha256 => (None, Some(m.digest.clone())),
            };
            MeshRef {
                path: relative(&dir, &abs).unwrap_or_else(|| abs.clone()),
                absolute: abs,
                blake3,
                sha256,
                resolution: m.mesh.step.as_ref().and_then(|x| x.resolution.unusual()),
                unit: m.unit_set,
                flow_space: s.flow_kept(),
            }
        });
        let d = &s.display;
        let ids = |items: &mut dyn Iterator<Item = &Item>| -> Vec<String> {
            items.map(|i| i.id(s.mesh_or_empty())).collect()
        };
        let by_id = |colors: &BTreeMap<Item, Rgb>| -> BTreeMap<String, Rgb> {
            colors
                .iter()
                .map(|(i, c)| (i.id(s.mesh_or_empty()), *c))
                .collect()
        };
        let colors = by_id(&d.colors);
        SessionFile {
            format: SESSION_FORMAT.into(),
            format_version: SESSION_VERSION.into(),
            mesh,
            camera: s.own_camera().clone(),
            display: DisplayState {
                color_by: d.color_by,
                color_before: d.color_before,
                render_mode: d.render_mode,
                metric: d.metric,
                threshold: d.threshold,
                pick: d.pick,
                hidden: ids(&mut d.hidden.iter()),
                isolated: ids(&mut d.isolated.iter()),
                selection: ids(&mut d.selection.iter()),
                colors,
                patch_colors: by_id(&d.patch_colors),
                color_off: ids(&mut d.color_off.iter()),
                sides: SidesState {
                    on: d.sides.on,
                    mesh: d.sides.mesh,
                    inside: by_id(&d.sides.inside),
                    swapped: ids(&mut d.sides.swapped.iter()),
                },
                clip: None,
                clips: d.clips.clone(),
                measurements: if s.mesh.is_some() {
                    d.measurements.clone()
                } else {
                    Vec::new()
                },
                probes: if s.mesh.is_some() {
                    d.probes.clone()
                } else {
                    Vec::new()
                },
                field: d.field.clone(),
                category: d.category.clone(),
                explode: d.explode.clone(),
                field_styles: d.field_styles.clone(),
                slices: if s.mesh.is_some() {
                    d.slices.clone()
                } else {
                    Vec::new()
                },
                isos: if s.mesh.is_some() {
                    d.isos.clone()
                } else {
                    Vec::new()
                },
                mesh_look: d.mesh_look,
                geometry: s.mesh.is_some().then_some(d.geometry),
                mesh_surface: d.mesh_surface,
                opacity: d
                    .opacity
                    .iter()
                    .map(|(i, a)| (i.id(s.mesh_or_empty()), *a))
                    .collect(),
                materials: d
                    .materials
                    .iter()
                    .map(|(i, a)| (i.id(s.mesh_or_empty()), *a))
                    .collect(),
                show_blocks: d.show_blocks,
                hide_handles: d.hide_handles,
                arrows: if s.mesh.is_some() {
                    d.arrows.clone()
                } else {
                    None
                },
                regions: if s.mesh.is_some() {
                    d.regions.clone()
                } else {
                    Vec::new()
                },
                streams: if s.mesh.is_some() {
                    d.streams.clone()
                } else {
                    Vec::new()
                },
                ride: d
                    .ride
                    .clone()
                    .filter(|r| {
                        let own = matches!(r.track, crate::ride::Track::Route { .. });
                        own || s.mesh.is_some()
                    })
                    .map(|mut r| {
                        if let Some(o) = &mut r.object.own {
                            let abs = absolute(&o.path);
                            o.path = relative(&dir, &abs).unwrap_or(abs);
                        }
                        r
                    }),
                routes: d.routes.clone(),
                ride_object_absolute: d
                    .ride
                    .as_ref()
                    .filter(|_| s.mesh.is_some())
                    .and_then(|r| r.object.own.as_ref())
                    .map(|o| absolute(&o.path)),
                surfaces: if s.mesh.is_some() {
                    d.surfaces.clone()
                } else {
                    Vec::new()
                },
                parcels: d.parcels.clone().map(|v| {
                    let abs = absolute(&v.path);
                    ParcelView {
                        path: relative(&dir, &abs).unwrap_or(abs),
                        ..v
                    }
                }),
                parcels_absolute: d.parcels.as_ref().map(|v| absolute(&v.path)),
                devices: d.devices.clone().map(|v| {
                    let abs = absolute(&v.path);
                    DeviceView {
                        path: relative(&dir, &abs).unwrap_or(abs),
                        ..v
                    }
                }),
                devices_absolute: d.devices.as_ref().map(|v| absolute(&v.path)),
                added: d
                    .added
                    .iter()
                    .map(|g| {
                        let abs = absolute(&g.path);
                        crate::geometry::Added {
                            path: relative(&dir, &abs).unwrap_or(abs),
                            shape: None,
                            ..g.clone()
                        }
                    })
                    .collect(),
                added_absolute: d.added.iter().map(|g| absolute(&g.path)).collect(),
                cutouts: d.cutouts.clone(),
                datums: if s.mesh.is_some() {
                    d.datums.clone()
                } else {
                    Vec::new()
                },
                schlieren: d.schlieren.clone().filter(|_| s.mesh.is_some()),
                liquid: d.liquid.clone().filter(|_| s.mesh.is_some()),
                gas: d.gas.clone().filter(|_| s.mesh.is_some()),
            },
            colors: s.colors.clone(),
            view_cube: s.view_cube.clone(),
            views: d.views.clone(),
            derived: s.fields().map(|f| f.made().to_vec()).unwrap_or_default(),
            series: s.series.as_ref().map(|r| {
                let abs = absolute(&r.path);
                SeriesRef {
                    path: relative(&dir, &abs).unwrap_or_else(|| abs.clone()),
                    absolute: abs,
                    step: r.entry().step,
                    rate: r.playback.rate,
                    looping: r.playback.looping,
                }
            }),
            chats: s.chat.chats.clone(),
            look: (s.look != crate::look::Look::default()).then_some(s.look),
            sky: s.sky.as_ref().map(|k| {
                let abs = absolute(&k.path);
                relative(&dir, &abs).unwrap_or(abs)
            }),
            sky_absolute: s.sky.as_ref().map(|k| absolute(&k.path)),
            units: s.units.now.clone(),
            particles: s.particles.as_ref().map(|p| {
                let abs = absolute(&p.view().path);
                crate::particles::ParticleView {
                    path: relative(&dir, &abs).unwrap_or(abs),
                    ..p.view().clone()
                }
            }),
            particles_absolute: s.particles.as_ref().map(|p| absolute(&p.view().path)),
            blocking: s
                .blocking
                .as_ref()
                .map(|b| {
                    let abs = absolute(&b.path);
                    BlockingRef {
                        path: relative(&dir, &abs).unwrap_or_else(|| abs.clone()),
                        absolute: abs,
                        look: b.look,
                        filter: b.filter,
                    }
                })
                .or_else(|| {
                    s.flat.as_ref().map(|f| {
                        let abs = absolute(&f.path);
                        BlockingRef {
                            path: relative(&dir, &abs).unwrap_or_else(|| abs.clone()),
                            absolute: abs,
                            look: f.look,
                            filter: Default::default(),
                        }
                    })
                }),
        }
    }

    /// Parse and check a session file's text: the format, finite numbers,
    /// a positive distance, a non-zero clip normal and colours the tokens
    /// take. Nothing of the session changes.
    pub fn parse(text: &str) -> Result<SessionFile, Refused> {
        let probe: serde_json::Value =
            serde_json::from_str(text).map_err(|e| Refused(format!("not JSON: {e}")))?;
        if probe["format"] != SESSION_FORMAT {
            return Err(Refused(format!(
                "not a session file (format is not {SESSION_FORMAT})"
            )));
        }
        let major = |v: &str| v.split('.').next().unwrap_or("").to_string();
        let version = probe["format_version"].as_str().unwrap_or("");
        if major(version) != major(SESSION_VERSION) {
            return Err(Refused(format!(
                "format version {version}; this MurmelCraft reads {SESSION_VERSION}"
            )));
        }
        let mut f: SessionFile =
            serde_json::from_value(probe).map_err(|e| Refused(e.to_string()))?;
        check_camera(&mut f.camera).map_err(|()| {
            Refused("the camera needs finite numbers and a positive distance".into())
        })?;
        for m in &f.derived {
            let checked = match m {
                Made::Quantity(r) => r.reference.as_ref().map_or(Ok(()), |rf| rf.check()),
                Made::Formula(x) => crate::calc::check(x).map_err(|e| e.message()),
                Made::Schlieren(image) => image.check(),
            };
            checked.map_err(|e| Refused(format!("derived field {}: {e}", m.field())))?;
        }
        let mut names = Vec::new();
        for v in &mut f.views {
            let name = crate::display::view_name(&v.name)
                .filter(|n| !names.contains(n))
                .ok_or_else(|| {
                    Refused(format!(
                        "saved view name {:?} is empty, too long or given twice",
                        v.name
                    ))
                })?;
            check_camera(&mut v.camera).map_err(|()| {
                Refused(format!(
                    "saved view {name:?}: the camera needs finite numbers and a positive distance"
                ))
            })?;
            v.name = name.clone();
            names.push(name);
        }
        // A 1.0 or 1.1 file names one plane.
        if let Some(c) = f.display.clip.take() {
            f.display.clips.insert(0, c);
        }
        for clip in &mut f.display.clips {
            if !clip.origin.iter().all(|v| v.is_finite()) {
                return Err(Refused("the clip origin needs finite numbers".into()));
            }
            clip.normal = crate::clip::unit(clip.normal)
                .ok_or_else(|| Refused("the clip normal must not be zero".into()))?;
        }
        let mut numbers = Vec::new();
        for m in &f.display.measurements {
            if let Some(why) = m.problem() {
                return Err(Refused(format!("measure:{}: {why}", m.n)));
            }
            if m.n == 0 || numbers.contains(&m.n) {
                return Err(Refused(format!(
                    "measure:{} is numbered 0 or given twice",
                    m.n
                )));
            }
            numbers.push(m.n);
        }
        numbers.clear();
        for p in &f.display.probes {
            let name_ok = p
                .name
                .as_ref()
                .is_none_or(|n| crate::display::view_name(n).as_deref() == Some(n.as_str()));
            if !p.at.is_finite() || !name_ok || p.n == 0 || numbers.contains(&p.n) {
                return Err(Refused(format!(
                    "probe:{} needs finite coordinates, a number given once and a valid name",
                    p.n
                )));
            }
            numbers.push(p.n);
        }
        for (name, st) in &f.display.field_styles {
            let fixed_ok = match st.range {
                RangeMode::Fixed { min, max } => min.is_finite() && max.is_finite() && min < max,
                _ => true,
            };
            let ok = (crate::field::MIN_BANDS..=crate::field::MAX_BANDS).contains(&st.bands)
                && (1..=crate::field::MAX_LINES).contains(&st.line_count)
                && st
                    .map
                    .as_deref()
                    .is_none_or(|m| crate::colormap::get(m).is_some())
                && fixed_ok;
            if !ok {
                return Err(Refused(format!(
                    "the style of field {name}: bands 2 to 64, lines 1 to 64, a known colour map and a fixed range with finite min < max"
                )));
            }
        }
        if f.display.slices.len() > crate::extract::MAX_SLICES
            || f.display.isos.len() > crate::extract::MAX_ISOS
        {
            return Err(Refused(format!(
                "at most {} slices and {} iso-surfaces",
                crate::extract::MAX_SLICES,
                crate::extract::MAX_ISOS
            )));
        }
        for (k, sl) in f.display.slices.iter_mut().enumerate() {
            let series_ok = (1..=crate::extract::MAX_SERIES).contains(&sl.count)
                && sl.spacing.is_finite()
                && sl.spacing >= 0.0
                && (sl.count == 1 || sl.spacing > 0.0);
            let normal = crate::clip::unit(sl.normal);
            match normal {
                Some(n) if sl.origin.iter().all(|v| v.is_finite()) && series_ok => sl.normal = n,
                _ => {
                    return Err(Refused(format!(
                        "slice:{}: a finite origin, a non-zero normal, 1 to {} planes and a positive spacing between them",
                        k + 1,
                        crate::extract::MAX_SERIES
                    )));
                }
            }
        }
        for (k, iso) in f.display.isos.iter().enumerate() {
            if !iso.value.is_finite() || iso.field.name.is_empty() {
                return Err(Refused(format!(
                    "iso:{}: a field and a finite value",
                    k + 1
                )));
            }
        }
        if let Some(a) = &f.display.arrows
            && (a.field.is_empty()
                || !(crate::glyph::MIN_DENSITY..=crate::glyph::MAX_DENSITY).contains(&a.density)
                || !(a.scale.is_finite() && a.scale > 0.0 && a.scale <= crate::glyph::MAX_SCALE))
        {
            return Err(Refused(format!(
                "arrows: a field, a density of {} to {} and a scale above 0 up to {}",
                crate::glyph::MIN_DENSITY,
                crate::glyph::MAX_DENSITY,
                crate::glyph::MAX_SCALE
            )));
        }
        if let Some(v) = &f.display.parcels
            && !(v.scale.is_finite() && v.scale > 0.0 && v.scale <= crate::parcel::MAX_SCALE)
        {
            return Err(Refused(format!(
                "parcels: a scale above 0 up to {}",
                crate::parcel::MAX_SCALE
            )));
        }
        if f.particles.as_ref().is_some_and(|v| !v.valid()) {
            return Err(Refused(format!(
                "particles: a scale above 0 up to {}, and a slab with a unit normal and a thickness above 0",
                crate::particles::MAX_SCALE
            )));
        }
        if let Some(r) = &f.series
            && !(r.rate.is_finite()
                && (crate::series::MIN_RATE..=crate::series::MAX_RATE).contains(&r.rate))
        {
            return Err(Refused(format!(
                "series: a rate of {} to {} steps a second",
                crate::series::MIN_RATE,
                crate::series::MAX_RATE
            )));
        }
        if f.display.streams.len() > crate::stream::MAX_STREAMS {
            return Err(Refused(format!(
                "at most {} streamline sets",
                crate::stream::MAX_STREAMS
            )));
        }
        for (k, st) in f.display.streams.iter().enumerate() {
            if let Some(why) = st.problem_alone() {
                return Err(Refused(format!("stream:{}: {why}", k + 1)));
            }
        }
        if f.display.routes.len() > crate::route::MAX_ROUTES {
            return Err(Refused(format!(
                "at most {} flight paths",
                crate::route::MAX_ROUTES
            )));
        }
        for (k, r) in f.display.routes.iter_mut().enumerate() {
            r.settle();
            if let Some(why) = r.problem() {
                return Err(Refused(format!("route:{}: {why}", k + 1)));
            }
        }
        if let Some(r) = &mut f.display.ride {
            if let Some(why) = r.problem() {
                return Err(Refused(format!("ride: {why}")));
            }
            r.sort();
        }
        if f.display.regions.len() > crate::region::MAX_REGIONS {
            return Err(Refused(format!(
                "at most {} regions",
                crate::region::MAX_REGIONS
            )));
        }
        for (k, r) in f.display.regions.iter_mut().enumerate() {
            if let crate::region::Shape::Slab { normal, .. } = &mut r.shape
                && let Some(n) = crate::clip::unit(*normal)
            {
                *normal = n;
            }
            if let Some(why) = r.problem_alone() {
                return Err(Refused(format!("region:{}: {why}", k + 1)));
            }
        }
        if let Some(t) = f.display.threshold
            && !t.is_finite()
        {
            return Err(Refused("the quality threshold must be finite".into()));
        }
        let v = &f.view_cube;
        if !(0.0..=crate::cube::MAX_DISTANCE).contains(&v.distance_px)
            || v.position.is_some_and(|p| !p.iter().all(|x| x.is_finite()))
        {
            return Err(Refused("the view cube settings are out of range".into()));
        }
        Tokens::builtin()
            .and_then(|t| t.with_colors(&f.colors))
            .map_err(|e| Refused(format!("colours: {e}")))?;
        Ok(f)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default() + "\n"
    }

    /// The parcel file to read: relative to `file`'s folder if that
    /// exists, else the absolute path saved.
    pub fn parcels_path(&self, file: &Path) -> Option<PathBuf> {
        let v = self.display.parcels.as_ref()?;
        let dir = absolute(file).parent().map(Path::to_path_buf)?;
        let rel = absolute(&dir.join(&v.path));
        let abs = self.display.parcels_absolute.clone();
        Some(match abs {
            Some(a) if !rel.exists() && a.exists() => a,
            _ => rel,
        })
    }

    /// The file of the sky to read: relative to `file`'s folder if that
    /// exists, else the absolute path saved.
    pub fn sky_path(&self, file: &Path) -> Option<PathBuf> {
        let dir = absolute(file).parent().map(Path::to_path_buf)?;
        let rel = absolute(&dir.join(self.sky.as_ref()?));
        Some(match self.sky_absolute.clone() {
            Some(a) if !rel.exists() && a.exists() => a,
            _ => rel,
        })
    }

    /// The particle file to read: relative to `file`'s folder if that
    /// exists, else the absolute path saved.
    pub fn particles_path(&self, file: &Path) -> Option<PathBuf> {
        let v = self.particles.as_ref()?;
        let dir = absolute(file).parent().map(Path::to_path_buf)?;
        let rel = absolute(&dir.join(&v.path));
        Some(match self.particles_absolute.clone() {
            Some(a) if !rel.exists() && a.exists() => a,
            _ => rel,
        })
    }

    /// The device file to read: relative to `file`'s folder if that
    /// exists, else the absolute path saved.
    pub fn devices_path(&self, file: &Path) -> Option<PathBuf> {
        let v = self.display.devices.as_ref()?;
        let dir = absolute(file).parent().map(Path::to_path_buf)?;
        let rel = absolute(&dir.join(&v.path));
        let abs = self.display.devices_absolute.clone();
        Some(match abs {
            Some(a) if !rel.exists() && a.exists() => a,
            _ => rel,
        })
    }

    /// The files of the added geometries to read, in order: each
    /// relative to `file`'s folder if that exists, else the absolute path
    /// saved.
    pub fn added_paths(&self, file: &Path) -> Vec<PathBuf> {
        let Some(dir) = absolute(file).parent().map(Path::to_path_buf) else {
            return Vec::new();
        };
        self.display
            .added
            .iter()
            .enumerate()
            .map(|(k, g)| {
                let rel = absolute(&dir.join(&g.path));
                match self.display.added_absolute.get(k) {
                    Some(a) if !rel.exists() && a.exists() => a.clone(),
                    _ => rel,
                }
            })
            .collect()
    }

    /// The file of the ride's object: relative to `file`'s folder if that
    /// exists, else the absolute path saved.
    pub fn ride_object_path(&self, file: &Path) -> Option<PathBuf> {
        let own = self.display.ride.as_ref()?.object.own.as_ref()?;
        let dir = absolute(file).parent().map(Path::to_path_buf)?;
        let rel = absolute(&dir.join(&own.path));
        Some(match &self.display.ride_object_absolute {
            Some(a) if !rel.exists() => a.clone(),
            _ => rel,
        })
    }

    /// The series manifest or folder to read: relative to `file`'s folder
    /// if that exists, else the absolute path saved.
    pub fn series_path(&self, file: &Path) -> Option<PathBuf> {
        let r = self.series.as_ref()?;
        let dir = absolute(file).parent().map(Path::to_path_buf)?;
        let rel = absolute(&dir.join(&r.path));
        Some(if rel.exists() || !r.absolute.exists() {
            rel
        } else {
            r.absolute.clone()
        })
    }

    /// The blocking to open: relative to `file`'s folder if that exists,
    /// else the absolute path saved.
    pub fn blocking_path(&self, file: &Path) -> Option<PathBuf> {
        let r = self.blocking.as_ref()?;
        let dir = absolute(file).parent().map(Path::to_path_buf)?;
        let rel = absolute(&dir.join(&r.path));
        Some(if rel.exists() || !r.absolute.exists() {
            rel
        } else {
            r.absolute.clone()
        })
    }

    /// The mesh file to open: relative to `file`'s folder if that exists,
    /// else the absolute path saved.
    pub fn mesh_path(&self, file: &Path) -> Option<PathBuf> {
        let m = self.mesh.as_ref()?;
        let dir = absolute(file).parent().map(Path::to_path_buf)?;
        let rel = absolute(&dir.join(&m.path));
        Some(if rel.exists() || !m.absolute.exists() {
            rel
        } else {
            m.absolute.clone()
        })
    }
}

/// Check a camera read from a file and clamp its angles into range.
fn check_camera(c: &mut Camera) -> Result<(), ()> {
    let finite = c.target.iter().all(|v| v.is_finite())
        && [c.distance, c.yaw_deg, c.pitch_deg, c.fov_deg, c.roll_deg]
            .iter()
            .all(|v| v.is_finite());
    if !finite || c.distance <= 0.0 {
        return Err(());
    }
    c.pitch_deg = c.pitch_deg.clamp(-90.0, 90.0);
    c.fov_deg = c.fov_deg.clamp(1.0, 120.0);
    Ok(())
}

impl Session {
    /// Put the camera, the display and the settings of `f` back on the
    /// open mesh (the caller opened the right one). Ids the mesh does not
    /// have are skipped and returned. The selection is restored too, and
    /// the journal starts again.
    pub fn restore(&mut self, f: SessionFile) -> Vec<String> {
        let mut missing = Vec::new();
        // Checked by `parse`; the surface is rebuilt once, below.
        if self.colors != f.colors
            && let Ok(t) = Tokens::builtin().and_then(|t| t.with_colors(&f.colors))
        {
            self.tokens = t;
            self.colors = f.colors;
        }
        self.view_cube = f.view_cube;
        self.camera = f.camera;
        if let Some(l) = f.look {
            self.look = l.checked();
        }
        // (the caller put the path to read in place, `SessionFile::sky_path`)
        if let Some(p) = f.sky
            && self.sky.as_ref().is_none_or(|k| k.path != p)
        {
            match crate::sky::Sky::read(&p) {
                Ok(k) => self.sky = Some(std::sync::Arc::new(k)),
                Err(_) => missing.push(format!("sky:{}", p.display())),
            }
        }
        self.without_sky();
        self.units.now = crate::shown_units::checked(&f.units).unwrap_or_default();
        // The derived fields first, so the display finds them.
        for m in f.derived {
            let name = m.field().to_string();
            if let Err(e) = self.make(m) {
                missing.push(format!("derived field {name}: {}", e.message()));
            }
        }
        // The particles, their file read again (the caller put the path
        // to read in place, `SessionFile::particles_path`).
        self.particles = f.particles.and_then(|v| {
            let path = v.path.clone();
            let p = murmel_mesh::particles::Particles::read(&path)
                .and_then(|file| crate::particles::Particles::new(file, v));
            if p.is_err() {
                missing.push(format!("particles:{}", path.display()));
            }
            p.ok()
        });
        self.display.particles_shown = self.particles.as_ref().is_some_and(|p| p.view().enabled);
        // Without a mesh what stands alone comes back (clip planes,
        // cutouts, added geometries, spray files, views).
        let no_fields = FieldSet::default();
        let open = self.mesh.is_some();
        let (mesh, fields): (&Mesh, &FieldSet) = match &self.mesh {
            Some(m) => (&m.mesh, &m.fields),
            None => (crate::session::empty_mesh(), &no_fields),
        };
        let d = &mut self.display;
        let s = f.display;
        d.color_by = s.color_by;
        d.color_before = s.color_before;
        d.render_mode = s.render_mode;
        d.metric = s.metric;
        d.threshold = s.threshold;
        d.pick = s.pick;
        d.hidden.clear();
        d.isolated.clear();
        d.selection.clear();
        d.colors.clear();
        d.materials.clear();
        d.color_off.clear();
        d.clips.clear();
        d.views.clear();
        d.measurements.clear();
        d.probes.clear();
        d.slices.clear();
        d.isos.clear();
        d.arrows = None;
        d.regions.clear();
        d.streams.clear();
        d.stream_traces = None;
        d.parcels = None;
        d.parcel_data = None;
        d.devices = None;
        d.device_data = None;
        d.surfaces.clear();
        d.added.clear();
        d.cutouts.clear();
        d.datums.clear();
        d.schlieren = None;
        d.liquid = None;
        d.gas = None;
        d.mesh_look = s.mesh_look;
        d.geometry = s.geometry.unwrap_or_default();
        d.mesh_surface = s.mesh_surface;
        d.mesh_surface.opacity = crate::geometry::opacity(d.mesh_surface.opacity);
        if d.mesh_surface.shown {
            d.show_mesh_surface(true);
        }
        d.show_blocks = s.show_blocks;
        d.hide_handles = s.hide_handles;
        d.category = s.category;
        d.explode = s.explode;
        let mut find = |id: &String| {
            let i = Item::parse(id, mesh);
            if i.is_none() && !missing.contains(id) {
                missing.push(id.clone());
            }
            i
        };
        d.hidden = s.hidden.iter().filter_map(&mut find).collect();
        // Before 1.22 a hidden mesh hid its cells, and with them every
        // result; now it is the geometry's eye.
        if d.hidden.remove(&Item::Mesh) {
            d.geometry.shown = false;
        }
        d.isolated = s.isolated.iter().filter_map(&mut find).collect();
        for id in &s.selection {
            if let Some(i) = find(id)
                && !d.selection.contains(&i)
            {
                d.selection.push(i);
            }
        }
        d.colors = s
            .colors
            .iter()
            .filter_map(|(id, c)| find(id).map(|i| (i, *c)))
            .collect();
        d.opacity.clear();
        for (id, a) in &s.opacity {
            if let Some(i) = find(id) {
                d.set_opacity(i, *a);
            }
        }
        d.materials = s
            .materials
            .iter()
            .filter_map(|(id, m)| find(id).map(|i| (i, m.checked())))
            .collect();
        // The colours the patches started from when it was saved
        // (the memory may have others by now); a patch the file does
        // not name keeps the one it opened with.
        for (id, c) in &s.patch_colors {
            if let Some(i @ Item::Patch(_)) = find(id) {
                d.patch_colors.insert(i, *c);
            }
        }
        d.color_off = s
            .color_off
            .iter()
            .filter_map(&mut find)
            .filter(|i| matches!(i, Item::Patch(_)))
            .collect();
        d.sides = crate::sides::Sides {
            on: s.sides.on,
            mesh: s.sides.mesh,
            inside: s
                .sides
                .inside
                .iter()
                .filter_map(|(id, c)| find(id).map(|i| (i, *c)))
                .filter(|(i, _)| crate::sides::Sides::takes(*i))
                .collect(),
            swapped: s
                .sides
                .swapped
                .iter()
                .filter_map(&mut find)
                .filter(|&i| crate::sides::Sides::takes(i))
                .collect(),
        };
        d.clips = s.clips;
        // Clip planes the file selects but does not have.
        d.selection.retain(|&i| match i {
            Item::Clip(k) => (k as usize) < d.clips.len(),
            _ => true,
        });
        d.views = f.views;
        d.measurements = s.measurements;
        // A probe whose cell the mesh does not have (it changed since
        // the session was saved) is located again.
        d.probes = s.probes;
        for p in &mut d.probes {
            if p.at.cell.is_none_or(|c| c as usize >= mesh.cell_count()) {
                p.at.cell = crate::measure::locate(mesh, p.at.point);
            }
        }
        d.selection.retain(|&i| match i {
            Item::Measure(n) => d.measurements.iter().any(|x| x.n == n),
            Item::Probe(n) => d.probes.iter().any(|x| x.n == n),
            _ => true,
        });
        // The field shown, if this result has it; the styles of all.
        d.field_styles = s.field_styles;
        d.field_values = None;
        d.field = s.field.filter(|c| {
            let known = fields.get(&c.name).is_some();
            if !known && open {
                missing.push(format!("field:{}", c.name));
            }
            known
        });
        d.slices = s.slices;
        d.isos = s.isos;
        // Iso-surfaces of fields this result does not have go, with
        // their ids (the later ones move up).
        for k in (0..d.isos.len()).rev() {
            let name = d.isos[k].field.name.clone();
            if fields.get(&name).is_none() {
                d.remove_iso(k);
                let id = format!("field:{name}");
                if !missing.contains(&id) {
                    missing.push(id);
                }
            }
        }
        // Arrows of a field this result does not have, or of one
        // without three components, are left out.
        d.arrows = s.arrows.filter(|a| {
            let vector = fields.get(&a.field).is_some_and(|f| f.is_vector());
            if !vector {
                let id = format!("field:{}", a.field);
                if !missing.contains(&id) {
                    missing.push(id);
                }
            }
            vector
        });
        if d.arrows.is_none() {
            d.selection.retain(|&i| i != Item::Arrows);
            d.colors.remove(&Item::Arrows);
        }
        // Regions of a zone or patch this mesh does not have, or of
        // cells beyond its count, go, with their ids.
        d.regions = s.regions;
        for k in (0..d.regions.len()).rev() {
            if d.regions[k].shape.problem(mesh).is_some() {
                d.remove_region(k);
                missing.push(format!("region:{}", k + 1));
            }
        }
        let nr = d.regions.len();
        d.selection.retain(|&i| match i {
            Item::Region(k) => (k as usize) < nr,
            _ => true,
        });
        d.colors.retain(|&i, _| !matches!(i, Item::Region(_)));
        // Streamlines of a field this result does not have (or not a
        // vector), or seeded on a patch this mesh does not have, go
        // with their ids.
        // Surface values keep the patches this mesh has; one left
        // with none goes, with its id.
        d.surfaces = s.surfaces;
        for k in (0..d.surfaces.len()).rev() {
            let gone = d.surfaces[k].missing(mesh);
            if gone.is_empty() {
                continue;
            }
            for name in &gone {
                let id = format!("patch:{name}");
                if !missing.contains(&id) {
                    missing.push(id);
                }
            }
            d.surfaces[k].patches.retain(|n| !gone.contains(n));
            if d.surfaces[k].patches.is_empty() {
                d.remove_surface(k);
                missing.push(format!("surface:{}", k + 1));
            }
        }
        let nst = s.streams.len();
        d.streams = s.streams;
        d.routes = s.routes;
        let paths = d.routes.len();
        // A ride whose set or field is gone goes with it.
        d.ride = s.ride.filter(|r| match &r.track {
            crate::ride::Track::Line { stream, .. } => *stream as usize <= nst,
            crate::ride::Track::Route { route, .. } => *route as usize <= paths,
            crate::ride::Track::Through { field, .. } => {
                fields.get(field).is_some_and(|f| f.is_vector())
            }
        });
        d.selection.retain(|&i| match i {
            Item::Stream(k) => (k as usize) < nst,
            _ => true,
        });
        d.colors.retain(|&i, _| match i {
            Item::Stream(k) => (k as usize) < nst,
            _ => true,
        });
        for k in (0..d.streams.len()).rev() {
            let st = &d.streams[k];
            let vector = fields.get(&st.field).is_some_and(|f| f.is_vector());
            let colour = st
                .color
                .as_ref()
                .is_none_or(|c| fields.get(&c.name).is_some());
            let id = if !vector {
                Some(format!("field:{}", st.field))
            } else if !colour {
                st.color.as_ref().map(|c| format!("field:{}", c.name))
            } else {
                st.seed.problem(mesh).map(|_| format!("stream:{}", k + 1))
            };
            if let Some(id) = id {
                d.remove_stream(k);
                if !missing.contains(&id) {
                    missing.push(id);
                }
            }
        }
        // The parcels, their file read again (the caller put the
        // path to read in place, `SessionFile::parcels_path`).
        if let Some(v) = s.parcels {
            match murmel_mesh::read_parcels(&v.path) {
                Ok(p) => {
                    d.parcel_data = Some(std::sync::Arc::new(p));
                    d.parcels = Some(v);
                }
                Err(_) => missing.push(format!("parcels:{}", v.path.display())),
            }
        }
        if d.parcels.is_none() {
            d.selection.retain(|&i| i != Item::Parcels);
            d.colors.remove(&Item::Parcels);
        }
        // The devices, their file read again (the caller put the
        // path to read in place, `SessionFile::devices_path`).
        if let Some(v) = s.devices {
            match murmel_mesh::read_devices(&v.path) {
                Ok(x) => {
                    d.device_data = Some(std::sync::Arc::new(x));
                    d.devices = Some(v);
                }
                Err(_) => missing.push(format!("devices:{}", v.path.display())),
            }
        }
        if d.devices.is_none() {
            d.selection.retain(|&i| i != Item::Devices);
            d.colors.remove(&Item::Devices);
        }
        // The added geometries, their files read again (the caller
        // put the paths to read in place, `SessionFile::added_paths`);
        // one that cannot be read goes, with its file.
        let na = s.added.len();
        d.selection.retain(|&i| match i {
            Item::Geometry(k) => (k as usize) < na,
            _ => true,
        });
        d.colors.retain(|&i, _| match i {
            Item::Geometry(k) => (k as usize) < na,
            _ => true,
        });
        d.added = s.added;
        for k in (0..d.added.len()).rev() {
            let g = &mut d.added[k];
            g.opacity = crate::geometry::opacity(g.opacity);
            if !crate::geometry::scale_ok(g.scale) {
                g.scale = 1.0;
            }
            if g.read().is_err() {
                missing.push(format!("geometry:{}", g.path.display()));
                d.remove_added(k);
            }
        }
        d.added.truncate(crate::geometry::MAX_ADDED);
        // The cutouts; one that makes no sense goes, with its id.
        d.cutouts = s.cutouts;
        d.cutouts.truncate(crate::cutout::MAX_CUTOUTS);
        for k in (0..d.cutouts.len()).rev() {
            if d.cutouts[k].problem().is_some() {
                d.remove_cutout(k);
                missing.push(format!("cutout:{}", k + 1));
            }
        }
        let nc = d.cutouts.len();
        d.selection.retain(|&i| match i {
            Item::Cutout(k) => (k as usize) < nc,
            _ => true,
        });
        // The datum surfaces; one that makes no sense, or on a
        // geometry that is not there, goes with its id.
        let na = d.added.len();
        d.datums = s.datums;
        d.datums.truncate(crate::datum::MAX_DATUMS);
        for k in (0..d.datums.len()).rev() {
            let x = d.datums[k];
            if x.problem().is_some() || x.added().is_some_and(|a| a >= na) {
                d.remove_datum(k);
                missing.push(format!("datum:{}", k + 1));
            }
        }
        let nd = d.datums.len();
        d.selection.retain(|&i| match i {
            Item::Datum(k) => (k as usize) < nd,
            _ => true,
        });
        // The schlieren image, with the settings its field was made
        // with; without its field it goes.
        let made = self
            .mesh
            .as_ref()
            .and_then(|m| match m.fields.maker(crate::schlieren::FIELD) {
                Some(Made::Schlieren(image)) => Some((**image).clone()),
                _ => None,
            });
        d.schlieren = match (s.schlieren, made) {
            // The line of sight is the display's (its field is the
            // same either way).
            (Some(x), Some(image)) => Some(crate::schlieren::Schlieren {
                image: crate::schlieren::Image {
                    line_of_sight: x.image.line_of_sight,
                    ..image
                },
                ..x
            }),
            (None, Some(image)) => Some(crate::schlieren::Schlieren {
                image,
                before: None,
                projection_before: None,
            }),
            (Some(_), None) => {
                missing.push("schlieren".into());
                None
            }
            (None, None) => None,
        };
        if d.schlieren.is_none() {
            d.selection.retain(|&i| i != Item::Schlieren);
        }
        // The liquid, if the field it is made from is there.
        d.liquid = s.liquid.filter(|l| {
            let there = self
                .mesh
                .as_ref()
                .is_some_and(|m| crate::liquid::check(&m.mesh, &m.fields, &l.field).is_ok());
            if !there {
                missing.push(crate::liquid::LIQUID.into());
            }
            there
        });
        let liquid = d.liquid.is_some();
        // The parts of the gas whose fields are there.
        d.gas = s.gas.and_then(|mut g| {
            for k in crate::gas::Kind::ALL {
                let part = g.part_mut(k);
                let Some(p) = part else { continue };
                let there = self.mesh.as_ref().is_some_and(|m| {
                    crate::gas::usable(&m.fields, &p.field.name, false)
                        && (p.temperature.as_ref())
                            .is_none_or(|t| crate::gas::usable(&m.fields, t, true))
                });
                if !there || p.check().is_err() {
                    missing.push(format!("{}:{}", crate::gas::GAS, k.key()));
                    *part = None;
                }
            }
            let any = g.parts().next().is_some();
            any.then_some(g)
        });
        let gas = d.gas.is_some();
        d.selection.retain(|&i| i != Item::Gas || gas);
        d.selection.retain(|&i| i != Item::Liquid || liquid);
        d.colors.retain(|&i, _| i != Item::Liquid || liquid);
        let (ns, ni) = (d.slices.len(), d.isos.len());
        d.selection.retain(|&i| match i {
            Item::Slice(k) => (k as usize) < ns,
            Item::Iso(k) => (k as usize) < ni,
            _ => true,
        });
        d.colors.retain(|&i, _| match i {
            Item::Iso(k) => (k as usize) < ni,
            Item::Slice(_) => false,
            _ => true,
        });
        let nst = d.streams.len();
        let nsv = d.surfaces.len();
        d.selection.retain(|&i| match i {
            Item::Surface(k) => (k as usize) < nsv,
            _ => true,
        });
        let (arrows, parcels, devices) =
            (d.arrows.is_some(), d.parcels.is_some(), d.devices.is_some());
        d.opacity.retain(|&i, _| match i {
            Item::Slice(k) => (k as usize) < ns,
            Item::Iso(k) => (k as usize) < ni,
            Item::Stream(k) => (k as usize) < nst,
            Item::Surface(k) => (k as usize) < nsv,
            Item::Datum(k) => (k as usize) < nd,
            Item::Arrows => arrows,
            Item::Parcels => parcels,
            Item::Devices => devices,
            Item::Liquid => liquid,
            _ => false,
        });
        if (self.display.color_by == ColorBy::Field && self.display.field.is_none())
            || (self.display.color_by == ColorBy::Category && self.display.category.is_none())
        {
            self.display.color_by = ColorBy::Solid;
        }
        self.journal.clear();
        self.redraw();
        // The file of the ride's object. The ride stays when it is gone,
        // and flies with one of the objects that come with MurmelCraft.
        self.rider_read();
        if self.rider_problem().is_some()
            && let Some(o) = self
                .display
                .ride
                .as_ref()
                .and_then(|r| r.object.own.as_ref())
        {
            missing.push(format!("ride_object:{}", o.path.display()));
        }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a relative path climbs out of the session's folder with
    /// `..` and back down to the mesh, so `dir.join(relative)` is the
    /// mesh again. A path joined without the climb would point inside
    /// the session's folder.
    #[test]
    fn relative_paths() {
        let r = |a: &str, b: &str| relative(Path::new(a), Path::new(b)).unwrap();
        assert_eq!(r("/a/b", "/a/b/c/m.vtu"), PathBuf::from("c/m.vtu"));
        assert_eq!(r("/a/b/s", "/a/c/m.vtu"), PathBuf::from("../../c/m.vtu"));
        assert_eq!(r("/a/b", "/a/b"), PathBuf::from("."));
        assert_eq!(absolute(Path::new("/a/./b/../c")), PathBuf::from("/a/c"));
    }

    /// Invariant: a file of another format, a newer major version, a zero
    /// camera distance, a zero clip normal or arrows out of range is
    /// refused before anything
    /// changes; a session from a different tool would otherwise reset
    /// the view to defaults.
    #[test]
    fn bad_files_are_refused() {
        let ok = SessionFile {
            format: SESSION_FORMAT.into(),
            format_version: SESSION_VERSION.into(),
            mesh: None,
            camera: Camera::default(),
            display: DisplayState::default(),
            colors: MeshColors::default(),
            view_cube: CubeSettings::default(),
            views: vec![SavedView {
                name: "Inlet".into(),
                camera: Camera::default(),
            }],
            derived: vec![
                Made::Quantity(Box::new(crate::derive::Recipe::new(
                    crate::derive::Quantity::Vorticity,
                ))),
                Made::Formula(crate::calc::Formula {
                    name: "speed".into(),
                    formula: "mag(U)".into(),
                    unit: Some("m/s".into()),
                }),
            ],
            series: None,
            chats: vec![murmel_chat::Chat {
                id: 1,
                title: "fit the view".into(),
                entries: vec![murmel_chat::Entry::User {
                    text: "fit the view".into(),
                }],
                ..Default::default()
            }],
            look: Some(crate::look::Look {
                environment: crate::look::Environment::Studio,
                material: crate::look::Preset::Chrome.material(),
                ..Default::default()
            }),
            sky: None,
            sky_absolute: None,
            units: Default::default(),
            particles: None,
            particles_absolute: None,
            blocking: Some(BlockingRef {
                path: "tee/topo.json".into(),
                absolute: "/cases/tee/topo.json".into(),
                look: crate::blocking::Look::default(),
                filter: crate::blocking::Filter::Edges,
            }),
        };
        assert!(SessionFile::parse(&ok.to_json()).is_ok());
        let with = |f: &dyn Fn(&mut serde_json::Value)| {
            let mut v = serde_json::to_value(&ok).unwrap();
            f(&mut v);
            SessionFile::parse(&v.to_string())
        };
        assert!(with(&|v| v["format"] = "murmelcraft.settings".into()).is_err());
        assert!(with(&|v| v["format_version"] = "2.0".into()).is_err());
        assert!(with(&|v| v["format_version"] = "1.3".into()).is_ok());
        for bad in [
            serde_json::json!({"bands": 1}),
            serde_json::json!({"line_count": 99}),
            serde_json::json!({"map": "lava"}),
            serde_json::json!({"range": {"fixed": {"min": 1.0, "max": 1.0}}}),
        ] {
            assert!(
                with(&|v| v["display"]["field_styles"] =
                    serde_json::json!({ "pressure": bad.clone() }))
                .is_err(),
                "{bad}"
            );
        }
        assert!(
            with(&|v| v["display"]["field_styles"] =
                serde_json::json!({"pressure": {"mode": "banded", "range": {"fixed": {"min": 0.0, "max": 2.0}}}}))
            .is_ok()
        );
        // Arrows (1.6): a density of 4 to 200 and a scale in (0, 100].
        let arrows = |extra: serde_json::Value| {
            let mut a = serde_json::json!({"field": "velocity", "enabled": true});
            for (k, x) in extra.as_object().unwrap() {
                a[k] = x.clone();
            }
            with(&|v| v["display"]["arrows"] = a.clone())
        };
        assert!(arrows(serde_json::json!({"density": 40, "scale": 2.5, "in_plane": true})).is_ok());
        for bad in [
            serde_json::json!({"density": 3}),
            serde_json::json!({"density": 201}),
            serde_json::json!({"scale": 0.0}),
            serde_json::json!({"scale": 101.0}),
            serde_json::json!({"field": ""}),
            serde_json::json!({"shape": "cone"}),
        ] {
            assert!(arrows(bad.clone()).is_err(), "{bad}");
        }
        assert!(with(&|v| v["camera"]["distance"] = 0.0.into()).is_err());
        assert!(with(&|v| v["surprise"] = 1.into()).is_err());
        // A derived field with a reference density of 0, or unknown.
        assert!(
            with(&|v| v["derived"] = serde_json::json!([{
                "quantity": "pressure-coefficient",
                "reference": {"density": 0.0, "pressure": 0.0, "velocity": 1.0}
            }]))
            .is_err()
        );
        assert!(
            with(&|v| v["derived"] = serde_json::json!([{"quantity": "vortex-magic"}])).is_err()
        );
        // A formula that cannot be read, or names a quantity's field
        // (1.14); a formula of fields the mesh lacks loads (they are
        // reported missing then).
        for bad in [
            serde_json::json!({"name": "s", "formula": "mag(U"}),
            serde_json::json!({"name": "vorticity", "formula": "1"}),
            serde_json::json!({"name": "s", "formula": "1", "colour": "red"}),
        ] {
            assert!(
                with(&|v| v["derived"] = serde_json::json!([bad.clone()])).is_err(),
                "{bad}"
            );
        }
        assert!(
            with(&|v| v["derived"] =
                serde_json::json!([{"name": "s", "formula": "nothing_here * 2"}]))
            .is_ok()
        );
        assert!(
            with(&|v| v["display"]["clip"] = serde_json::json!({
                "origin": [0, 0, 0], "normal": [0, 0, 0], "mode": "flat", "enabled": true
            }))
            .is_err()
        );
        assert!(with(&|v| v["views"][0]["camera"]["distance"] = (-1.0).into()).is_err());
        assert!(with(&|v| v["views"][0]["name"] = " ".into()).is_err());
        assert!(
            with(&|v| v["views"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!({"name": "Inlet", "camera": Camera::default()})))
            .is_err()
        );
        // A 1.0 file has no views and still loads.
        assert!(
            with(&|v| {
                v["format_version"] = "1.0".into();
                v.as_object_mut().unwrap().remove("views");
            })
            .is_ok()
        );
        assert!(with(&|v| v["colors"]["role"] = serde_json::json!({"lava": "#FF0000"})).is_err());
        assert!(SessionFile::parse("{").is_err());
    }
}
