//! Your defaults (the maintainer's words of 2026-11-24, "each
//! configurable value can be set interactively as default in the gui",
//! and their card): any value of an item's look or of how it is
//! computed can be saved as the value new items of that kind start from,
//! from the window (right-click a value, an item's row or a Properties
//! row) or by `settings.set_default`. Items already open keep theirs, so
//! a saved session never changes on its own; Settings lists the defaults
//! and resets each (`settings.reset_default`). They live in
//! `settings.toml` under `[defaults.<kind>]`, one key per value.
//!
//! Only values that make sense on any mesh can be defaults: an item's
//! look, density, count and mode, never where it is, which field it
//! shows or a length in metres; the reference values of derived
//! pressure fields (density, pressure, velocity) belong to the fluid,
//! not the mesh, so they can be too. [`Kind::keys`] lists them; a value is
//! checked against a fresh item of its kind and the kind's limits before
//! it is kept, and a value edited by hand that no longer fits is left out
//! when an item is made.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::camera::Projection;
use crate::clip::{Clip, ClipMode};
use crate::derive::Reference;
use crate::display::{ColorBy, Item, RenderMode};
use crate::extract::{Iso, MeshLook, Slice};
use crate::field::{FieldChoice, FieldStyle};
use crate::glyph::Arrows;
use crate::parcel::ParcelView;
use crate::particles::ParticleView;
use crate::region::{Region, Shape};
use crate::series::Playback;
use crate::session::Session;
use crate::stream::{Seed, Stream};

/// What a default is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Arrows,
    Slice,
    Iso,
    Stream,
    Clip,
    Region,
    /// The colouring of a field newly shown (mode, bands, contour lines,
    /// colour map, range mode).
    FieldStyle,
    /// How the mesh is drawn when the window starts.
    View,
    /// The reference values derived pressure fields start from when the
    /// result's case does not give them.
    Reference,
    /// The look of spray parcels.
    Parcels,
    /// How SPH particles start: as spheres or as the liquid's surface, how
    /// fine, and their colours.
    Particles,
    /// The speed and axis of rotation the turbomachinery fields start
    /// from when the result's case does not give them (the axis point
    /// and zone belong to one mesh).
    Rotation,
    /// How the player plays a time series newly opened: its speed and
    /// whether it loops.
    Player,
    /// Whether a derived field is taken of the mean flow when the
    /// result has the means.
    Derived,
    /// The settings of the patch pick tools: the smooth grow's feature
    /// angle, the angle of a pick by normal, the brush radius.
    Patches,
    /// The angle the Edges step of Prepare for meshing finds lines from.
    Prepare,
    /// What the Run monitor shows for a first run: its plots, x axis and
    /// whether it follows the files.
    Monitor,
    /// How a new schlieren image looks: its look, sensitivity, knife
    /// edge angle and whether it is made along the line of sight (the
    /// maintainer's cards of 2026-12-09).
    Schlieren,
    /// How the liquid of a two-phase result starts: its colouring and
    /// whether liquid thinner than the cells is told apart.
    Liquid,
    /// What new flames, smoke and fog start with: how bright or dense,
    /// how steeply they grow, their colours and how fine their grid is.
    Gas,
    /// How exported pictures and movies start: size, background,
    /// overlays and print resolution (the maintainer's card of
    /// 2026-12-13, "Defaults + named presets").
    Export,
    /// How finely the CAD faces of a STEP file are cut into triangles when
    /// it opens (FS-05): a preset and an angle, no length of one model; and
    /// whether several parts keep a wall patch each (FS-15).
    Step,
    /// The look of the Blocking editor: its depth cues, the wall's
    /// opacity while it is open, the widths of edges and corner marks.
    Blocking,
    /// How a new ride along a streamline goes ([`crate::ride::How`]).
    Ride,
    /// The object in front of a new ride ([`crate::rider::Rider`]).
    RideObject,
    /// A new flight path of your own ([`crate::route::Route`]).
    Route,
    /// How large its ready-made shapes are
    /// ([`crate::route_shape::Sizes`]).
    RouteShape,
    /// How a recorded flight is smoothed
    /// ([`crate::route_record::Recording`]).
    RouteRecord,
}

