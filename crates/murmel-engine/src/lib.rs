//! The engine of MurmelCraft: everything the viewer knows and does without
//! a window or a GPU. The scene (the open mesh and its triangulated
//! surface), the camera, the tool journal (undo and redo), the navigation bindings, the design tokens, the
//! settings files and session files, and the translations. Front ends (the egui window, the CLI, the MCP server)
//! change this state only through the tools of `murmel-tools`.

pub mod animation;
mod bins;
pub mod block_boxes;
pub mod blocking;
pub mod blocks;
pub mod calc;
pub mod camera;
pub mod chart;
pub mod checked;
pub mod clip;
pub mod colormap;
pub mod convert;
pub mod cube;
pub mod cut_blocks;
pub mod cutout;
pub mod datum;
pub mod defaults;
pub mod derive;
pub mod device;
pub mod display;
pub mod export_look;
pub mod extract;
pub mod features;
pub mod field;
pub mod flow_space;
pub mod foehn;
pub mod geometry;
pub mod glyph;
mod gradient;
pub mod heal;
pub mod help;
pub mod history;
pub mod i18n;
pub mod inspect;
pub mod journal;
pub mod keys;
pub mod legend;
pub mod look;
pub mod measure;
pub mod memory;
pub mod monitor;
pub mod navigation;
pub mod origin;
pub mod parcel;
pub mod particles;
pub mod patch_colors;
pub mod patches;
pub mod pick;
pub mod porous;
pub mod porous_housing;
pub mod prepare;
pub mod preview;
pub mod preview_cache;
pub mod probe_blocks;
pub mod quality;
pub mod recent;
pub mod region;
pub mod runjsonl;
pub mod runlog;
pub mod schlieren;
pub mod search_history;
pub mod series;
pub mod session;
pub mod session_file;
pub mod settings;
pub mod sight;
pub mod slice_preview;
pub mod spacemouse;
pub mod step;
pub mod steps_range;
pub mod stream;
pub mod stream_blocks;
pub mod surface;
pub mod surface_values;
pub mod targets;
mod tets;
pub mod theme;
pub mod turbo;
pub mod walls;
pub mod zones;

pub use camera::{Camera, Projection, ScreenAxis, StandardView};
pub use clip::{Clip, ClipMode};
pub use cube::{CubeSettings, Placement};
pub use defaults::Defaults;
pub use display::{ColorBy, Display, Item, PickTarget, RenderMode, Visibility};
pub use extract::{Iso, IsoColor, MeshLook, Slice};
pub use field::{FieldChoice, FieldMode, FieldPaint, FieldSet, FieldStyle, RangeMode};
pub use glyph::Arrows;
pub use journal::{Journal, Snapshot};
pub use legend::Legend;
pub use measure::{Anchor, MeasureKind, Measurement, Probe, SnapKind};
pub use navigation::Navigation;
pub use quality::{Metric, Quality};
pub use region::{Region, RegionCells, Shape};
pub use session::{
    Drawn, Fit, Loaded, OpenMesh, OpenMode, Session, StepAhead, Validity, load, load_checked,
    load_with,
};
pub use session_file::SessionFile;
pub use stream::{Direction, Look, Seed, Stream};
pub use surface::Surface;
pub use theme::{MeshColors, Rgb, Theme, Tokens};
