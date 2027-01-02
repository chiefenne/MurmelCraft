//! What the viewport shows (UI spec, "Display" and "Model tree"): the
//! colouring, the hidden items and the selection. Items are named by ids
//! that tools and the tree share: `mesh`, `zone:<name>`,
//! `kind:<cell type>` and `patch:<name>`, and the picked `cell:<n>` and
//! `face:<n>` (a distinct face of the mesh, interior or boundary).
//!
//! The viewport draws the outside of the cells shown: a hidden patch
//! takes its boundary faces away, a hidden zone or cell type its cells, so
//! the faces of the cells behind them show (hiding the prism layers shows
//! the polyhedral core). The clip plane takes cells away the same way.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use murmel_mesh::{Bounds, CellKind, Mesh, NO_CELL};
use serde::{Deserialize, Serialize};

use crate::camera::Camera;
use crate::clip::Clip;
use crate::extract::{Iso, MeshLook, Slice};
use crate::field::{FieldChoice, FieldStyle, FieldStyles, FieldValues};
use crate::glyph::Arrows;
use crate::measure::{Measurement, Probe};
use crate::quality::{Metric, Quality};
use crate::region::{Region, RegionCells};
use crate::stream::{Stream, Traces};
use crate::theme::{Rgb, Tokens};

/// What gives a boundary face its colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorBy {
    /// One colour for the mesh (decided 2026-11-23 as the default), with
    /// the colours set on zones and patches laid over it.
    #[default]
    Solid,
    Patch,
    Role,
    CellType,
    /// The cell zone of the face's cell (OpenFOAM `cellZones`, the VTU
    /// `region`), on the patch palette.
    Zone,
    /// The cell quality metric `Display::metric`, on the quality ramp.
    Quality,
    /// A field of the results (`Display::field`), on a colour map.
    Field,
    /// The whole-number values of a cell field (`Display::category`,
    /// such as KoflCraft's `BlockId`), one colour of the patch palette
    /// per value.
    Category,
}

impl ColorBy {
    pub const ALL: [ColorBy; 8] = [
        ColorBy::Solid,
        ColorBy::Patch,
        ColorBy::Role,
        ColorBy::CellType,
        ColorBy::Zone,
        ColorBy::Category,
        ColorBy::Quality,
        ColorBy::Field,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ColorBy::Solid => "solid",
            ColorBy::Patch => "patch",
            ColorBy::Role => "role",
            ColorBy::CellType => "cell_type",
            ColorBy::Zone => "zone",
            ColorBy::Quality => "quality",
            ColorBy::Field => "field",
            ColorBy::Category => "category",
        }
    }
}

/// How faces and edges are drawn (UI spec, Display: keys 1 to 4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderMode {
    #[default]
    ShadedEdges,
    Shaded,
    /// Every edge, no faces.
    Wireframe,
    /// Only the feature edges, no faces: creases, patch borders and open
    /// borders.
    FeatureEdges,
}

impl RenderMode {
    pub const ALL: [RenderMode; 4] = [
        RenderMode::ShadedEdges,
        RenderMode::Shaded,
        RenderMode::Wireframe,
        RenderMode::FeatureEdges,
    ];

    pub fn key(self) -> &'static str {
        match self {
            RenderMode::ShadedEdges => "shaded_edges",
            RenderMode::Shaded => "shaded",
            RenderMode::Wireframe => "wireframe",
            RenderMode::FeatureEdges => "feature_edges",
        }
    }

    pub fn faces(self) -> bool {
        matches!(self, RenderMode::ShadedEdges | RenderMode::Shaded)
    }

    pub fn edges(self) -> bool {
        self != RenderMode::Shaded
    }
}

/// One item of the model tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    Mesh,
    Zone(u32),
    Kind(CellKind),
    Patch(u32),
    /// A volume cell, by index.
    Cell(u32),
    /// A distinct face (`Mesh::face_owner` index).
    Face(u32),
    /// A clip plane, by index into `Display::clips`; its id counts from
    /// one (`clip:1` is the first plane).
    Clip(u32),
    /// A distance or an angle, by its number (`measure:<n>`).
    Measure(u32),
    /// A probe, by its number (`probe:<n>`).
    Probe(u32),
    /// A slice or a series of slices, by index into `Display::slices`;
    /// its id counts from one (`slice:1`).
    Slice(u32),
    /// An iso-surface, by index into `Display::isos` (`iso:1`).
    Iso(u32),
    /// The vector arrows (`arrows`), when `Display::arrows` is set.
    Arrows,
    /// A region of interest, by index into `Display::regions`; its id
    /// counts from one (`region:1`).
    Region(u32),
    /// A set of streamlines, by index into `Display::streams`
    /// (`stream:1`).
    Stream(u32),
    /// The spray parcels (`parcels`), when `Display::parcels` is set.
    Parcels,
    /// The injector devices (`devices`), when `Display::devices` is set.
    Devices,
    /// Surface values, by index into `Display::surfaces` (`surface:1`).
    Surface(u32),
    /// A geometry added beside the case's, by index into
    /// `Display::added` (`geometry:1`; the case's is `geometry:case`).
    Geometry(u32),
    /// A cutout, by index into `Display::cutouts` (`cutout:1`).
    Cutout(u32),
    /// A datum surface, by index into `Display::datums` (`datum:1`).
    Datum(u32),
    /// The boxes of the blocks of a mesh open as an overview (`blocks`),
    /// when `Display::block_boxes` is set.
    Blocks,
    /// The schlieren image (`schlieren`), when `Display::schlieren` is
    /// set.
    Schlieren,
    /// The surface of the volume mesh ([`crate::mesh_surface`],
    /// `geometry:surface`).
    MeshSurface,
    /// The liquid of a two-phase result (`liquid`), when
    /// `Display::liquid` is set.
    Liquid,
    /// Flames, smoke and fog (`gas`), when `Display::gas` is set.
    Gas,
}

impl Item {
    /// The item's id, for tools and the tree.
    pub fn id(self, mesh: &Mesh) -> String {
        match self {
            Item::Mesh => "mesh".into(),
            Item::MeshSurface => format!("geometry:{}", crate::mesh_surface::SURFACE),
            Item::Zone(z) => format!(
                "zone:{}",
                mesh.zones.get(z as usize).map_or("?", String::as_str)
            ),
            Item::Kind(k) => format!("kind:{}", k.name()),
            Item::Patch(p) => format!(
                "patch:{}",
                mesh.patches
                    .get(p as usize)
                    .map_or("?", |p| p.name.as_str())
            ),
            Item::Cell(c) => format!("cell:{c}"),
            Item::Face(f) => format!("face:{f}"),
            Item::Clip(i) => format!("clip:{}", i + 1),
            Item::Measure(n) => format!("measure:{n}"),
            Item::Probe(n) => format!("probe:{n}"),
            Item::Slice(i) => format!("slice:{}", i + 1),
            Item::Iso(i) => format!("iso:{}", i + 1),
            Item::Arrows => "arrows".into(),
            Item::Region(i) => format!("region:{}", i + 1),
            Item::Stream(i) => format!("stream:{}", i + 1),
            Item::Parcels => "parcels".into(),
            Item::Devices => "devices".into(),
            Item::Blocks => "blocks".into(),
            Item::Schlieren => "schlieren".into(),
            Item::Liquid => crate::liquid::LIQUID.into(),
            Item::Gas => crate::gas::GAS.into(),
            Item::Surface(i) => format!("surface:{}", i + 1),
            Item::Geometry(i) => format!("geometry:{}", i + 1),
            Item::Cutout(i) => format!("cutout:{}", i + 1),
            Item::Datum(i) => format!("datum:{}", i + 1),
        }
    }

    /// A picked cell or face, as opposed to an item of the tree.
    pub fn is_element(self) -> bool {
        matches!(self, Item::Cell(_) | Item::Face(_))
    }

    /// The item an id names in `mesh`.
    pub fn parse(id: &str, mesh: &Mesh) -> Option<Item> {
        if id == "mesh" {
            return Some(Item::Mesh);
        }
        if id == "parcels" {
            return Some(Item::Parcels);
        }
        if id == "devices" {
            return Some(Item::Devices);
        }
        if id == "arrows" {
            return Some(Item::Arrows);
        }
        if id == "blocks" {
            return Some(Item::Blocks);
        }
        if id == "schlieren" {
            return Some(Item::Schlieren);
        }
        if id == crate::liquid::LIQUID {
            return Some(Item::Liquid);
        }
        if id == crate::gas::GAS {
            return Some(Item::Gas);
        }

        let (area, name) = id.split_once(':')?;
        match area {
            // The case's geometry (`geometry:case`) is the mesh.
            "geometry" if name == crate::geometry::CASE => Some(Item::Mesh),
            "geometry" if name == crate::mesh_surface::SURFACE => Some(Item::MeshSurface),
            "geometry" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(|n| Item::Geometry(n - 1)),
            "zone" => mesh
                .zones
                .iter()
                .position(|z| z == name)
                .map(|z| Item::Zone(z as u32)),
            "kind" => CellKind::ALL
                .into_iter()
                .find(|k| k.name() == name)
                .map(Item::Kind),
            "patch" => mesh
                .patches
                .iter()
                .position(|p| p.name == name)
                .map(|p| Item::Patch(p as u32)),
            "cell" => name
                .parse::<u32>()
                .ok()
                .filter(|&c| (c as usize) < mesh.cell_count())
                .map(Item::Cell),
            "face" => name
                .parse::<u32>()
                .ok()
                .filter(|&f| (f as usize) < mesh.unique_faces)
                .map(Item::Face),
            // Whether the plane exists is the display's to say
            // (`Display::has`).
            "clip" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(|n| Item::Clip(n - 1)),
            // Whether it exists is the display's to say, as for planes.
            "measure" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(Item::Measure),
            "probe" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(Item::Probe),
            "slice" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(|n| Item::Slice(n - 1)),
            "iso" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(|n| Item::Iso(n - 1)),
            "region" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(|n| Item::Region(n - 1)),
            "stream" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(|n| Item::Stream(n - 1)),
            "surface" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(|n| Item::Surface(n - 1)),
            "cutout" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(|n| Item::Cutout(n - 1)),
            "datum" => name
                .parse::<u32>()
                .ok()
                .filter(|&n| n >= 1)
                .map(|n| Item::Datum(n - 1)),
            _ => None,
        }
    }