impl Kind {
    pub const ALL: [Kind; 28] = [
        Kind::Arrows,
        Kind::Slice,
        Kind::Iso,
        Kind::Stream,
        Kind::Clip,
        Kind::Region,
        Kind::FieldStyle,
        Kind::View,
        Kind::Reference,
        Kind::Parcels,
        Kind::Particles,
        Kind::Rotation,
        Kind::Player,
        Kind::Derived,
        Kind::Patches,
        Kind::Prepare,
        Kind::Monitor,
        Kind::Schlieren,
        Kind::Liquid,
        Kind::Gas,
        Kind::Export,
        Kind::Step,
        Kind::Blocking,
        Kind::Ride,
        Kind::RideObject,
        Kind::Route,
        Kind::RouteShape,
        Kind::RouteRecord,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Arrows => "arrows",
            Kind::Slice => "slice",
            Kind::Iso => "iso",
            Kind::Stream => "stream",
            Kind::Clip => "clip",
            Kind::Region => "region",
            Kind::FieldStyle => "field_style",
            Kind::View => "view",
            Kind::Reference => "reference",
            Kind::Parcels => "parcels",
            Kind::Particles => "particles",
            Kind::Rotation => "rotation",
            Kind::Player => "player",
            Kind::Derived => "derived",
            Kind::Patches => "patches",
            Kind::Prepare => "prepare",
            Kind::Monitor => "monitor",
            Kind::Schlieren => "schlieren",
            Kind::Liquid => "liquid",
            Kind::Gas => "gas",
            Kind::Export => "export",
            Kind::Step => "step",
            Kind::Blocking => "blocking",
            Kind::Ride => "ride",
            Kind::RideObject => "ride_object",
            Kind::Route => "route",
            Kind::RouteShape => "route_shape",
            Kind::RouteRecord => "route_record",
        }
    }

    pub fn from_key(k: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|x| x.key() == k)
    }

    /// The values of this kind that can be defaults, by their names in
    /// the kind's tool and in session files.
    pub fn keys(self) -> &'static [&'static str] {
        match self {
            Kind::Arrows => &["surface", "in_plane", "density", "scale", "length", "color"],
            Kind::Slice => &["count"],
            Kind::Iso => &["color"],
            Kind::Stream => &["count", "direction", "look", "arrowheads"],
            Kind::Clip => &["mode"],
            Kind::Region => &["cut"],
            Kind::FieldStyle => &[
                "mode",
                "bands",
                "lines",
                "line_count",
                "map",
                "reverse",
                "range",
            ],
            Kind::View => &[
                "render_mode",
                "mesh_look",
                "geometry_opacity",
                "projection",
                "show_blocks",
                "color_by",
                "hide_handles",
                "two_sided",
                "two_sided_mesh",
                "mesh_surface",
                "mesh_surface_lines",
                "mesh_surface_outer_only",
                "mesh_surface_color",
                "liquid",
                "environment",
                "exposure",
                "follow_view",
                "material",
                "shadows",
                "smooth",
                "crease_deg",
                "up",
                "floor",
                "sky",
                "sky_behind",
            ],
            Kind::Reference => &crate::derive::REFERENCE_KEYS,
            Kind::Rotation => &["rpm", "axis"],
            Kind::Parcels => &["size", "scale", "map", "reverse"],
            Kind::Particles => &[
                "form", "detail", "thin", "scale", "map", "reverse", "material",
            ],
            Kind::Player => &["rate", "loop"],
            Kind::Derived => &["mean"],
            Kind::Patches => &["feature_angle_deg", "normal_angle_deg", "brush_px"],
            Kind::Prepare => &["detect_angle_deg"],
            Kind::Monitor => &["plots", "x", "x_log", "follow"],
            Kind::Schlieren => &["look", "sensitivity", "angle", "line_of_sight"],
            Kind::Liquid => &["color", "thin"],
            Kind::Gas => &crate::gas::Start::KEYS,
            Kind::Export => &crate::export_look::KEYS,
            Kind::Step => &["preset", "angle_deg", "wall_per_part"],
            Kind::Blocking => &crate::blocking::LOOK_KEYS,
            Kind::Ride => &crate::ride::KEYS,
            Kind::RideObject => &crate::rider::KEYS,
            Kind::Route => &crate::route::KEYS,
            Kind::RouteShape => &crate::route_shape::SIZE_KEYS,
            Kind::RouteRecord => &crate::route_record::KEYS,
        }
    }

    /// The kind of a model item, `None` for items that are part of the
    /// mesh (patches, zones, cells) or have nothing to default.
    pub fn of_item(item: Item) -> Option<Kind> {
        Some(match item {
            Item::Arrows => Kind::Arrows,
            Item::Slice(_) => Kind::Slice,
            Item::Iso(_) => Kind::Iso,
            Item::Stream(_) => Kind::Stream,
            Item::Clip(_) => Kind::Clip,
            Item::Region(_) => Kind::Region,
            Item::Parcels => Kind::Parcels,
            Item::Schlieren => Kind::Schlieren,
            Item::Liquid => Kind::Liquid,
            Item::Gas => Kind::Gas,
            _ => return None,
        })
    }

    /// A fresh item of this kind as JSON, to check a value against.
    fn sample(self) -> Value {
        let o = [0.0; 3];
        let x = [1.0, 0.0, 0.0];
        let v = match self {
            Kind::Arrows => serde_json::to_value(Arrows::new("v")),
            Kind::Slice => serde_json::to_value(Slice::new(o, x)),
            Kind::Iso => serde_json::to_value(Iso {
                field: FieldChoice {
                    name: "v".into(),
                    component: crate::field::Component::Magnitude,
                },
                value: 0.0,
                enabled: true,
                color: Default::default(),
            }),
            Kind::Stream => serde_json::to_value(Stream::new("v", Seed::Line { from: o, to: x })),
            Kind::Clip => serde_json::to_value(Clip {
                targets: Default::default(),
                origin: o,
                normal: x,
                mode: ClipMode::Crinkle,
                enabled: true,
            }),
            Kind::Region => serde_json::to_value(Region::new(Shape::Sphere {
                center: o,
                radius: 1.0,
            })),
            Kind::FieldStyle => serde_json::to_value(FieldStyle::default()),
            Kind::View => serde_json::to_value(View::default()),
            Kind::Reference => serde_json::to_value(Reference::default()),
            Kind::Parcels => serde_json::to_value(ParcelView::new("p".into())),
            Kind::Particles => serde_json::to_value(ParticleView::new("p".into())),
            Kind::Rotation => serde_json::to_value(crate::turbo::Turning::default()),
            Kind::Player => serde_json::to_value(Playback::default()),
            Kind::Derived => serde_json::to_value(crate::derive::DerivedChoice::default()),
            Kind::Patches => serde_json::to_value(crate::patches::PickSettings::default()),
            Kind::Prepare => serde_json::to_value(crate::features::PrepareSettings::default()),
            Kind::Monitor => serde_json::to_value(crate::monitor::MonitorSpec::default()),
            Kind::Schlieren => serde_json::to_value(crate::schlieren::Image::default()),
            Kind::Liquid => serde_json::to_value(crate::liquid::Liquid::new("alpha")),
            Kind::Gas => serde_json::to_value(crate::gas::Start::default()),
            Kind::Export => serde_json::to_value(crate::export_look::ExportLook::default()),
            Kind::Step => serde_json::to_value(crate::step::StepSettings::default()),
            Kind::Blocking => serde_json::to_value(crate::blocking::Look::default()),
            Kind::Ride => serde_json::to_value(crate::ride::How::default()),
            Kind::RideObject => serde_json::to_value(crate::rider::Rider::default()),
            Kind::Route => serde_json::to_value(crate::route::Route::default()),
            Kind::RouteShape => serde_json::to_value(crate::route_shape::Sizes::default()),
            Kind::RouteRecord => serde_json::to_value(crate::route_record::Recording::default()),
        };
        v.unwrap_or(Value::Null)
    }

    /// Whether `value` fits key `key` of this kind: its type, and the
    /// limits the kind's tool checks.
    fn fits(self, key: &str, value: &Value) -> Result<(), String> {
        if !self.keys().contains(&key) {
            return Err(format!(
                "{key} cannot be a default of {}; these can: {}",
                self.key(),
                self.keys().join(", ")
            ));
        }
        // settings.toml has no null: a value at its built-in default is
        // forgotten instead.
        if value.is_null() {
            return Err(format!("{}.{key}: no value", self.key()));
        }
        let mut item = self.sample();
        if let Value::Object(o) = &mut item {
            o.insert(key.to_string(), value.clone());
        }
        let typed = match self {
            Kind::Arrows => serde_json::from_value::<Arrows>(item).map(|_| ()),
            Kind::Slice => serde_json::from_value::<Slice>(item).map(|_| ()),
            Kind::Iso => serde_json::from_value::<Iso>(item).map(|_| ()),
            Kind::Stream => serde_json::from_value::<Stream>(item).map(|_| ()),
            Kind::Clip => serde_json::from_value::<Clip>(item).map(|_| ()),
            Kind::Region => serde_json::from_value::<Region>(item).map(|_| ()),
            Kind::FieldStyle => serde_json::from_value::<FieldStyle>(item).map(|_| ()),
            Kind::View => serde_json::from_value::<View>(item).map(|_| ()),
            Kind::Reference => serde_json::from_value::<Reference>(item).map(|_| ()),
            Kind::Parcels => serde_json::from_value::<ParcelView>(item).map(|_| ()),
            Kind::Particles => serde_json::from_value::<ParticleView>(item).map(|_| ()),
            Kind::Rotation => serde_json::from_value::<crate::turbo::Turning>(item)
                .map_err(|e| e.to_string())
                .and_then(|t| {
                    crate::turbo::Rotation {
                        zones: vec![t],
                        frame: None,
                    }
                    .check()
                })
                .map_err(serde::de::Error::custom),
            Kind::Player => serde_json::from_value::<Playback>(item).map(|_| ()),
            Kind::Derived => {
                serde_json::from_value::<crate::derive::DerivedChoice>(item).map(|_| ())
            }
            Kind::Patches => {
                serde_json::from_value::<crate::patches::PickSettings>(item).map(|_| ())
            }
            Kind::Prepare => {
                serde_json::from_value::<crate::features::PrepareSettings>(item).map(|_| ())
            }
            Kind::Monitor => {
                serde_json::from_value::<crate::monitor::MonitorSpec>(item).map(|_| ())
            }
            Kind::Schlieren => serde_json::from_value::<crate::schlieren::Image>(item)
                .map_err(|e| e.to_string())
                .and_then(|i| i.check())
                .map_err(serde::de::Error::custom),
            Kind::Liquid => serde_json::from_value::<crate::liquid::Liquid>(item).map(|_| ()),
            Kind::Gas => serde_json::from_value::<crate::gas::Start>(item)
                .map_err(|e| e.to_string())
                .and_then(|g| g.check())
                .map_err(serde::de::Error::custom),
            Kind::Export => serde_json::from_value::<crate::export_look::ExportLook>(item)
                .map_err(|e| e.to_string())
                .and_then(|l| l.check())
                .map_err(serde::de::Error::custom),
            Kind::Step => serde_json::from_value::<crate::step::StepSettings>(item).map(|_| ()),
            Kind::Blocking => serde_json::from_value::<crate::blocking::Look>(item)
                .map_err(|e| e.to_string())
                .and_then(|l| l.check())
                .map_err(serde::de::Error::custom),
            Kind::Ride => serde_json::from_value::<crate::ride::How>(item)
                .map_err(|e| e.to_string())
                .and_then(|h| h.problem().map_or(Ok(()), Err))
                .map_err(serde::de::Error::custom),
            Kind::RideObject => serde_json::from_value::<crate::rider::Rider>(item)
                .map_err(|e| e.to_string())
                .and_then(|r| r.problem().map_or(Ok(()), Err))
                .map_err(serde::de::Error::custom),
            Kind::Route => serde_json::from_value::<crate::route::Route>(item)
                .map_err(|e| e.to_string())
                .and_then(|r| r.problem().map_or(Ok(()), Err))
                .map_err(serde::de::Error::custom),
            Kind::RouteShape => serde_json::from_value::<crate::route_shape::Sizes>(item)
                .map_err(|e| e.to_string())
                .and_then(|r| r.problem().map_or(Ok(()), Err))
                .map_err(serde::de::Error::custom),
            Kind::RouteRecord => serde_json::from_value::<crate::route_record::Recording>(item)
                .map_err(|e| e.to_string())
                .and_then(|r| r.problem().map_or(Ok(()), Err))
                .map_err(serde::de::Error::custom),
        };
        typed.map_err(|e| format!("{}.{key} = {value}: {e}", self.key()))?;
        let number = value.as_f64().unwrap_or(f64::NAN);
        let within = |lo: f64, hi: f64| {
            if (lo..=hi).contains(&number) {
                Ok(())
            } else {
                Err(format!(
                    "{}.{key} = {value} is outside {lo} to {hi}",
                    self.key()
                ))
            }
        };
        match (self, key) {
            (Kind::Arrows, "density") => within(
                crate::glyph::MIN_DENSITY as f64,
                crate::glyph::MAX_DENSITY as f64,
            ),
            (Kind::Arrows, "scale") if number <= 0.0 => {
                Err(format!("arrows.scale = {value} must be above 0"))
            }
            (Kind::Arrows, "scale") => within(0.0, crate::glyph::MAX_SCALE),
            (Kind::Particles, "scale") if number <= 0.0 => {
                Err(format!("particles.scale = {value} must be above 0"))
            }
            (Kind::Particles, "scale") => within(0.0, crate::particles::MAX_SCALE),
            (Kind::Particles, "detail") if !matches!(number as u32, 1 | 2 | 4) => {
                Err(format!("particles.detail = {value} is not 1, 2 or 4"))
            }
            (Kind::Parcels, "scale") if number <= 0.0 => {
                Err(format!("parcels.scale = {value} must be above 0"))
            }
            (Kind::Parcels, "scale") => within(0.0, crate::parcel::MAX_SCALE),
            (Kind::Patches, "feature_angle_deg" | "normal_angle_deg") => {
                within(0.0, crate::patches::MAX_GROW_ANGLE_DEG)
            }
            (Kind::Prepare, "detect_angle_deg") => within(
                crate::features::MIN_DETECT_DEG,
                crate::features::MAX_DETECT_DEG,
            ),
            (Kind::Step, "angle_deg") => within(
                murmel_mesh::step::MIN_ANGLE_DEG,
                murmel_mesh::step::MAX_ANGLE_DEG,
            ),
            (Kind::Patches, "brush_px") => {
                within(crate::patches::MIN_BRUSH_PX, crate::patches::MAX_BRUSH_PX)
            }
            (Kind::Player, "rate") => within(crate::series::MIN_RATE, crate::series::MAX_RATE),
            (Kind::Slice, "count") => within(1.0, crate::extract::MAX_SERIES as f64),
            (Kind::Stream, "count") => within(
                crate::stream::MIN_COUNT as f64,
                crate::stream::MAX_COUNT as f64,
            ),
            (Kind::FieldStyle, "bands") => within(
                crate::field::MIN_BANDS as f64,
                crate::field::MAX_BANDS as f64,
            ),
            (Kind::FieldStyle, "line_count") => within(1.0, crate::field::MAX_LINES as f64),
            (Kind::FieldStyle | Kind::Parcels | Kind::Particles, "map") => match value.as_str() {
                Some(m) if crate::colormap::get(m).is_none() => Err(format!(
                    "no colour map {m}; there are {}",
                    crate::colormap::ids().join(", ")
                )),
                _ => Ok(()),
            },
            (Kind::Reference, "density" | "velocity" | "viscosity" | "c_mu") if number <= 0.0 => {
                Err(format!("reference.{key} = {value} must be above 0"))
            }
            (Kind::Reference, _) => {
                within(-crate::derive::MAX_REFERENCE, crate::derive::MAX_REFERENCE)
            }
            (Kind::View, "exposure") => within(
                f64::from(crate::look::MIN_EXPOSURE),
                f64::from(crate::look::MAX_EXPOSURE),
            ),
            (Kind::View | Kind::Particles, "material") => {
                match serde_json::from_value::<crate::look::Material>(value.clone()) {
                    Ok(m) if m.checked() == m => Ok(()),
                    _ => Err(format!(
                        "{}.material = {value}: metallic, roughness and the clear coat are 0 to 1, the opacity {} to 1",
                        self.key(),
                        crate::look::MIN_OPACITY
                    )),
                }
            }
            (Kind::View, "shadows") => {
                match serde_json::from_value::<crate::look::Shadows>(value.clone()) {
                    Ok(v) if v.checked() == v => Ok(()),
                    _ => Err(format!(
                        "view.shadows = {value}: azimuth -180 to 180, elevation {} to 90, occlusion 0 to 1",
                        crate::look::MIN_ELEVATION
                    )),
                }
            }
            (Kind::View, "crease_deg") => within(0.0, 180.0),
            (Kind::View, "floor") => {
                match serde_json::from_value::<crate::look::Floor>(value.clone()) {
                    Ok(v) if v.checked() == v => Ok(()),
                    _ => Err(format!(
                        "view.floor = {value}: shown, a material and a height within {}",
                        crate::look::MAX_FLOOR_HEIGHT
                    )),
                }
            }
            (Kind::View, "geometry_opacity") => {
                within(f64::from(crate::geometry::MIN_OPACITY), 1.0)
            }
            (Kind::View, "color_by") if !START_COLORS.iter().any(|c| json_is(value, c.key())) => {
                Err(format!(
                    "view.color_by = {value}: the window starts with {}; quality, field and category belong to a mesh",
                    START_COLORS.map(|c| c.key()).join(", ")
                ))
            }
            // A fixed range belongs to one field.
            (Kind::FieldStyle, "range") if value.is_object() => Err(
                "a fixed range belongs to one field; a default range is field, shown or symmetric"
                    .into(),
            ),
            _ => Ok(()),
        }
    }
}

fn json_is(v: &Value, s: &str) -> bool {
    v.as_str() == Some(s)
}

/// How the mesh is drawn, as a default for when the window starts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub render_mode: RenderMode,
    pub mesh_look: MeshLook,
    /// The opacity of the see-through geometry (25 % unless changed).
    #[serde(default = "see_through_opacity")]
    pub geometry_opacity: f32,
    pub projection: Projection,
    /// Whether the boxes of an overview's blocks show.
    #[serde(default)]
    pub show_blocks: bool,
    /// The colouring the window starts with (the window's own start is
    /// patch, the maintainer's card of 2026-11-30): solid, patch, role,
    /// cell_type or zone; quality, field and category belong to a mesh.
    #[serde(default)]
    pub color_by: ColorBy,
    /// Whether the window starts with the plane handles and their
    /// outline hidden (`display.handles`).
    #[serde(default)]
    pub hide_handles: bool,
    /// Whether surfaces show another colour from inside, and whether a
    /// volume mesh does too ([`crate::sides`]).
    #[serde(default = "follows")]
    pub two_sided: bool,
    #[serde(default)]
    pub two_sided_mesh: bool,
    /// Whether a volume mesh opens as its surface, and how that is drawn
    /// ([`crate::mesh_surface`]).
    #[serde(default)]
    pub mesh_surface: bool,
    #[serde(default)]
    pub mesh_surface_lines: crate::mesh_surface::SurfaceLines,
    #[serde(default)]
    pub mesh_surface_outer_only: bool,
    #[serde(default)]
    pub mesh_surface_color: crate::mesh_surface::SurfacePaint,
    /// Whether a two-phase result opens with its liquid shown
    /// ([`crate::liquid`]).
    #[serde(default)]
    pub liquid: bool,
    /// The render settings the window starts with ([`crate::look`]).
    #[serde(default)]
    pub environment: crate::look::Environment,
    #[serde(default)]
    pub exposure: f32,
    #[serde(default = "follows")]
    pub follow_view: bool,
    #[serde(default)]
    pub material: crate::look::Material,
    #[serde(default)]
    pub shadows: crate::look::Shadows,
    #[serde(default = "follows")]
    pub smooth: bool,
    #[serde(default = "creases")]
    pub crease_deg: f32,
    #[serde(default)]
    pub up: crate::look::UpAxis,
    #[serde(default)]
    pub floor: crate::look::Floor,
    /// The file of a sky of your own ([`crate::sky`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sky: Option<std::path::PathBuf>,
    #[serde(default)]
    pub sky_behind: bool,
}