    fn same_area(self, other: Item) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

/// What a click in the viewport picks (the Select group of the toolbar).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PickTarget {
    /// The cell under the cursor (decided 2026-11-23).
    #[default]
    Cell,
    /// The face under the cursor (a boundary face, or an interior face a
    /// cut lays open).
    Face,
}

impl PickTarget {
    pub const ALL: [PickTarget; 2] = [PickTarget::Cell, PickTarget::Face];

    pub fn key(self) -> &'static str {
        match self {
            PickTarget::Cell => "cell",
            PickTarget::Face => "face",
        }
    }
}

/// A change of visibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Show,
    Hide,
    /// Hide every other item of the same kind (other patches, zones or
    /// cell types); for picked cells and faces, show only them.
    Isolate,
    ShowAll,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Display {
    pub color_by: ColorBy,
    pub render_mode: RenderMode,
    pub hidden: BTreeSet<Item>,
    /// Cells and faces isolated (I on a picked cell or face): when not
    /// empty, only these are drawn.
    pub isolated: BTreeSet<Item>,
    /// The selected items, in the order they were picked (Shift adds);
    /// the last one fills the Properties panel.
    pub selection: Vec<Item>,
    /// What a click in the viewport picks.
    pub pick: PickTarget,
    /// Colours set on items of the open mesh (`display.set_color`). The
    /// mesh's and the zones' colours show in colour mode solid, a patch's
    /// in solid and patch, a cell type's in cell type.
    pub colors: BTreeMap<Item, Rgb>,
    /// The opacity of results set apart from opaque (`display.opacity`):
    /// slices, iso-surfaces, the arrows, streamline sets, devices and
    /// parcels, from [`crate::geometry::MIN_OPACITY`] to 1 (card 4 of
    /// 2026-12-01). A see-through result is drawn by the order-independent
    /// blend, like the see-through geometry.
    pub opacity: BTreeMap<Item, f32>,
    /// The materials set on items apart from the look of every surface
    /// (`render.material`, the maintainer's card of 2026-12-21, "Global
    /// look plus per-item"): the mesh, an added geometry or a result.
    pub materials: BTreeMap<Item, crate::look::Material>,
    /// The colours the open mesh's patches start from in colour mode
    /// patch, under those of `colors`: the colour a patch of the same
    /// name had before (the surface file's, or the one remembered,
    /// [`crate::patch_colors`]), else the next colour of the patch
    /// palette that none of the remembered ones took. Made when a mesh
    /// opens; a patch without one takes the palette's colour of its
    /// number.
    pub patch_colors: BTreeMap<Item, Rgb>,
    /// The patches whose colour is switched off (`display.color_switch`):
    /// they are drawn in the plain mesh colour, so large patches such as
    /// the walls do not hide the small ones.
    pub color_off: BTreeSet<Item>,
    /// Which surfaces show another colour from inside
    /// ([`crate::sides`], `display.sides`).
    pub sides: crate::sides::Sides,
    /// Whether the open mesh is a surface model (an STL or STEP file: no
    /// cells, and not the overview of a large mesh), which is drawn in
    /// the geometries' colours. Told by the session when it opens.
    pub surface_model: bool,
    /// How the surface of the volume mesh is drawn, and whether it is
    /// drawn in place of the mesh ([`crate::mesh_surface`]).
    pub mesh_surface: crate::mesh_surface::MeshSurface,
    /// The faces *Outer shell only* leaves out of it, once found.
    pub inner_faces: Option<crate::mesh_surface::InnerFaces>,
    /// Whether a mesh opens as its surface (the view default
    /// `mesh_surface`).
    pub start_surface: bool,
    /// The liquid a two-phase result opens with, its field left open (the
    /// view default `liquid`).
    pub start_liquid: Option<crate::liquid::Liquid>,
    /// The clip planes (`clip.set`), in the order they were added. A cell
    /// shows when every enabled plane keeps it; flat planes slice.
    pub clips: Vec<Clip>,
    /// The metric colour mode quality shows.
    pub metric: Metric,
    /// In colour mode quality, cells better than this value of the metric
    /// are hidden, so the bad cells stand out (`display.threshold`).
    pub threshold: Option<f64>,
    /// The quality of the open mesh's cells, computed the first time
    /// colour mode quality is used (`Session::redraw`).
    pub quality: Option<Arc<Quality>>,
    /// Named camera bookmarks of the open mesh (`views.save`), in the
    /// order they were saved.
    pub views: Vec<SavedView>,
    /// Distances and angles of the open mesh (`measure.add`), in the
    /// order they were made.
    pub measurements: Vec<Measurement>,
    /// Probes of the open mesh (`probe.add`), in the order they were
    /// made.
    pub probes: Vec<Probe>,
    /// The colour mode surface values took the place of when they
    /// switched the field on (`surface.set`): it comes back once nothing
    /// that wears the field is left ([`Display::settle_colouring`]).
    pub color_before: Option<ColorBy>,
    /// The field colour mode field shows (`display.color_by`), kept when
    /// another mode is chosen.
    pub field: Option<FieldChoice>,
    /// How each field is drawn (`field.style`), by name; a field without
    /// an entry takes the default style.
    pub field_styles: FieldStyles,
    /// The values of `field`, computed the first time colour mode field
    /// shows it (`Session::redraw`).
    pub field_values: Option<Arc<FieldValues>>,
    /// Slices and series of slices (`slice.set`), in the order they were
    /// added.
    pub slices: Vec<Slice>,
    /// Iso-surfaces (`iso.set`), in the order they were added.
    pub isos: Vec<Iso>,
    /// The look the case's geometry takes the first time results show
    /// (`display.mesh_look`, a view default; [`crate::geometry`]).
    pub mesh_look: MeshLook,
    /// The case's geometry: its eye and look ([`crate::geometry`],
    /// `geometry.set`).
    pub geometry: crate::geometry::Geometry,
    /// Regions of interest (`region.set`), in the order they were added.
    /// While one is enabled, only the cells of the enabled regions show
    /// and the filters compute only there.
    pub regions: Vec<Region>,
    /// The regions as found on the mesh (their estimates and the cells
    /// of the enabled ones), found again when they change
    /// (`Session::redraw`); `None` while there are none.
    pub region_cells: Option<Arc<RegionCells>>,
    /// The vector arrows on slices and the surface (`arrows.set`).
    pub arrows: Option<Arrows>,
    /// Sets of streamlines (`stream.set`), in the order they were added.
    pub streams: Vec<Stream>,
    /// Surface values (`surface.set`): the field shown on boundary
    /// patches, in the order they were added.
    pub surfaces: Vec<crate::surface_values::SurfaceValues>,
    /// Geometries added beside the case's (`geometry.add`, plan stage
    /// 4), in the order they were added; display only (card 1).
    pub added: Vec<crate::geometry::Added>,
    /// Cutouts (`cutout.set`, plan stage 5): shapes that take away what
    /// lies inside them, on the GPU, in the order they were added.
    pub cutouts: Vec<crate::cutout::Cutout>,
    /// Datum surfaces (`datum.set`, plan stage 6): the field on a shape
    /// or on an added geometry, in the order they were added.
    pub datums: Vec<crate::datum::Datum>,
    /// The schlieren image (`schlieren.set`): its settings and the
    /// colouring it took the place of; its field is made with the
    /// result's ([`crate::schlieren`]).
    pub schlieren: Option<crate::schlieren::Schlieren>,
    /// The liquid of a two-phase result as one closed surface
    /// (`liquid.set`, [`crate::liquid`]).
    pub liquid: Option<crate::liquid::Liquid>,
    /// Flames, smoke and fog from the result's fields (`gas.set`,
    /// [`crate::gas`]).
    pub gas: Option<crate::gas::Gas>,
    /// Their traces, made when their seeds, field or limits change
    /// (`Session::redraw`); `None` while there are none.
    pub stream_traces: Option<Arc<Traces>>,
    /// The ride along a streamline (`ride.set`, [`crate::ride`]).
    pub ride: Option<crate::ride::Ride>,
    /// Flight paths of your own (`route.set`, [`crate::route`]), in the
    /// order they were added.
    pub routes: Vec<crate::route::Route>,
    /// How the streamlines are drawn while it goes on; not part of a
    /// journal step or a session file.
    pub ride_draw: Option<crate::ride::RideDraw>,
    /// The spray parcels shown (`parcels.open`, `parcels.set`).
    pub parcels: Option<crate::parcel::ParcelView>,
    /// The parcels of its file, read once and shared by every copy of
    /// the display.
    pub parcel_data: Option<Arc<murmel_mesh::Parcels>>,
    /// Whether SPH particles show ([`crate::Session::particles`]): the
    /// mesh then draws as it does round other results.
    pub particles_shown: bool,
    /// The injector devices shown (`devices.open`, `devices.set`, the
    /// series' `static.devices`).
    pub devices: Option<crate::device::DeviceView>,
    /// The devices of its file, read once and shared.
    pub device_data: Option<Arc<murmel_mesh::Devices>>,
    /// Whether the boxes of an overview's blocks show (the eye of
    /// `blocks` in the model tree); kept from mesh to mesh, as the
    /// render mode is.
    pub show_blocks: bool,
    /// Whether the dashed outline and the drag handles of the clip plane
    /// or slice that carries them are hidden (`display.handles`, Shift +
    /// H, the lit handle icon in the model tree; the maintainer's cards
    /// of 2026-12-13: one switch for both); kept from mesh to mesh.
    pub hide_handles: bool,
    /// The boxes of the open overview's blocks and which of them the
    /// regions read ([`crate::block_boxes`], `Session::redraw`); `None`
    /// unless the open mesh is an overview.
    pub block_boxes: Option<Arc<crate::block_boxes::BlockBoxes>>,
    /// The feature lines of a surface prepared for meshing as the view
    /// draws them ([`crate::features::EdgeDraw`], synced from the patch
    /// editor by `Session::redraw`); not part of a journal step.
    pub edge_lines: crate::features::EdgeDraw,
    /// The problem zones of a surface prepared for meshing as the view
    /// draws them ([`crate::zones::ZoneDraw`], synced with the lines by
    /// `Session::redraw`); not part of a journal step.
    pub zones: crate::zones::ZoneDraw,
    /// The item of the Heal step the view outlines
    /// ([`crate::heal::HealDraw`]).
    pub heal: Option<Arc<crate::heal::HealDraw>>,
    /// The plane that shows what the solver takes as solid
    /// ([`crate::solid::SolidDraw`]); not part of a session file.
    pub solid: Option<Arc<crate::solid::SolidDraw>>,
    /// Where the probes the cells shown do not hold were found in the
    /// blocks of the open overview's file ([`crate::probe_blocks`],
    /// `Session::sync_probes`); `None` unless the open mesh is an
    /// overview.
    pub probe_findings: Option<Arc<crate::probe_blocks::Findings>>,
    /// The exact faces of the slices and iso-surfaces of the open
    /// overview, cut through the blocks of its file
    /// ([`crate::cut_blocks`], `Session::sync_cuts`); `None` unless the
    /// open mesh is an overview.
    pub block_cuts: Option<Arc<crate::cut_blocks::Cuts>>,
    /// The cell field colour mode category shows (`display.color_by`),
    /// kept when another mode is chosen.
    pub category: Option<String>,
    /// The exploded view (`display.explode`); `None` draws the cells in
    /// place.
    pub explode: Option<Explode>,
    /// The colouring a mesh without results opens in, while a result opens
    /// coloured by its velocity (the window; the maintainer's ask of
    /// 2026-12-29). `None` keeps the colouring as it is, as scripts and
    /// agents expect.
    pub start_color: Option<ColorBy>,
    /// The field style saved as the default, for the velocity a result
    /// opens with.
    pub start_style: Option<crate::field::FieldStyle>,
}