fn creases() -> f32 {
    crate::look::CREASE_DEG
}

fn follows() -> bool {
    true
}

impl Default for View {
    fn default() -> Self {
        View {
            render_mode: RenderMode::default(),
            mesh_look: MeshLook::default(),
            geometry_opacity: crate::geometry::SEE_THROUGH,
            projection: Projection::default(),
            show_blocks: false,
            color_by: ColorBy::default(),
            hide_handles: false,
            two_sided: true,
            two_sided_mesh: false,
            mesh_surface: false,
            mesh_surface_lines: Default::default(),
            mesh_surface_outer_only: false,
            mesh_surface_color: Default::default(),
            liquid: false,
            environment: crate::look::Environment::default(),
            exposure: 0.0,
            follow_view: true,
            material: crate::look::Material::default(),
            shadows: crate::look::Shadows::default(),
            smooth: true,
            crease_deg: crate::look::CREASE_DEG,
            up: crate::look::UpAxis::default(),
            floor: crate::look::Floor::default(),
            sky: None,
            sky_behind: false,
        }
    }
}

fn see_through_opacity() -> f32 {
    crate::geometry::SEE_THROUGH
}

/// The colour modes the window can start with.
pub const START_COLORS: [ColorBy; 5] = [
    ColorBy::Solid,
    ColorBy::Patch,
    ColorBy::Role,
    ColorBy::CellType,
    ColorBy::Zone,
];

impl View {
    /// The session's view now.
    pub fn of(s: &Session) -> View {
        View {
            render_mode: s.display.render_mode,
            mesh_look: s.display.mesh_look,
            geometry_opacity: s.display.geometry.opacity,
            projection: s.camera.projection,
            show_blocks: s.display.show_blocks,
            hide_handles: s.display.hide_handles,
            two_sided: s.display.sides.on,
            two_sided_mesh: s.display.sides.mesh,
            // (without a mesh nothing shows: what meshes open as)
            mesh_surface: match &s.mesh {
                Some(_) => s.display.mesh_surface_on(),
                None => s.display.start_surface,
            },
            mesh_surface_lines: s.display.mesh_surface.lines,
            mesh_surface_outer_only: s.display.mesh_surface.outer_only,
            mesh_surface_color: s.display.mesh_surface.color,
            liquid: match &s.mesh {
                Some(_) => s.display.liquid_shown(),
                None => s.display.start_liquid.is_some(),
            },
            environment: s.look.environment,
            exposure: s.look.exposure,
            follow_view: s.look.follow_view,
            material: s.look.material,
            shadows: s.look.shadows,
            smooth: s.look.smooth,
            crease_deg: s.look.crease_deg,
            up: s.look.up,
            floor: s.look.floor,
            sky: s.sky.as_ref().map(|k| k.path.clone()),
            sky_behind: s.look.sky_behind,
            // A colouring of one mesh (quality, field, category) keeps
            // the start colouring as it is.
            color_by: if START_COLORS.contains(&s.display.color_by) {
                s.display.color_by
            } else {
                s.defaults.apply(Kind::View, View::default()).color_by
            },
        }
    }