/// An exploded view: the cells fall into parts by the whole-number
/// values of a cell field (`field`, such as KoflCraft's `BlockId`), or
/// by their cell zone when there is none, and each part moves away from
/// the centre of all cells by `factor` times the way from that centre to
/// its own. A 2-D mesh extruded one cell deep stays in its plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Explode {
    pub factor: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

/// A named camera (UI spec, model tree: "saved views"). The viewport
/// size is the window's and is not part of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedView {
    pub name: String,
    pub camera: Camera,
}

/// The longest name a saved view may have, in characters.
pub const VIEW_NAME_MAX: usize = 64;

/// A view name as given, trimmed; `None` when it is empty, too long or
/// holds control characters.
pub fn view_name(name: &str) -> Option<String> {
    let n = name.trim();
    (!n.is_empty() && n.chars().count() <= VIEW_NAME_MAX && !n.chars().any(char::is_control))
        .then(|| n.to_string())
}

impl Display {
    /// The saved view called `name`.
    pub fn view(&self, name: &str) -> Option<&SavedView> {
        self.views.iter().find(|v| v.name == name)
    }

    /// The first free name "View N" (`base` is the translated "View").
    pub fn next_view_name(&self, base: &str) -> String {
        (1..)
            .map(|n| format!("{base} {n}"))
            .find(|n| self.view(n).is_none())
            .unwrap_or_default()
    }

    pub fn is_hidden(&self, item: Item) -> bool {
        self.hidden.contains(&item)
    }

    /// The colour patch `p` has in colour mode patch, switched on: its
    /// own (`display.set_color`), else the one it starts from
    /// (`patch_colors`), else the palette's colour of its number.
    pub fn patch_color(&self, tokens: &Tokens, p: u32) -> Rgb {
        let item = Item::Patch(p);
        self.colors
            .get(&item)
            .or_else(|| self.patch_colors.get(&item))
            .copied()
            .unwrap_or_else(|| tokens.patch_color(p as usize))
    }

    /// The colour of the mesh without patch colours: its own
    /// (`display.set_color` on `mesh`), else the solid colour.
    pub fn plain_color(&self, tokens: &Tokens) -> Rgb {
        self.colors
            .get(&Item::Mesh)
            .copied()
            .unwrap_or_else(|| self.solid_color(tokens))
    }

    /// The solid colour of the open mesh when none is set on it: a
    /// surface model's is the geometries' (the maintainer's card of
    /// 2026-12-30, "Grey and red for all").
    pub fn solid_color(&self, tokens: &Tokens) -> Rgb {
        if self.surface_model {
            tokens.mesh.field.geometry
        } else {
            tokens.mesh.solid
        }
    }

    /// Whether `item`'s colour is switched off (`display.color_switch`).
    pub fn is_color_off(&self, item: Item) -> bool {
        self.color_off.contains(&item)
    }

    /// Measurement `measure:<n>`.
    pub fn measurement(&self, n: u32) -> Option<&Measurement> {
        self.measurements.iter().find(|m| m.n == n)
    }

    /// Probe `probe:<n>`.
    pub fn probe(&self, n: u32) -> Option<&Probe> {
        self.probes.iter().find(|p| p.n == n)
    }

    /// The number the next measurement gets: one after the highest.
    pub fn next_measure(&self) -> u32 {
        self.measurements.iter().map(|m| m.n).max().unwrap_or(0) + 1
    }

    /// The number the next probe gets: one after the highest.
    pub fn next_probe(&self) -> u32 {
        self.probes.iter().map(|p| p.n).max().unwrap_or(0) + 1
    }

    /// Remove measurements and probes named by `items`; the selection
    /// forgets them. Returns how many went.
    pub fn remove_measures(&mut self, items: &[Item]) -> usize {
        let before = self.measurements.len() + self.probes.len();
        self.measurements
            .retain(|m| !items.contains(&Item::Measure(m.n)));
        self.probes.retain(|p| !items.contains(&Item::Probe(p.n)));
        self.selection.retain(|i| !items.contains(i));
        before - self.measurements.len() - self.probes.len()
    }

    /// Apply a visibility change to `items` of `mesh`.
    pub fn set_visibility(&mut self, v: Visibility, items: &[Item], mesh: &Mesh) {
        // Isolating results shows only them among the results (a slice's
        // "Show only this slice", 2026-12-13); the geometry stays as it is.
        let result = |i: &Item| {
            matches!(
                i,
                Item::Slice(_)
                    | Item::Iso(_)
                    | Item::Surface(_)
                    | Item::Datum(_)
                    | Item::Stream(_)
                    | Item::Arrows
                    | Item::Parcels
                    | Item::Devices
                    | Item::Liquid
                    | Item::Gas
            )
        };
        if v == Visibility::Isolate && items.iter().any(result) {
            self.keep_results(|i| items.contains(&i));
        }
        // A clip plane's eye turns its cut on and off, a measurement's or
        // a probe's shows it; they are never in `hidden`.
        for &i in items {
            let on = match v {
                Visibility::Show | Visibility::Isolate => Some(true),
                Visibility::Hide => Some(false),
                Visibility::ShowAll => None,
            };
            match (i, on) {
                // The case's geometry: its eye, not its cells (hidden, its
                // cells still give the results).
                (Item::Mesh, Some(on)) => self.show_mesh(on),
                (Item::MeshSurface, Some(on)) => self.show_mesh_surface(on),
                (Item::Clip(k), Some(on)) => {
                    if let Some(c) = self.clips.get_mut(k as usize) {
                        c.enabled = on;
                    }
                }
                (Item::Slice(k), Some(on)) => {
                    if let Some(c) = self.slices.get_mut(k as usize) {
                        c.enabled = on;
                    }
                }
                (Item::Iso(k), Some(on)) => {
                    if let Some(c) = self.isos.get_mut(k as usize) {
                        c.enabled = on;
                    }
                }
                (Item::Arrows, Some(on)) => {
                    if let Some(a) = &mut self.arrows {
                        a.enabled = on;
                    }
                }
                (Item::Parcels, Some(on)) => {
                    if let Some(p) = &mut self.parcels {
                        p.enabled = on;
                    }
                }
                (Item::Devices, Some(on)) => {
                    if let Some(p) = &mut self.devices {
                        p.enabled = on;
                    }
                }
                (Item::Liquid, Some(on)) => {
                    if let Some(l) = &mut self.liquid {
                        l.enabled = on;
                    }
                }
                (Item::Gas, Some(on)) => {
                    if let Some(g) = &mut self.gas {
                        g.enabled = on;
                    }
                }
                (Item::Blocks, Some(on)) => self.show_blocks = on,
                (Item::Schlieren, Some(on)) => self.show_schlieren(on),
                (Item::Region(k), Some(on)) => {
                    if let Some(r) = self.regions.get_mut(k as usize) {
                        r.enabled = on;
                    }
                }
                (Item::Stream(k), Some(on)) => {
                    if let Some(r) = self.streams.get_mut(k as usize) {
                        r.enabled = on;
                    }
                }
                (Item::Surface(k), Some(on)) => {
                    if let Some(r) = self.surfaces.get_mut(k as usize) {
                        r.enabled = on;
                    }
                }
                (Item::Geometry(k), Some(on)) => {
                    if let Some(g) = self.added.get_mut(k as usize) {
                        g.shown = on;
                    }
                }
                (Item::Cutout(k), Some(on)) => {
                    if let Some(c) = self.cutouts.get_mut(k as usize) {
                        c.enabled = on;
                    }
                }
                (Item::Datum(k), Some(on)) => {
                    if let Some(c) = self.datums.get_mut(k as usize) {
                        c.enabled = on;
                    }
                }
                (Item::Measure(n), Some(on)) => {
                    for m in self.measurements.iter_mut().filter(|m| m.n == n) {
                        m.visible = on;
                    }
                }
                (Item::Probe(n), Some(on)) => {
                    for p in self.probes.iter_mut().filter(|p| p.n == n) {
                        p.visible = on;
                    }
                }
                _ => {}
            }
        }
        if v == Visibility::ShowAll {
            // the mesh and its surface cover each other: one shows
            self.show_case();
            for m in &mut self.measurements {
                m.visible = true;
            }
            for p in &mut self.probes {
                p.visible = true;
            }
        }
        let kept: Vec<Item> = items
            .iter()
            .copied()
            .filter(|i| {
                !(v == Visibility::Hide && *i == Item::Mesh)
                    && !matches!(
                        i,
                        Item::Clip(_)
                            | Item::Measure(_)
                            | Item::Probe(_)
                            | Item::Slice(_)
                            | Item::Iso(_)
                            | Item::Arrows
                            | Item::Parcels
                            | Item::Devices
                            | Item::Blocks
                            | Item::Region(_)
                            | Item::Stream(_)
                            | Item::MeshSurface
                            | Item::Liquid
                            | Item::Gas
                    )
            })
            .collect();
        let items = kept.as_slice();
        match v {
            Visibility::ShowAll => {
                self.hidden.clear();
                self.isolated.clear();
            }
            Visibility::Show => {
                for i in items {
                    self.hidden.remove(i);
                }
            }
            Visibility::Hide => {
                self.hidden.extend(items.iter().copied());
                for i in items {
                    self.isolated.remove(i);
                }
            }
            Visibility::Isolate => {
                if items.contains(&Item::Mesh) {
                    self.hidden.clear();
                    self.isolated.clear();
                    return;
                }
                let (elements, items): (Vec<Item>, Vec<Item>) =
                    items.iter().partition(|i| i.is_element());
                if !elements.is_empty() {
                    for i in &elements {
                        self.hidden.remove(i);
                    }
                    self.isolated = elements.into_iter().collect();
                }
                for &i in &items {
                    self.hidden.remove(&i);
                }
                for other in all_items(mesh) {
                    if items.iter().any(|a| a.same_area(other)) && !items.contains(&other) {
                        self.hidden.insert(other);
                    }
                }
            }
        }
    }