    /// Put this view in place in `s`.
    pub fn put(self, s: &mut Session) {
        s.display.render_mode = self.render_mode;
        s.display.mesh_look = self.mesh_look;
        s.display.geometry.opacity = crate::geometry::opacity(self.geometry_opacity);
        s.camera.projection = self.projection;
        s.display.show_blocks = self.show_blocks;
        s.display.hide_handles = self.hide_handles;
        s.display.sides.on = self.two_sided;
        s.display.sides.mesh = self.two_sided_mesh;
        s.display.start_surface = self.mesh_surface;
        s.display.mesh_surface.lines = self.mesh_surface_lines;
        s.display.mesh_surface.outer_only = self.mesh_surface_outer_only;
        s.display.mesh_surface.color = self.mesh_surface_color;
        s.display.start_liquid = self.liquid.then(|| {
            let l = crate::liquid::Liquid::new("");
            s.defaults.apply(Kind::Liquid, l)
        });
        s.look = crate::look::Look {
            environment: self.environment,
            exposure: self.exposure,
            follow_view: self.follow_view,
            material: self.material,
            shadows: self.shadows,
            smooth: self.smooth,
            crease_deg: self.crease_deg,
            up: self.up,
            floor: self.floor,
            sky_behind: self.sky_behind,
        }
        .checked();
        if let Some(p) = &self.sky
            && s.sky.as_ref().is_none_or(|k| k.path != *p)
        {
            s.sky = crate::sky::Sky::read(p).ok().map(std::sync::Arc::new);
        }
        // (a file that is gone leaves the built-in one)
        s.without_sky();
        if START_COLORS.contains(&self.color_by) {
            s.display.color_by = self.color_by;
        }
    }
}

/// Start `s` from the default view (the window, the command line and
/// the MCP server call it once their settings are read).
pub fn start_view(s: &mut Session) {
    let v = s.defaults.apply(Kind::View, View::of(s));
    v.put(s);
}