    /// Whether `item` is selected.
    pub fn is_selected(&self, item: Item) -> bool {
        self.selection.contains(&item)
    }

    /// The item the Properties panel shows: the last one selected.
    pub fn current(&self) -> Option<Item> {
        self.selection.last().copied()
    }

    /// Select `item`, or add it to the selection (`add`; picking it again
    /// then takes it out).
    pub fn select(&mut self, item: Item, add: bool) {
        if !add {
            self.selection = vec![item];
        } else if let Some(i) = self.selection.iter().position(|&s| s == item) {
            self.selection.remove(i);
        } else {
            self.selection.retain(|&s| s != Item::Mesh);
            self.selection.push(item);
        }
    }

    /// The values of the shown metric, when colour mode quality is on and
    /// the quality is computed.
    pub fn quality_values(&self) -> Option<&[f32]> {
        (self.color_by == ColorBy::Quality)
            .then_some(self.quality.as_deref())
            .flatten()
            .map(|q| q.values(self.metric))
    }

    /// The values of the field shown now: colour mode field, values
    /// computed for the chosen field.
    pub fn field_values(&self) -> Option<&FieldValues> {
        if self.color_by != ColorBy::Field {
            return None;
        }
        let (c, v) = (self.field.as_ref()?, self.field_values.as_deref()?);
        (v.choice.name == c.name).then_some(v)
    }

    /// The style of the chosen field (the default style without one).
    pub fn field_style(&self) -> FieldStyle {
        self.field
            .as_ref()
            .and_then(|c| self.field_styles.get(&c.name))
            .cloned()
            .unwrap_or_default()
    }

    /// Whether the quality threshold hides cells now.
    pub fn thresholding(&self) -> bool {
        self.threshold.is_some() && self.quality_values().is_some()
    }

    /// The range of the shown metric over all cells, which the ramp and
    /// the legend span.
    pub fn quality_range(&self) -> Option<(f64, f64)> {
        if self.color_by != ColorBy::Quality {
            return None;
        }
        self.quality.as_ref()?.range(self.metric)
    }

    /// The quality colour of cell `c`, in colour mode quality.
    fn quality_color(&self, tokens: &Tokens, c: usize, range: (f64, f64)) -> Option<Rgb> {
        let x = *self.quality_values()?.get(c)? as f64;
        let t = if range.1 > range.0 {
            (x - range.0) / (range.1 - range.0)
        } else {
            0.0
        };
        Some(tokens.quality_color(t))
    }

    /// The colour of boundary face `f` of `mesh` before shading.
    pub fn face_color(&self, mesh: &Mesh, tokens: &Tokens, f: usize) -> Rgb {
        match self.zones.facet_level(f) {
            1 => return tokens.mesh.field.zone_stop,
            2 => return tokens.mesh.field.zone_poor,
            _ => {}
        }
        let patch = mesh.boundary_patch.get(f).copied().unwrap_or(0);
        let owner = mesh
            .boundary_owner
            .get(f)
            .copied()
            .filter(|&c| c != NO_CELL)
            .map(|c| c as usize);
        let set = |i: Item| self.colors.get(&i).copied();
        let off = self.color_off.contains(&Item::Patch(patch));
        match self.color_by {
            ColorBy::Solid => set(Item::Patch(patch))
                .filter(|_| !off)
                .or_else(|| {
                    owner
                        .and_then(|c| mesh.cell_zone.get(c))
                        .and_then(|&z| set(Item::Zone(z)))
                })
                .unwrap_or_else(|| self.plain_color(tokens)),
            ColorBy::Patch if off => self.plain_color(tokens),
            ColorBy::Patch => self.patch_color(tokens, patch),
            ColorBy::Role => tokens.role_color(
                mesh.patches
                    .get(patch as usize)
                    .map_or(murmel_mesh::PatchRole::Unspecified, |p| p.role),
            ),
            ColorBy::CellType => match owner.and_then(|c| mesh.cell_kind.get(c).copied()) {
                Some(k) => set(Item::Kind(k)).unwrap_or_else(|| tokens.kind_color(k)),
                None => tokens.mesh.role.unspecified,
            },
            ColorBy::Zone => match owner.and_then(|c| mesh.cell_zone.get(c).copied()) {
                Some(z) => set(Item::Zone(z)).unwrap_or_else(|| tokens.patch_color(z as usize)),
                None => tokens.mesh.role.unspecified,
            },
            ColorBy::Quality => owner
                .zip(self.quality_range())
                .and_then(|(c, r)| self.quality_color(tokens, c, r))
                .unwrap_or(tokens.mesh.role.unspecified),
            // The GPU colours faces with a value; this is the colour of
            // those without.
            ColorBy::Field => tokens.mesh.field.none,
            // The surface colours each face by its cell's value.
            ColorBy::Category => tokens.mesh.role.unspecified,
        }
    }

    /// The colour of a face of cell `c` that is not on the boundary (a
    /// face the clip or a hidden item lays open, or a section): the cell
    /// type's colour in cell-type mode, else the zone's, the mesh's or the
    /// solid colour.
    pub fn cell_color(&self, mesh: &Mesh, tokens: &Tokens, c: usize) -> Rgb {
        let set = |i: Item| self.colors.get(&i).copied();
        if self.color_by == ColorBy::Field {
            return tokens.mesh.field.none;
        }
        if let Some(q) = self
            .quality_range()
            .and_then(|r| self.quality_color(tokens, c, r))
        {
            return q;
        }
        if self.color_by == ColorBy::CellType
            && let Some(&k) = mesh.cell_kind.get(c)
        {
            return set(Item::Kind(k)).unwrap_or_else(|| tokens.kind_color(k));
        }
        if self.color_by == ColorBy::Zone
            && let Some(&z) = mesh.cell_zone.get(c)
        {
            return set(Item::Zone(z)).unwrap_or_else(|| tokens.patch_color(z as usize));
        }
        mesh.cell_zone
            .get(c)
            .and_then(|&z| set(Item::Zone(z)))
            .or_else(|| set(Item::Mesh))
            .unwrap_or(tokens.mesh.solid)
    }

    /// The index of the clip plane that tools and the viewport handle act
    /// on: the clip plane selected last, else the one added last.
    pub fn current_clip(&self) -> Option<usize> {
        self.selection
            .iter()
            .rev()
            .find_map(|&i| match i {
                Item::Clip(k) if (k as usize) < self.clips.len() => Some(k as usize),
                _ => None,
            })
            .or_else(|| self.clips.len().checked_sub(1))
    }

    /// The current clip plane (`current_clip`), on or off.
    pub fn clip(&self) -> Option<&Clip> {
        self.clips.get(self.current_clip()?)
    }

    pub fn current_clip_mut(&mut self) -> Option<&mut Clip> {
        let k = self.current_clip()?;
        self.clips.get_mut(k)
    }

    /// The current clip plane if it cuts now.
    pub fn active_clip(&self) -> Option<&Clip> {
        self.clip().filter(|c| c.enabled)
    }

    /// Every clip plane that cuts now.
    pub fn active_clips(&self) -> impl Iterator<Item = &Clip> {
        self.clips.iter().filter(|c| c.enabled)
    }

    /// Whether `item` exists in this display (clip planes do not exist
    /// in the mesh; every other item does once `Item::parse` found it).
    pub fn has(&self, item: Item) -> bool {
        match item {
            Item::Clip(k) => (k as usize) < self.clips.len(),
            Item::Slice(k) => (k as usize) < self.slices.len(),
            Item::Iso(k) => (k as usize) < self.isos.len(),
            Item::Arrows => self.arrows.is_some(),
            Item::Parcels => self.parcels.is_some(),
            Item::Devices => self.devices.is_some(),
            Item::Blocks => self.block_boxes.is_some(),
            Item::Schlieren => self.schlieren.is_some(),
            Item::Liquid => self.liquid.is_some(),
            Item::Gas => self.gas.is_some(),
            Item::Region(k) => (k as usize) < self.regions.len(),
            Item::Stream(k) => (k as usize) < self.streams.len(),
            Item::Surface(k) => (k as usize) < self.surfaces.len(),
            Item::Geometry(k) => (k as usize) < self.added.len(),
            Item::Cutout(k) => (k as usize) < self.cutouts.len(),
            Item::Datum(k) => (k as usize) < self.datums.len(),
            Item::Measure(n) => self.measurement(n).is_some(),
            Item::Probe(n) => self.probe(n).is_some(),
            _ => true,
        }
    }

    /// Remove clip plane `k`: the selection forgets it, and the planes
    /// after it move up one (their ids with them).
    pub fn remove_clip(&mut self, k: usize) -> Option<Clip> {
        if k >= self.clips.len() {
            return None;
        }
        let c = self.clips.remove(k);
        let k = k as u32;
        self.selection.retain(|&i| i != Item::Clip(k));
        for i in &mut self.selection {
            if let Item::Clip(j) = i
                && *j > k
            {
                *j -= 1;
            }
        }
        Some(c)
    }

    /// Remove slice `k`, as [`Display::remove_clip`] does planes.
    pub fn remove_slice(&mut self, k: usize) -> Option<Slice> {
        if k >= self.slices.len() {
            return None;
        }
        let c = self.slices.remove(k);
        self.forget(
            k as u32,
            |i| match i {
                Item::Slice(j) => Some(j),
                _ => None,
            },
            Item::Slice,
        );
        Some(c)
    }

    /// Remove iso-surface `k`; its own colour goes with it.
    pub fn remove_iso(&mut self, k: usize) -> Option<Iso> {
        if k >= self.isos.len() {
            return None;
        }
        let c = self.isos.remove(k);
        self.forget(
            k as u32,
            |i| match i {
                Item::Iso(j) => Some(j),
                _ => None,
            },
            Item::Iso,
        );
        Some(c)
    }

    /// Remove region `k`, as [`Display::remove_clip`] does planes.
    pub fn remove_region(&mut self, k: usize) -> Option<Region> {
        if k >= self.regions.len() {
            return None;
        }
        let r = self.regions.remove(k);
        self.forget(
            k as u32,
            |i| match i {
                Item::Region(j) => Some(j),
                _ => None,
            },
            Item::Region,
        );
        Some(r)
    }

    /// Remove path `k` of your own; the ride along it goes with it, and
    /// follows another one to its new number.
    pub fn remove_route(&mut self, k: usize) -> Option<crate::route::Route> {
        if k >= self.routes.len() {
            return None;
        }
        if let Some(crate::ride::Track::Route { route, .. }) =
            self.ride.as_mut().map(|r| &mut r.track)
        {
            match (*route as usize - 1).cmp(&k) {
                std::cmp::Ordering::Equal => self.ride = None,
                std::cmp::Ordering::Greater => *route -= 1,
                std::cmp::Ordering::Less => {}
            }
        }
        Some(self.routes.remove(k))
    }

    /// Remove streamline set `k`; its own colour goes with it, and its
    /// trace.
    pub fn remove_stream(&mut self, k: usize) -> Option<Stream> {
        if k >= self.streams.len() {
            return None;
        }
        let st = self.streams.remove(k);
        if let Some(t) = &self.stream_traces {
            let mut v = t.0.clone();
            if k < v.len() {
                v.remove(k);
            }
            self.stream_traces = Some(Arc::new(Traces(v)));
        }
        // The ride goes with its set, and follows it to its new number.
        if let Some(crate::ride::Track::Line { stream, .. }) =
            self.ride.as_mut().map(|r| &mut r.track)
        {
            match (*stream as usize - 1).cmp(&k) {
                std::cmp::Ordering::Equal => self.ride = None,
                std::cmp::Ordering::Greater => *stream -= 1,
                std::cmp::Ordering::Less => {}
            }
        }
        self.forget(
            k as u32,
            |i| match i {
                Item::Stream(j) => Some(j),
                _ => None,
            },
            Item::Stream,
        );
        Some(st)
    }

    /// The streamline set tools and the handles act on: the one selected
    /// last, else the one added last.
    pub fn current_stream(&self) -> Option<usize> {
        self.selection
            .iter()
            .rev()
            .find_map(|&i| match i {
                Item::Stream(k) if (k as usize) < self.streams.len() => Some(k as usize),
                _ => None,
            })
            .or_else(|| self.streams.len().checked_sub(1))
    }

    /// Whether streamlines are drawn.
    pub fn streams_shown(&self) -> bool {
        self.streams.iter().any(|s| s.enabled)
    }

    /// The style field `name` is drawn in (its own, or the default).
    pub fn style_of(&self, name: &str) -> FieldStyle {
        self.field_styles.get(name).cloned().unwrap_or_default()
    }

    /// The region tools act on: the one selected last, else the one added
    /// last.
    pub fn current_region(&self) -> Option<usize> {
        self.selection
            .iter()
            .rev()
            .find_map(|&i| match i {
                Item::Region(k) if (k as usize) < self.regions.len() => Some(k as usize),
                _ => None,
            })
            .or_else(|| self.regions.len().checked_sub(1))
    }

    /// Whether cell `c` is in an enabled region (always, while none is).
    pub fn in_regions(&self, c: usize) -> bool {
        self.region_cells.as_ref().is_none_or(|r| r.contains(c))
    }

    /// Whether the region cutting cell `c` flat keeps point `p` (true
    /// when no region cuts it).
    pub fn region_keeps(&self, c: usize, p: [f64; 3]) -> bool {
        self.region_cells
            .as_ref()
            .filter(|rc| rc.regions == self.regions)
            .is_none_or(|rc| rc.borders_of(c).iter().all(|b| b.distance(p) <= 0.0))
    }

    /// Whether enabled regions limit the cells shown.
    pub fn region_filtering(&self) -> bool {
        self.region_cells.as_ref().is_some_and(|r| r.filtering())
    }

    /// The opacity result `item` is drawn at (1 unless set).
    pub fn opacity_of(&self, item: Item) -> f32 {
        match item {
            // An added geometry's opacity is its own (and counts only
            // while it is see-through).
            Item::Geometry(k) => self.added.get(k as usize).map_or(1.0, |g| g.alpha()),
            Item::MeshSurface => self.mesh_surface.opacity,
            _ => self.opacity.get(&item).copied().unwrap_or(1.0),
        }
    }

    /// Set the opacity of `item` (1 forgets it).
    pub fn set_opacity(&mut self, item: Item, x: f32) {
        let x = crate::geometry::opacity(x);
        if x >= 1.0 {
            self.opacity.remove(&item);
        } else {
            self.opacity.insert(item, x);
        }
    }

    /// Whether anything is drawn see-through: the geometry or a result.
    pub fn any_see_through(&self) -> bool {
        (self.see_through() && self.geometry_alpha() < 1.0)
            || !self.opacity.is_empty()
            || self.added.iter().any(|g| g.shown && g.alpha() < 1.0)
    }

    /// The selection forgets item `k` of the kind `index` reads, and the
    /// items after it move up one (`make` names them again); so do the
    /// opacity and the colour set on them.
    fn forget(&mut self, k: u32, index: impl Fn(Item) -> Option<u32>, make: fn(u32) -> Item) {
        self.selection.retain(|&i| index(i) != Some(k));
        for i in &mut self.selection {
            if let Some(j) = index(*i)
                && j > k
            {
                *i = make(j - 1);
            }
        }
        let moved: Vec<(Item, f32)> = std::mem::take(&mut self.opacity)
            .into_iter()
            .filter_map(|(i, a)| match index(i) {
                Some(j) if j == k => None,
                Some(j) if j > k => Some((make(j - 1), a)),
                _ => Some((i, a)),
            })
            .collect();
        self.opacity = moved.into_iter().collect();
        let moved: Vec<(Item, crate::look::Material)> = std::mem::take(&mut self.materials)
            .into_iter()
            .filter_map(|(i, m)| match index(i) {
                Some(j) if j == k => None,
                Some(j) if j > k => Some((make(j - 1), m)),
                _ => Some((i, m)),
            })
            .collect();
        self.materials = moved.into_iter().collect();
        let moved: Vec<(Item, Rgb)> = std::mem::take(&mut self.colors)
            .into_iter()
            .filter_map(|(i, c)| match index(i) {
                Some(j) if j == k => None,
                Some(j) if j > k => Some((make(j - 1), c)),
                _ => Some((i, c)),
            })
            .collect();
        self.colors = moved.into_iter().collect();
        self.sides.rename(|i| match index(i) {
            Some(j) if j == k => None,
            Some(j) if j > k => Some(make(j - 1)),
            _ => Some(i),
        });
        // The lists of what planes and cutouts cut name it no more; the
        // items after it keep their place in them.
        let shift = |t: &mut crate::targets::Targets| {
            if let crate::targets::Targets::Items(set) = t {
                let mut out = crate::targets::ItemSet::default();
                for i in set.items() {
                    match index(i) {
                        Some(j) if j == k => {}
                        Some(j) if j > k => {
                            out.insert(make(j - 1));
                        }
                        _ => {
                            out.insert(i);
                        }
                    }
                }
                *set = out;
            }
        };
        for c in &mut self.clips {
            shift(&mut c.targets);
        }
        for c in &mut self.cutouts {
            shift(&mut c.targets);
        }
    }

    /// The slice tools and the handle act on: the one selected last, else
    /// the one added last.
    pub fn current_slice(&self) -> Option<usize> {
        self.selection
            .iter()
            .rev()
            .find_map(|&i| match i {
                Item::Slice(k) if (k as usize) < self.slices.len() => Some(k as usize),
                _ => None,
            })
            .or_else(|| self.slices.len().checked_sub(1))
    }

    /// The plane that carries the drag handles and the dashed outline in
    /// the window (when they are not hidden, [`Display::hide_handles`]):
    /// the clip plane or slice selected last, else the slice added last,
    /// else the current clip plane; `None` when that plane is switched
    /// off. The window gives them to streamline seeds selected after any
    /// plane instead.
    pub fn handle_plane(&self) -> Option<Item> {
        let on = |i: Item| match i {
            Item::Clip(k) => self.clips.get(k as usize).is_some_and(|c| c.enabled),
            Item::Slice(k) => self.slices.get(k as usize).is_some_and(|c| c.enabled),
            _ => false,
        };
        match self
            .selection
            .iter()
            .rev()
            .find(|i| matches!(i, Item::Clip(_) | Item::Slice(_)))
        {
            Some(&i) => on(i).then_some(i),
            None => self
                .current_slice()
                .map(|k| Item::Slice(k as u32))
                .filter(|&i| on(i))
                .or_else(|| {
                    self.current_clip()
                        .map(|k| Item::Clip(k as u32))
                        .filter(|&i| on(i))
                }),
        }
    }

    /// The iso-surface tools act on: the one selected last, else the one
    /// added last.
    pub fn current_iso(&self) -> Option<usize> {
        self.selection
            .iter()
            .rev()
            .find_map(|&i| match i {
                Item::Iso(k) if (k as usize) < self.isos.len() => Some(k as usize),
                _ => None,
            })
            .or_else(|| self.isos.len().checked_sub(1))
    }

    /// Whether a slice, an iso-surface, streamlines, spray parcels or the
    /// boxes of an overview's blocks are drawn: what lies inside the mesh.
    pub fn extracts_shown(&self) -> bool {
        self.slices.iter().any(|s| s.enabled)
            || self.isos.iter().any(|i| i.enabled)
            || self.streams_shown()
            || self.parcels_shown()
            || self.particles_shown
            || self.devices_shown()
            || self.blocks_shown()
            || self.surfaces_shown()
            || self.datums_shown()
            || self.liquid_shown()
            || self.gas_shown()
    }

    /// Whether flames, smoke or fog are drawn.
    pub fn gas_shown(&self) -> bool {
        self.gas.as_ref().is_some_and(|g| g.shown())
    }

    /// Whether the liquid of a two-phase result is drawn.
    pub fn liquid_shown(&self) -> bool {
        self.liquid.as_ref().is_some_and(|l| l.enabled)
    }