/// The defaults by kind and key (`[defaults.<kind>]` in settings.toml).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Defaults(pub BTreeMap<String, Map<String, Value>>);

impl Defaults {
    pub fn is_empty(&self) -> bool {
        self.0.values().all(Map::is_empty)
    }

    /// The default of `key` of `kind`, if one is saved.
    pub fn get(&self, kind: Kind, key: &str) -> Option<&Value> {
        self.0.get(kind.key())?.get(key)
    }

    /// The defaults of `kind`.
    pub fn of(&self, kind: Kind) -> Option<&Map<String, Value>> {
        self.0.get(kind.key()).filter(|m| !m.is_empty())
    }

    /// `item` with the defaults of `kind` laid over it, one value at a
    /// time; a value that does not fit (a file edited by hand) is left
    /// out, so the item stays whole.
    pub fn apply<T: Serialize + DeserializeOwned>(&self, kind: Kind, item: T) -> T {
        let Some(over) = self.of(kind) else {
            return item;
        };
        let Ok(mut json) = serde_json::to_value(&item) else {
            return item;
        };
        let mut out = item;
        for (key, value) in over {
            if kind.fits(key, value).is_err() {
                continue;
            }
            let mut next = json.clone();
            if let Value::Object(o) = &mut next {
                o.insert(key.clone(), value.clone());
            }
            if let Ok(t) = serde_json::from_value::<T>(next.clone()) {
                out = t;
                json = next;
            }
        }
        out
    }

    /// Keep `value` as the default of `key` of `kind`, once it fits.
    pub fn set(&mut self, kind: Kind, key: &str, value: Value) -> Result<(), String> {
        kind.fits(key, &value)?;
        self.0
            .entry(kind.key().to_string())
            .or_default()
            .insert(key.to_string(), value);
        Ok(())
    }

    /// Forget the default of `key` of `kind`, every default of `kind`
    /// (`key` `None`), or all (`kind` `None`); how many were forgotten.
    pub fn reset(&mut self, kind: Option<Kind>, key: Option<&str>) -> usize {
        let before = self.count();
        match (kind, key) {
            (None, _) => self.0.clear(),
            (Some(k), None) => {
                self.0.remove(k.key());
            }
            (Some(k), Some(key)) => {
                if let Some(m) = self.0.get_mut(k.key()) {
                    m.remove(key);
                }
            }
        }
        self.0.retain(|_, m| !m.is_empty());
        before - self.count()
    }

    /// How many values are saved.
    pub fn count(&self) -> usize {
        self.0.values().map(Map::len).sum()
    }

    /// The defaults as rows of (kind, key, value), in kind order.
    pub fn rows(&self) -> Vec<(Kind, String, Value)> {
        Kind::ALL
            .into_iter()
            .flat_map(|k| {
                self.of(k)
                    .into_iter()
                    .flatten()
                    .map(move |(key, v)| (k, key.clone(), v.clone()))
            })
            .collect()
    }
}