    /// Put the colour mode back that surface values took the place of
    /// (`color_before`) once the last result drawn in the field shown is
    /// removed, whichever goes last: else its data would stay on the
    /// geometry. Hidden results count as there, and a colour mode chosen
    /// since then stays.
    pub fn settle_colouring(&mut self) {
        let Some(before) = self.color_before else {
            return;
        };
        if self.color_by != ColorBy::Field {
            self.color_before = None;
            return;
        }
        // The schlieren image gives the field back first when it goes.
        let worn = self.schlieren_shown()
            || !self.surfaces.is_empty()
            || !self.slices.is_empty()
            || !self.datums.is_empty()
            || self.isos.iter().any(|i| i.color == crate::IsoColor::Field)
            || self
                .liquid
                .as_ref()
                .is_some_and(|l| l.color == crate::IsoColor::Field);
        if !worn {
            self.color_by = before;
            self.color_before = None;
        }
    }

    /// Whether the schlieren image shows: the colouring is its field.
    pub fn schlieren_shown(&self) -> bool {
        self.schlieren.is_some()
            && self.color_by == ColorBy::Field
            && self
                .field
                .as_ref()
                .is_some_and(|f| f.name == crate::schlieren::FIELD)
    }

    /// Whether the schlieren image shows along the line of sight
    /// ([`crate::sight`]): it takes the place of the view's surfaces.
    pub fn sight_shown(&self) -> bool {
        self.schlieren_shown()
            && self
                .schlieren
                .as_ref()
                .is_some_and(|s| s.image.line_of_sight)
    }

    /// Show the schlieren image (colour by its field, keeping the
    /// colouring it takes the place of) or hide it (that colouring back).
    pub fn show_schlieren(&mut self, on: bool) {
        let shown = self.schlieren_shown();
        let Some(s) = &mut self.schlieren else {
            return;
        };
        if on && !shown {
            s.before = Some(crate::schlieren::Colouring {
                color_by: self.color_by,
                field: self.field.clone(),
            });
            self.color_by = ColorBy::Field;
            self.field = Some(crate::schlieren::choice());
        } else if !on && shown {
            let b = s.before.take().unwrap_or_default();
            self.color_by = b.color_by;
            self.field = b.field;
            // A colouring by the image itself is no way back.
            if self.color_by == ColorBy::Field
                && self
                    .field
                    .as_ref()
                    .is_none_or(|f| f.name == crate::schlieren::FIELD)
            {
                self.color_by = ColorBy::Solid;
                self.field = None;
            }
        }
    }

    /// The image's frame while the colour look shows: its hue comes from
    /// the field's vector projected on it.
    pub fn schlieren_hue(&self) -> Option<crate::schlieren::Frame> {
        let s = self.schlieren.as_ref()?;
        (s.image.look == crate::schlieren::Look::Colour && self.schlieren_shown())
            .then(|| s.image.frame())
    }

    /// Whether datum surfaces are drawn.
    pub fn datums_shown(&self) -> bool {
        self.datums.iter().any(|d| d.enabled)
    }

    /// Remove datum surface `k`; the selection, colours and opacities
    /// after it move up.
    pub fn remove_datum(&mut self, k: usize) -> Option<crate::datum::Datum> {
        if k >= self.datums.len() {
            return None;
        }
        let d = self.datums.remove(k);
        self.forget(
            k as u32,
            |i| match i {
                Item::Datum(j) => Some(j),
                _ => None,
            },
            Item::Datum,
        );
        Some(d)
    }

    /// The datum surface tools act on: the one selected last, else the
    /// one added last.
    pub fn current_datum(&self) -> Option<usize> {
        self.selection
            .iter()
            .rev()
            .find_map(|&i| match i {
                Item::Datum(k) if (k as usize) < self.datums.len() => Some(k as usize),
                _ => None,
            })
            .or_else(|| self.datums.len().checked_sub(1))
    }

    /// Whether surface values are drawn.
    pub fn surfaces_shown(&self) -> bool {
        self.surfaces.iter().any(|s| s.enabled)
    }

    /// Remove surface values `k`; the selection and opacities after it
    /// move up.
    pub fn remove_surface(&mut self, k: usize) -> Option<crate::surface_values::SurfaceValues> {
        if k >= self.surfaces.len() {
            return None;
        }
        let s = self.surfaces.remove(k);
        self.forget(
            k as u32,
            |i| match i {
                Item::Surface(j) => Some(j),
                _ => None,
            },
            Item::Surface,
        );
        Some(s)
    }

    /// Remove added geometry `k`; the selection, colours and opacities
    /// after it move up.
    pub fn remove_added(&mut self, k: usize) -> Option<crate::geometry::Added> {
        if k >= self.added.len() {
            return None;
        }
        let g = self.added.remove(k);
        // The datum surfaces on it go with it; those on the ones after
        // it follow them.
        for j in (0..self.datums.len()).rev() {
            match self.datums[j].added() {
                Some(a) if a == k => {
                    self.remove_datum(j);
                }
                Some(a) if a > k => self.datums[j].geometry = Some(a as u32),
                _ => {}
            }
        }
        self.forget(
            k as u32,
            |i| match i {
                Item::Geometry(j) => Some(j),
                _ => None,
            },
            Item::Geometry,
        );
        Some(g)
    }

    /// Remove cutout `k`; the selection after it moves up.
    pub fn remove_cutout(&mut self, k: usize) -> Option<crate::cutout::Cutout> {
        if k >= self.cutouts.len() {
            return None;
        }
        let c = self.cutouts.remove(k);
        self.forget(
            k as u32,
            |i| match i {
                Item::Cutout(j) => Some(j),
                _ => None,
            },
            Item::Cutout,
        );
        Some(c)
    }

    /// The cutout tools act on: the one selected last, else the one added
    /// last.
    pub fn current_cutout(&self) -> Option<usize> {
        self.selection
            .iter()
            .rev()
            .find_map(|&i| match i {
                Item::Cutout(k) if (k as usize) < self.cutouts.len() => Some(k as usize),
                _ => None,
            })
            .or_else(|| self.cutouts.len().checked_sub(1))
    }

    /// The cutouts that cut now.
    pub fn active_cutouts(&self) -> impl Iterator<Item = &crate::cutout::Cutout> {
        self.cutouts.iter().filter(|c| c.enabled)
    }

    /// Whether an added geometry is drawn.
    pub fn added_shown(&self) -> bool {
        self.added.iter().any(|g| g.shown && g.shape.is_some())
    }

    /// Whether the surface has extras to draw: results, arrows or added
    /// geometries.
    pub fn extras_shown(&self) -> bool {
        self.extracts_shown() || self.arrows_shown() || self.added_shown() || self.solid.is_some()
    }

    /// The surface values tools act on: the one selected last, else the
    /// one added last.
    pub fn current_surface(&self) -> Option<usize> {
        self.selection
            .iter()
            .rev()
            .find_map(|&i| match i {
                Item::Surface(k) if (k as usize) < self.surfaces.len() => Some(k as usize),
                _ => None,
            })
            .or_else(|| self.surfaces.len().checked_sub(1))
    }

    /// Whether the boxes of an overview's blocks are drawn.
    pub fn blocks_shown(&self) -> bool {
        self.show_blocks && self.block_boxes.is_some()
    }

    /// Where a probe at `at` outside the cells shown was found in the
    /// blocks of the open overview's file; `None` inside them, on another
    /// mesh, or while its blocks are read.
    pub fn probe_found(&self, at: &crate::measure::Anchor) -> Option<&crate::probe_blocks::Found> {
        if at.cell.is_some() {
            return None;
        }
        self.probe_findings.as_ref()?.get(at.point)
    }

    /// Whether injector devices are drawn.
    pub fn devices_shown(&self) -> bool {
        crate::device::shown(self)
    }

    /// Whether spray parcels are drawn.
    pub fn parcels_shown(&self) -> bool {
        self.parcels.as_ref().is_some_and(|p| p.enabled) && self.parcel_data.is_some()
    }

    /// The look of the case's geometry now: its own, or until results
    /// first set it, the look results ask for while they show.
    pub fn geometry_look(&self) -> MeshLook {
        let look = self.case().look_now(self.extracts_shown(), self.mesh_look);
        // a surface around its own slice would hide it
        match look {
            MeshLook::Faces if self.solid.is_some() => MeshLook::SeeThrough,
            look => look,
        }
    }

    /// Whether the case's geometry is drawn at all (its eye).
    pub fn geometry_shown(&self) -> bool {
        self.case().shown
    }

    /// Whether the mesh draws as its faint outline.
    pub fn outline_mesh(&self) -> bool {
        self.case().shown && self.geometry_look() == MeshLook::Outline
    }

    /// Whether the mesh's own faces are drawn.
    pub fn mesh_faces(&self) -> bool {
        self.case().shown && self.render_mode.faces() && !self.outline_mesh()
    }

    /// Whether the mesh's faces are drawn see-through (with its feature
    /// edges).
    pub fn see_through(&self) -> bool {
        self.mesh_faces() && self.geometry_look() == MeshLook::SeeThrough
    }

    /// How opaque the mesh's faces are drawn: the geometry's opacity
    /// when see-through, else 1.
    pub fn geometry_alpha(&self) -> f32 {
        if self.see_through() {
            let own = crate::geometry::opacity(self.case().opacity);
            match self.solid {
                // a hint of the model that leaves the slice its colours
                Some(_) => own.min(crate::solid::AROUND),
                None => own,
            }
        } else {
            1.0
        }
    }

    /// Whether vector arrows are drawn.
    pub fn arrows_shown(&self) -> bool {
        self.arrows.as_ref().is_some_and(|a| a.enabled)
    }

    /// Whether the renderer draws faces (the mesh's, or slices,
    /// iso-surfaces and arrows, which always show theirs) and edge lines.
    pub fn draw_faces(&self) -> bool {
        self.render_mode.faces() || self.extras_shown()
    }

    pub fn draw_edges(&self) -> bool {
        // A see-through geometry keeps its feature edges in every render
        // mode, as the outline does.
        self.render_mode.edges()
            || self.mesh_surface_on() && self.case_lines()
            || self.outline_mesh()
            || self.see_through()
            || self
                .added
                .iter()
                .any(|g| g.shown && g.shape.is_some() && g.look != MeshLook::Faces)
    }

    /// Whether every plane that cuts cuts everything: then the case's
    /// geometry and every result see the same planes, and this display
    /// is its own [`Display::cut_view`].
    pub fn clips_uniform(&self) -> bool {
        self.active_clips().all(|c| c.targets.is_all())
    }

    /// The planes that cut `item`, by their place in `clips`, one bit
    /// each.
    pub fn clip_mask(&self, item: Item) -> u8 {
        self.clips
            .iter()
            .enumerate()
            .take(8)
            .filter(|(_, c)| c.enabled && c.targets.cuts(item))
            .fold(0, |m, (k, _)| m | 1 << k)
    }