/// The values of `keys` (all the kind's when empty) of `item` as JSON
/// (`item` is an item of `kind`, already serialised). A key the item
/// leaves out is at its built-in default: `None` for it, so saving it
/// forgets the default instead.
pub fn values_of(kind: Kind, item: &Value, keys: &[String]) -> Vec<(String, Option<Value>)> {
    let wanted: Vec<String> = if keys.is_empty() {
        kind.keys().iter().map(|k| k.to_string()).collect()
    } else {
        keys.to_vec()
    };
    wanted
        .into_iter()
        .map(|k| {
            let v = item.get(&k).cloned();
            (k, v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glyph::{ArrowColor, Length};
    use serde_json::json;

    /// Invariant: a saved default is where a new item of its kind starts
    /// (here arrows: density, length and colour) while the rest keeps the
    /// built-in values; a value that does not fit (a key that is not a
    /// default, a wrong type, outside the tool's limits, a fixed range)
    /// is refused when set and left out when applied (a file edited by
    /// hand), and reset forgets one value, a kind or all. Breaks when
    /// defaults reach values tied to one mesh or a bad file breaks every
    /// new item.
    #[test]
    fn defaults_start_new_items() {
        let mut d = Defaults::default();
        assert!(d.is_empty());
        d.set(Kind::Arrows, "density", json!(60)).unwrap();
        d.set(Kind::Arrows, "length", json!("equal")).unwrap();
        d.set(Kind::Arrows, "color", json!("solid")).unwrap();
        let a = d.apply(Kind::Arrows, Arrows::new("velocity"));
        assert_eq!(a.density, 60);
        assert_eq!(a.length, Length::Equal);
        assert_eq!(a.color, ArrowColor::Solid);
        assert_eq!(a.field, "velocity");
        assert_eq!(a.scale, 1.0);
        for (kind, key, value) in [
            (Kind::Arrows, "field", json!("p")),
            (Kind::Arrows, "density", json!("many")),
            (Kind::Arrows, "density", json!(201)),
            (Kind::Arrows, "scale", json!(0.0)),
            (Kind::Slice, "origin", json!([0, 0, 0])),
            (Kind::FieldStyle, "map", json!("lava")),
            (
                Kind::FieldStyle,
                "range",
                json!({"fixed": {"min": 0, "max": 1}}),
            ),
            (Kind::FieldStyle, "map", Value::Null),
            (Kind::Stream, "count", json!(0)),
        ] {
            assert!(d.set(kind, key, value.clone()).is_err(), "{key} = {value}");
        }
        // Edited by hand: the bad value is left out, the rest applies.
        d.0.get_mut("arrows")
            .unwrap()
            .insert("scale".into(), json!(-3));
        let a = d.apply(Kind::Arrows, Arrows::new("velocity"));
        assert_eq!((a.density, a.scale), (60, 1.0));
        // Another kind is untouched; the field style and view apply too.
        d.set(Kind::FieldStyle, "bands", json!(12)).unwrap();
        d.set(Kind::FieldStyle, "range", json!("shown")).unwrap();
        d.set(Kind::View, "render_mode", json!("wireframe"))
            .unwrap();
        let st = d.apply(Kind::FieldStyle, FieldStyle::default());
        assert_eq!(st.bands, 12);
        assert_eq!(st.range, crate::field::RangeMode::Shown);
        let v = d.apply(Kind::View, View::default());
        assert_eq!(v.render_mode, RenderMode::Wireframe);
        let s = d.apply(Kind::Slice, Slice::new([0.0; 3], [0.0, 0.0, 1.0]));
        assert_eq!(s, Slice::new([0.0; 3], [0.0, 0.0, 1.0]));
        // Through TOML and back, as settings.toml keeps them.
        let text = toml::to_string(&d).unwrap();
        let back: Defaults = toml::from_str(&text).unwrap();
        assert_eq!(back.rows(), d.rows());
        // Reset one, a kind, all.
        assert_eq!(d.reset(Some(Kind::Arrows), Some("color")), 1);
        assert!(d.get(Kind::Arrows, "color").is_none());
        assert_eq!(d.reset(Some(Kind::Arrows), None), 3);
        assert!(d.of(Kind::Arrows).is_none());
        assert_eq!(d.reset(None, None), 3);
        assert!(d.is_empty());
    }

    /// Invariant: every key a kind offers fits a fresh item of that kind
    /// with that item's own value, and every kind's key is reachable from
    /// its tool's name. Breaks when a field is renamed and its default
    /// silently stops applying.
    #[test]
    fn every_key_fits_its_kind() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_key(kind.key()), Some(kind));
            let sample = kind.sample();
            let full = match kind {
                // Values a fresh item leaves out (at their defaults).
                Kind::Arrows => json!({"surface": false, "in_plane": false, "density": 40,
                                      "scale": 1.0, "length": "floor", "color": "magnitude"}),
                Kind::Slice => json!({"count": 1}),
                Kind::Iso => json!({"color": "solid"}),
                Kind::Stream => json!({"count": 20, "direction": "both", "look": "lines",
                                      "arrowheads": false}),
                Kind::Region => json!({"cut": "crinkle"}),
                Kind::FieldStyle => json!({"map": "viridis"}),
                Kind::Parcels => json!({"size": "diameter", "scale": 2.0, "map": "inferno",
                                       "reverse": true}),
                Kind::Particles => json!({"form": "surface", "detail": 4, "thin": true,
                                         "scale": 2.0, "map": "inferno", "reverse": true,
                                         "material": crate::look::Preset::Water.material()}),
                Kind::Export => json!({"width": 1920, "height": 1080, "scale": 2.0,
                                      "color": "#FFFFFF", "top": "#000000", "bottom": "#FFFFFF",
                                      "angle": 45.0, "theme": "light", "dpi": 300.0,
                                      "line_width": 2.0, "title": "{file}",
                                      "texts": [{"text": "Re 167", "at": "right"}],
                                      "timestamp_pattern": "%d.%m.%Y", "overlay_scale": 1.5,
                                      "logo": "logo.svg", "watermark": "DRAFT",
                                      "watermark_color": "#FF0000", "supersample": 2,
                                      "print_width": 85.0, "print_height": 60.0,
                                      "paper": "a4", "format": "tiff", "jpeg_quality": 75}),
                Kind::Step => json!({"angle_deg": 3.0}),
                Kind::View => json!({"sky": "harbour.hdr"}),
                Kind::RideObject => json!({"own": {"path": "/a/b.stl", "nose": "+x", "top": "+z"},
                                          "color": "#FF0000", "material": "chrome"}),
                _ => sample.clone(),
            };
            for key in kind.keys() {
                let value = sample
                    .get(*key)
                    .or_else(|| full.get(*key))
                    .unwrap_or_else(|| panic!("{}.{key} not in the item", kind.key()));
                kind.fits(key, value)
                    .unwrap_or_else(|e| panic!("{}.{key}: {e}", kind.key()));
            }
        }
    }
}