    /// This display with only the planes of `mask` cutting, each as if it
    /// cut everything: what the builders of the case's faces or of the
    /// results take, which know nothing of targets (stage 5).
    pub fn cut_view(&self, mask: u8) -> Display {
        let mut d = self.clone();
        for (k, c) in d.clips.iter_mut().enumerate() {
            if k >= 8 || mask >> k & 1 == 0 {
                c.enabled = false;
            }
            c.targets = crate::targets::Targets::All;
        }
        d
    }

    /// The results drawn now, each by its item.
    pub fn results_drawn(&self) -> Vec<Item> {
        let mut v: Vec<Item> = Vec::new();
        let on = |k: usize, e: bool| e.then_some(k as u32);
        v.extend(
            self.slices
                .iter()
                .enumerate()
                .filter_map(|(k, x)| on(k, x.enabled))
                .map(Item::Slice),
        );
        v.extend(
            self.isos
                .iter()
                .enumerate()
                .filter_map(|(k, x)| on(k, x.enabled))
                .map(Item::Iso),
        );
        v.extend(
            self.surfaces
                .iter()
                .enumerate()
                .filter_map(|(k, x)| on(k, x.enabled))
                .map(Item::Surface),
        );
        v.extend(
            self.datums
                .iter()
                .enumerate()
                .filter_map(|(k, x)| on(k, x.enabled))
                .map(Item::Datum),
        );
        v.extend(
            self.streams
                .iter()
                .enumerate()
                .filter_map(|(k, x)| on(k, x.enabled))
                .map(Item::Stream),
        );
        if self.arrows_shown() {
            v.push(Item::Arrows);
        }
        if self.parcels.as_ref().is_some_and(|p| p.enabled) {
            v.push(Item::Parcels);
        }
        if self.devices.as_ref().is_some_and(|p| p.enabled) {
            v.push(Item::Devices);
        }
        if self.liquid_shown() {
            v.push(Item::Liquid);
        }
        if self.gas_shown() {
            v.push(Item::Gas);
        }
        v
    }

    /// Switch off every result `keep` does not keep (for one group of a
    /// build; their ids stay).
    pub fn keep_results(&mut self, keep: impl Fn(Item) -> bool) {
        for (k, x) in self.slices.iter_mut().enumerate() {
            x.enabled &= keep(Item::Slice(k as u32));
        }
        for (k, x) in self.isos.iter_mut().enumerate() {
            x.enabled &= keep(Item::Iso(k as u32));
        }
        for (k, x) in self.surfaces.iter_mut().enumerate() {
            x.enabled &= keep(Item::Surface(k as u32));
        }
        for (k, x) in self.datums.iter_mut().enumerate() {
            x.enabled &= keep(Item::Datum(k as u32));
        }
        for (k, x) in self.streams.iter_mut().enumerate() {
            x.enabled &= keep(Item::Stream(k as u32));
        }
        if let Some(a) = &mut self.arrows {
            a.enabled &= keep(Item::Arrows);
        }
        if let Some(l) = &mut self.liquid {
            l.enabled &= keep(Item::Liquid);
        }
        if let Some(g) = &mut self.gas {
            g.enabled &= keep(Item::Gas);
        }
        if let Some(p) = &mut self.parcels {
            p.enabled &= keep(Item::Parcels);
        }
        if let Some(p) = &mut self.devices {
            p.enabled &= keep(Item::Devices);
        }
    }

    /// Whether point `p` is kept by every clip plane that cuts.
    pub fn clips_keep(&self, p: [f64; 3]) -> bool {
        self.active_clips().all(|c| c.keeps(p))
    }

    /// The cells shown: not hidden (by zone, cell type or the mesh) and
    /// kept by every clip plane that cuts.
    pub fn shown_cells(&self, mesh: &Mesh) -> Vec<bool> {
        let mut shown: Vec<bool> = murmel_mesh::par::collect(mesh.cell_count(), 1 << 16, |r| {
            r.map(|c| self.cell_visible(mesh, c)).collect()
        });
        for clip in self.active_clips() {
            let points = &mesh.points;
            let keeps: Vec<bool> = murmel_mesh::par::collect(points.len(), 1 << 16, |r| {
                points[r].iter().map(|&p| clip.keeps(p)).collect()
            });
            for (s, k) in shown.iter_mut().zip(crate::clip::kept_cells(mesh, &keeps)) {
                *s &= k;
            }
        }
        shown
    }

    /// The colour `item` shows in the current colour mode, for the legend
    /// and the tree; `None` when the mode does not colour that item.
    pub fn item_color(&self, mesh: &Mesh, tokens: &Tokens, item: Item) -> Option<Rgb> {
        let set = self.colors.get(&item).copied();
        match (self.color_by, item) {
            (ColorBy::Solid, Item::Mesh) => Some(self.plain_color(tokens)),
            (_, Item::MeshSurface) => Some(self.mesh_surface_color(tokens)),
            (ColorBy::Solid, Item::Zone(_) | Item::Patch(_)) => set,
            (ColorBy::Patch, Item::Patch(p)) => Some(self.patch_color(tokens, p)),
            (ColorBy::Role, Item::Patch(p)) => mesh
                .patches
                .get(p as usize)
                .map(|pa| tokens.role_color(pa.role)),
            (ColorBy::CellType, Item::Kind(k)) => Some(set.unwrap_or_else(|| tokens.kind_color(k))),
            (ColorBy::Zone, Item::Zone(z)) => {
                Some(set.unwrap_or_else(|| tokens.patch_color(z as usize)))
            }
            // An iso-surface's solid colour, in every mode.
            (_, Item::Iso(k)) => Some(crate::extract::iso_color(self, tokens, k as usize)),
            // The arrows' solid colour, in every mode.
            (_, Item::Arrows) => self
                .arrows
                .as_ref()
                .map(|_| set.unwrap_or(tokens.mesh.field.arrow)),
            // The parcels' solid colour, in every mode.
            (_, Item::Parcels) => self
                .parcels
                .as_ref()
                .map(|_| set.unwrap_or(tokens.mesh.field.parcel)),
            // The devices' surface colour, in every mode.
            (_, Item::Devices) => self
                .devices
                .as_ref()
                .map(|_| set.unwrap_or(tokens.mesh.field.device)),
            // A streamline set's solid colour, in every mode.
            (_, Item::Stream(k)) => self
                .streams
                .get(k as usize)
                .map(|_| set.unwrap_or(tokens.mesh.field.stream)),
            // The colour of the blocks' boxes (those the regions read
            // keep theirs), in every mode.
            (_, Item::Blocks) => self
                .block_boxes
                .as_ref()
                .map(|_| set.unwrap_or(tokens.mesh.field.block)),
            _ => None,
        }
    }

    /// Whether the cells of zone and kind of cell `c` are shown.
    pub fn cell_visible(&self, mesh: &Mesh, c: usize) -> bool {
        if !self.isolated.is_empty() && !self.isolated.contains(&Item::Cell(c as u32)) {
            return false;
        }
        if !self.in_regions(c) {
            return false;
        }
        if let (Some(t), Some(v)) = (self.threshold, self.quality_values())
            && v.get(c).is_some_and(|&x| (x as f64) < t)
        {
            return false;
        }
        if self.hidden.is_empty() {
            return true;
        }
        if self.is_hidden(Item::Mesh) || self.is_hidden(Item::Cell(c as u32)) {
            return false;
        }
        let z = mesh.cell_zone.get(c).copied().unwrap_or(0);
        let k = mesh.cell_kind.get(c).copied();
        !self.is_hidden(Item::Zone(z)) && !k.is_some_and(|k| self.is_hidden(Item::Kind(k)))
    }

    /// Whether boundary face `f` is drawn.
    pub fn face_visible(&self, mesh: &Mesh, f: usize) -> bool {
        // a cap's preview stands in for the facets it replaces
        if self.zones.replaced(f) {
            return false;
        }
        if self.hidden.is_empty() && !self.thresholding() && !self.region_filtering() {
            return true;
        }
        if self.is_hidden(Item::Mesh) {
            return false;
        }
        let p = mesh.boundary_patch.get(f).copied().unwrap_or(0);
        if self.is_hidden(Item::Patch(p)) {
            return false;
        }
        if let Some(&u) = mesh.boundary_face_id.get(f)
            && self.is_hidden(Item::Face(u))
        {
            return false;
        }
        match mesh.boundary_owner.get(f).copied() {
            Some(c) if c != NO_CELL => self.cell_visible(mesh, c as usize),
            _ => true,
        }
    }

    /// Whether boundary face `f` belongs to `item`.
    pub fn face_in(mesh: &Mesh, f: usize, item: Item) -> bool {
        let owner = mesh
            .boundary_owner
            .get(f)
            .copied()
            .filter(|&c| c != NO_CELL)
            .map(|c| c as usize);
        match item {
            Item::Mesh => true,
            Item::Patch(p) => mesh.boundary_patch.get(f) == Some(&p),
            Item::Zone(z) => owner.is_some_and(|c| mesh.cell_zone.get(c) == Some(&z)),
            Item::Kind(k) => owner.is_some_and(|c| mesh.cell_kind.get(c) == Some(&k)),
            Item::Cell(c) => owner == Some(c as usize),
            Item::Face(u) => mesh.boundary_face_id.get(f) == Some(&u),
            Item::Clip(_)
            | Item::Measure(_)
            | Item::Probe(_)
            | Item::Slice(_)
            | Item::Iso(_)
            | Item::Arrows
            | Item::Parcels
            | Item::Devices
            | Item::Blocks
            | Item::Region(_)
            | Item::Stream(_)
            | Item::Surface(_)
            | Item::Geometry(_)
            | Item::Cutout(_)
            | Item::Datum(_)
            | Item::MeshSurface
            | Item::Liquid
            | Item::Gas
            | Item::Schlieren => false,
        }
    }

    /// Whether boundary face `f` is drawn as selected.
    pub fn face_selected(&self, mesh: &Mesh, f: usize) -> bool {
        self.selection
            .iter()
            .any(|&item| item != Item::Mesh && Self::face_in(mesh, f, item))
    }

    /// The bounds of the drawn faces that belong to `item` (all drawn
    /// faces for `None`).
    pub fn bounds(&self, mesh: &Mesh, item: Option<Item>) -> Option<Bounds> {
        let mut b = Bounds::empty();
        match item {
            Some(Item::Cell(c)) if (c as usize) < mesh.cell_count() => {
                for n in mesh.cell_points(c as usize) {
                    b.add(mesh.points[n as usize]);
                }
                return (!b.is_empty()).then_some(b);
            }
            Some(Item::Face(u)) => {
                for &n in mesh.face_nodes(u as usize) {
                    b.add(mesh.points[n as usize]);
                }
                return (!b.is_empty()).then_some(b);
            }
            // The plane's section of the mesh's box.
            Some(Item::Clip(i)) => {
                for p in self.clips.get(i as usize)?.box_section(&mesh.bounds()) {
                    b.add(p);
                }
                return (!b.is_empty()).then_some(b);
            }
            // The sections of the box by every plane of the series.
            Some(Item::Slice(i)) => {
                let slice = self.slices.get(i as usize)?;
                for origin in slice.plane_origins() {
                    let plane = Clip {
                        origin,
                        ..slice.plane()
                    };
                    for p in plane.box_section(&mesh.bounds()) {
                        b.add(p);
                    }
                }
                return (!b.is_empty()).then_some(b);
            }
            // A box or sphere as far as it lies in the mesh's box; a slab
            // or a set of cells by the cells it takes.
            Some(Item::Region(i)) => {
                let shape = &self.regions.get(i as usize)?.shape;
                if let Some(sb) = shape.bounds() {
                    let mb = mesh.bounds();
                    let cut = Bounds {
                        min: [0, 1, 2].map(|k| sb.min[k].max(mb.min[k])),
                        max: [0, 1, 2].map(|k| sb.max[k].min(mb.max[k])),
                    };
                    return Some(if cut.is_empty() { sb } else { cut });
                }
                return crate::region::cells_bounds(mesh, &shape.cells(mesh));
            }
            // The points, with room around them (a probe's cell, or a
            // twentieth of the mesh), so a short distance or a lone point
            // still fills part of the view.
            Some(Item::Measure(n)) => {
                for a in &self.measurement(n)?.points {
                    b.add(a.point);
                }
                return Some(padded(b, mesh));
            }
            Some(Item::Cutout(i)) => return Some(self.cutouts.get(i as usize)?.bounds()),
            Some(Item::Datum(i)) => {
                let d = self.datums.get(i as usize)?;
                return match d.added() {
                    Some(a) => self.added.get(a)?.shape.as_ref().map(|s| s.0.bounds),
                    None => Some(d.shape_of().bounds()),
                };
            }
            // Its own box.
            Some(Item::Geometry(i)) => {
                return self
                    .added
                    .get(i as usize)?
                    .shape
                    .as_ref()
                    .map(|s| s.0.bounds);
            }
            // The faces of the patches it paints.
            Some(Item::Surface(i)) => {
                let sv = self.surfaces.get(i as usize)?;
                for (f, face) in mesh.boundary.iter().enumerate() {
                    if mesh
                        .boundary_patch
                        .get(f)
                        .is_some_and(|&p| sv.keeps(mesh, p))
                    {
                        for &n in face {
                            if let Some(&p) = mesh.points.get(n as usize) {
                                b.add(p);
                            }
                        }
                    }
                }
                return (!b.is_empty()).then_some(b);
            }
            // The traced lines, else the seeds' shape.
            Some(Item::Stream(i)) => {
                let st = self.streams.get(i as usize)?;
                let traced = self
                    .stream_traces
                    .as_ref()
                    .and_then(|t| t.0.get(i as usize).cloned().flatten())
                    .filter(|t| t.fits(st));
                for l in traced.iter().flat_map(|t| t.lines.iter()) {
                    for &p in &l.points {
                        b.add(p);
                    }
                }
                if b.is_empty() {
                    match &st.seed {
                        crate::stream::Seed::Line { from, to } => {
                            b.add(*from);
                            b.add(*to);
                        }
                        crate::stream::Seed::Sphere { centre, radius } => {
                            b.add(centre.map(|x| x - radius));
                            b.add(centre.map(|x| x + radius));
                        }
                        crate::stream::Seed::Plane { origin, normal } => {
                            let plane = Clip {
                                targets: Default::default(),
                                origin: *origin,
                                normal: *normal,
                                mode: crate::clip::ClipMode::Crinkle,
                                enabled: true,
                            };
                            for p in plane.box_section(&mesh.bounds()) {
                                b.add(p);
                            }
                        }
                        crate::stream::Seed::Patch { patch } => {
                            let k = mesh.patches.iter().position(|p| p.name == *patch)?;
                            return self.bounds(mesh, Some(Item::Patch(k as u32)));
                        }
                    }
                }
                return (!b.is_empty()).then(|| padded(b, mesh));
            }
            Some(Item::Probe(n)) => {
                let p = self.probe(n)?;
                b.add(p.at.point);
                if let Some(c) = p.at.cell.filter(|&c| (c as usize) < mesh.cell_count()) {
                    for i in mesh.cell_points(c as usize) {
                        b.add(mesh.points[i as usize]);
                    }
                }
                return Some(padded(b, mesh));
            }
            _ => {}
        }
        for (f, face) in mesh.boundary.iter().enumerate() {
            if !self.face_visible(mesh, f) || item.is_some_and(|i| !Self::face_in(mesh, f, i)) {
                continue;
            }
            for &n in face {
                b.add(mesh.points[n as usize]);
            }
        }
        (!b.is_empty()).then_some(b)
    }

    /// Cells and boundary faces shown (the clip plane included).
    pub fn visible_counts(&self, mesh: &Mesh) -> (usize, usize) {
        if self.hidden.is_empty()
            && self.isolated.is_empty()
            && !self.region_filtering()
            && self.active_clips().next().is_none()
            && !self.thresholding()
        {
            return (mesh.cell_count(), mesh.boundary.len());
        }
        let shown = self.shown_cells(mesh);
        let cells = shown.iter().filter(|&&s| s).count();
        let faces = (0..mesh.boundary.len())
            .filter(|&f| {
                self.face_visible(mesh, f)
                    && match mesh.boundary_owner.get(f).copied() {
                        Some(c) if c != NO_CELL => shown[c as usize],
                        _ => self.active_clips().all(|cl| {
                            mesh.boundary
                                .get(f)
                                .iter()
                                .any(|&i| cl.keeps(mesh.points[i as usize]))
                        }),
                    }
            })
            .count();
        (cells, faces)
    }
}

/// `b` grown on every side by a twentieth of the radius of `mesh`'s box,
/// at least.
fn padded(mut b: Bounds, mesh: &Mesh) -> Bounds {
    let pad = (0.05 * mesh.bounds().radius()).max(b.radius() * 0.1);
    for k in 0..3 {
        b.min[k] -= pad;
        b.max[k] += pad;
    }
    b
}

/// Every tree item of `mesh` below the root, in tree order: zones, the
/// cell types it has, patches.
pub fn all_items(mesh: &Mesh) -> Vec<Item> {
    let mut v: Vec<Item> = (0..mesh.zones.len() as u32).map(Item::Zone).collect();
    // The kinds the mesh has, from its counts (taken once), not a scan
    // of the cells: the tree and the legend list the items every frame.
    let kinds = &mesh.summary().cell_kinds;
    for k in CellKind::ALL {
        if kinds.contains_key(k.name()) {
            v.push(Item::Kind(k));
        }
    }
    v.extend((0..mesh.patches.len() as u32).map(Item::Patch));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel() -> Mesh {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-fixtures/channel/foehncraft.vtu");
        murmel_mesh::read(&p).unwrap()
    }

    /// Invariant: ids round-trip, and unknown names are refused.
    #[test]
    fn item_ids_round_trip() {
        let m = channel();
        for i in std::iter::once(Item::Mesh).chain(all_items(&m)) {
            assert_eq!(Item::parse(&i.id(&m), &m), Some(i));
        }
        assert_eq!(Item::parse("patch:nope", &m), None);
        assert_eq!(
            Item::parse("kind:hexahedron", &m),
            Some(Item::Kind(CellKind::Hexahedron))
        );
        assert_eq!(Item::parse("walls", &m), None);
    }

    /// Invariant: isolating a patch hides every other patch and nothing
    /// else, so the visible faces are that patch's (walls: 256 of 426);
    /// show all brings back all 426.
    #[test]
    fn isolate_and_show_all() {
        let m = channel();
        let mut d = Display::default();
        let walls = Item::parse("patch:walls", &m).unwrap();
        d.set_visibility(Visibility::Isolate, &[walls], &m);
        assert_eq!(d.hidden.len(), 2);
        assert_eq!(d.visible_counts(&m), (776, 256));
        d.set_visibility(Visibility::Hide, &[Item::Kind(CellKind::Prism)], &m);
        let (cells, _) = d.visible_counts(&m);
        assert_eq!(cells, 8);
        d.set_visibility(Visibility::ShowAll, &[], &m);
        assert_eq!(d.visible_counts(&m), (776, 426));
    }

    /// Invariant: solid is the default mode and gives every face the solid
    /// token; a patch colour wins over the mesh colour, which wins over the
    /// token; a cell-type colour shows only in cell-type mode.
    #[test]
    fn item_colours_layer_in_order() {
        let m = channel();
        let t = Tokens::builtin().unwrap();
        let mut d = Display::default();
        assert_eq!(d.color_by, ColorBy::Solid);
        assert!((0..m.boundary.len()).all(|f| d.face_color(&m, &t, f) == t.mesh.solid));
        let (red, blue) = (Rgb([200, 0, 0]), Rgb([0, 0, 200]));
        let inlet = Item::parse("patch:inlet", &m).unwrap();
        d.colors.insert(Item::Mesh, blue);
        d.colors.insert(inlet, red);
        d.colors.insert(Item::Kind(CellKind::Prism), red);
        let mut n = [0usize; 2];
        for f in 0..m.boundary.len() {
            let c = d.face_color(&m, &t, f);
            if Display::face_in(&m, f, inlet) {
                assert_eq!(c, red);
                n[0] += 1;
            } else {
                assert_eq!(c, blue);
                n[1] += 1;
            }
        }
        assert_eq!(n, [85, 341]);
        d.color_by = ColorBy::Patch;
        assert_eq!(d.item_color(&m, &t, inlet), Some(red));
        assert_eq!(d.item_color(&m, &t, Item::Mesh), None);
        d.color_by = ColorBy::CellType;
        assert_eq!(d.item_color(&m, &t, Item::Kind(CellKind::Prism)), Some(red));
    }
}
