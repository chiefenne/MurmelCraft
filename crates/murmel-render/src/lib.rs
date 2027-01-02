//! The wgpu renderer of MurmelCraft. The window and `view.screenshot` use
//! the same [`MeshRenderer`]: it draws into its own texture (4x MSAA,
//! resolved to sRGB), which the window shows as an image and a screenshot
//! copies to a PNG. So every view the window can show is testable headless.
//! Exported pictures (`export.image`, `export.movie`) add a transparent
//! background, lines wider than one pixel and the overlays of [`overlay`]
//! (legend and axis triad), drawn on the CPU.

mod bvh;
pub mod gas;
pub mod overlay;
mod particles;
pub mod porous;
mod refract;
pub use refract::LAYERS as CLEAR_LAYERS;
mod rider;
mod shadow;
mod sight;
mod sky;
mod smooth;
mod trace;

pub use trace::{Trace, Watch};

use std::fmt;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use murmel_engine::{Camera, Surface};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
/// Largest screenshot side, to keep one call within memory.
pub const MAX_SIDE: u32 = 8192;

/// A render failure with its diagnostic code (`RENDER001` …).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderError {
    pub code: &'static str,
    pub message: String,
}

impl RenderError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for RenderError {}

/// The codes this crate reports, for `diag.codes`.
pub const CODES: &[(&str, &str, &str)] = &[
    (
        "RENDER001",
        "No GPU adapter was found (no driver, or no software renderer such as Mesa lavapipe).",
        "Install a Vulkan, Metal or DirectX 12 driver; on a headless Linux machine install mesa-vulkan-drivers.",
    ),
    (
        "RENDER002",
        "The GPU device could not be created or lost during rendering.",
        "Run again; set WGPU_BACKEND to choose another backend.",
    ),
    (
        "RENDER003",
        "The screenshot size is outside 1 to 8192 pixels per side.",
        "Pass width and height between 1 and 8192.",
    ),
    (
        "RENDER004",
        "The PNG could not be written.",
        "Check that the folder exists and is writable.",
    ),
    (
        "RENDER005",
        "The font of the overlays (Inter) could not be read.",
        "Rebuild MurmelCraft; assets/fonts/Inter-Regular.ttf is part of the build.",
    ),
    (
        "RENDER006",
        "The GPU refused a step of drawing the view (a wgpu validation error, or out of GPU memory); the window goes on, but the view may lack what that step drew.",
        "Report it with the message; hiding parts of the mesh or a region of it draws less.",
    ),
];

/// The errors of a device that no error scope takes, kept for the window
/// to show (RENDER006) instead of wgpu's default, which ends the program
/// and loses the session. The first since the last [`GpuErrors::take`] is
/// kept: the errors after it mostly follow from it.
#[derive(Clone, Default)]
pub struct GpuErrors(std::sync::Arc<std::sync::Mutex<Option<String>>>);

impl GpuErrors {
    /// Catch the errors of `device` from now on.
    pub fn catch(device: &wgpu::Device) -> GpuErrors {
        let errors = GpuErrors::default();
        let keep = errors.clone();
        device.on_uncaptured_error(std::sync::Arc::new(move |e: wgpu::Error| keep.keep(&e)));
        errors
    }

    fn keep(&self, e: &wgpu::Error) {
        let mut first = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if first.is_none() {
            *first = Some(e.to_string());
        }
    }

    /// The first error caught since the last call, if any.
    pub fn take(&self) -> Option<RenderError> {
        let mut first = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        first.take().map(|m| RenderError::new("RENDER006", m))
    }
}

/// A GPU device for offscreen work.
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter: String,
}

impl Gpu {
    /// The first adapter wgpu finds (`WGPU_BACKEND` and
    /// `WGPU_ADAPTER_NAME` choose), software renderers included.
    pub fn headless() -> Result<Gpu, RenderError> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(|e| RenderError::new("RENDER001", format!("no GPU adapter: {e}")))?;
        let info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("murmel-headless"),
            required_limits: wgpu::Limits {
                // what a traced picture holds of the model (trace.rs)
                max_buffer_size: adapter.limits().max_buffer_size,
                max_storage_buffer_binding_size: adapter.limits().max_storage_buffer_binding_size,
                ..wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits())
            },
            ..Default::default()
        }))
        .map_err(|e| RenderError::new("RENDER002", format!("no device: {e}")))?;
        Ok(Gpu {
            device,
            queue,
            adapter: format!("{} · {:?}", info.name, info.backend),
        })
    }

    /// The process's one offscreen device, made on first use and kept to
    /// the end. Offscreen renders (screenshots, render tests) share it
    /// instead of each creating and dropping its own instance: Mesa 26
    /// lavapipe crashed (SIGSEGV) when render tests created and destroyed
    /// devices on several threads at once (docs/pitfalls.md).
    pub fn shared() -> Result<&'static std::sync::Mutex<Gpu>, RenderError> {
        static GPU: std::sync::OnceLock<Result<std::sync::Mutex<Gpu>, RenderError>> =
            std::sync::OnceLock::new();
        GPU.get_or_init(|| Gpu::headless().map(std::sync::Mutex::new))
            .as_ref()
            .map_err(Clone::clone)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    to_eye: [f32; 4],
    params: [f32; 4],
    bg_top: [f32; 4],
    bg_bottom: [f32; 4],
    field: [f32; 4],
    field_mode: [f32; 4],
    contour: [f32; 4],
    selection: [f32; 4],
    clip_planes: [[f32; 4]; MAX_PREVIEW_PLANES],
    clip_count: [f32; 4],
    /// x: the opacity of the geometry's faces.
    alpha: [f32; 4],
    /// What each preview plane cuts: 1 the geometries, 2 the results, 3
    /// both (four planes to a vector).
    clip_kinds: [[f32; 4]; 2],
    /// The cutouts, four vectors each: the centre relative to the
    /// surface's origin with the shape and flags in w (1 box, 2 sphere, 3
    /// cylinder; + 4 inverted, + 8 cuts the geometries, + 16 the
    /// results), then the axes u, v, w with the half sizes along them.
    cutouts: [[f32; 4]; 4 * MAX_CUTOUTS],
    /// x: the cutouts in use.
    cutout_count: [f32; 4],
    /// The tile of a larger picture this frame draws ([`Tile::ndc`]):
    /// x, y its scale and z, w its centre in the whole picture's
    /// coordinates; (1, 1, 0, 0) for a whole picture.
    tile: [f32; 4],
    /// The render settings ([`murmel_engine::look`]): x the environment
    /// (0 the head light), y the exposure in stops, z 1 when the lights
    /// follow the view.
    look: [f32; 4],
    /// The camera's right, up and towards-the-viewer axes.
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    cam_back: [f32; 4],
    /// The materials drawn, three vectors each
    /// ([`murmel_engine::look::Material::uniform`]).
    materials: [[f32; 4]; 3 * MAX_MATERIALS],
    /// The shadows ([`shadow`], look.wgsl): x 1 when the sun's map
    /// holds its shadows, y the ambient occlusion's strength (0 without
    /// its maps), z 1 for the ground, w the scene's radius.
    shadow: [f32; 4],
    /// Towards the sun in the model; w the tangent of the light's half
    /// size.
    sun: [f32; 4],
    /// Towards the sun in the lights' frame.
    sun_env: [f32; 4],
    /// The texels of the sun's and the occlusion maps, how far the
    /// ambient occlusion reaches, and how much the ground shows (0 seen
    /// from below).
    shadow_texel: [f32; 4],
    /// The ground's centre (xyz) and half size (w).
    ground: [f32; 4],
    /// The model's up direction and the right of the lights that stay
    /// with it ([`murmel_engine::look::UpAxis`]).
    up: [f32; 4],
    up_right: [f32; 4],
    /// The floor's centre (xyz) and half size (w), its material, and its
    /// colour with how much of it shows.
    floor_at: [f32; 4],
    floor_material: [[f32; 4]; 3],
    floor_color: [f32; 4],
    sun_proj: [[f32; 4]; 4],
    ao_proj: [[[f32; 4]; 4]; shadow::AO_DIRS],
    ao_dir: [[f32; 4]; shadow::AO_DIRS],
    /// The blocking's depth cues ([`murmel_engine::blocking::Look`]): x
    /// how much of the background a hidden edge takes on, y the depth
    /// fade, z the dash of hidden edges in pixels (0: solid), w the halo
    /// in pixels on each side.
    blocks: [f32; 4],
    /// x, y the distances from the eye of the blocking's nearest and
    /// farthest points (the fade runs between them), z how far a halo is
    /// pushed back from the eye.
    blocks_depth: [f32; 4],
    /// The object in front of a ride: its place and its material
    /// ([`rider`]).
    rider: [[f32; 4]; 4],
    rider_material: [[f32; 4]; 3],
    /// The SPH liquid's material.
    particle_material: [[f32; 4]; 3],
    /// From clip space back to the model (refract.wgsl).
    view_inverse: [[f32; 4]; 4],
    /// x: 1 on a see-through background; y: the size of an SPH particle.
    view_kind: [f32; 4],
    /// A sky of your own (sky.wgsl): x, y the cosine and the sine of
    /// its turn, z 1 when it shows behind the model; its sun's radiance;
    /// the light a matte surface takes.
    sky: [f32; 4],
    sky_sun: [f32; 4],
    sky_matte: [[f32; 4]; 9],
}

/// The materials one frame draws ([`murmel_engine::session::MAX_MATERIALS`]).
const MAX_MATERIALS: usize = murmel_engine::session::MAX_MATERIALS;

/// A part of a picture larger than one render (an export past
/// [`MAX_SIDE`], the maintainer's card of 2026-12-13, "Tiles up to 32768
/// px"): the whole picture's size and this tile's top left corner, in
/// pixels. The camera frames the whole picture; the tile sees its part
/// through an off-axis projection, so tiles laid side by side give the
/// picture one render would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub full: [u32; 2],
    pub origin: [u32; 2],
}

impl Tile {
    /// The tile `size` pixels large as the clip space sees it: (sx, sy,
    /// cx, cy), its scale and its centre in the whole picture's
    /// normalized device coordinates (y up).
    pub fn ndc(&self, size: [u32; 2]) -> [f32; 4] {
        let (fw, fh) = (self.full[0].max(1) as f64, self.full[1].max(1) as f64);
        let (w, h) = (size[0].max(1) as f64, size[1].max(1) as f64);
        let (ox, oy) = (self.origin[0] as f64, self.origin[1] as f64);
        [
            (fw / w) as f32,
            (fh / h) as f32,
            ((2.0 * ox + w) / fw - 1.0) as f32,
            (1.0 - (2.0 * oy + h) / fh) as f32,
        ]
    }

    /// The matrix that maps the whole picture's clip space onto this
    /// tile's: x' = sx (x - cx w), y' = sy (y - cy w).
    pub fn matrix(&self, size: [u32; 2]) -> glam::Mat4 {
        let [sx, sy, cx, cy] = self.ndc(size);
        glam::Mat4::from_cols(
            glam::Vec4::new(sx, 0.0, 0.0, 0.0),
            glam::Vec4::new(0.0, sy, 0.0, 0.0),
            glam::Vec4::new(0.0, 0.0, 1.0, 0.0),
            glam::Vec4::new(-sx * cx, -sy * cy, 0.0, 1.0),
        )
    }
}

/// Cutouts a frame cuts with on the GPU (as the display holds at most).
pub const MAX_CUTOUTS: usize = murmel_engine::cutout::MAX_CUTOUTS;

/// A cutout as the shader takes it (`Globals::cutouts`), relative to
/// `origin`.
fn cutout_uniform(c: &murmel_engine::cutout::Cutout, origin: [f64; 3]) -> [[f32; 4]; 4] {
    use murmel_engine::cutout::Shape;
    let shape = match c.shape {
        Shape::Box => 1.0,
        Shape::Sphere => 2.0,
        Shape::Cylinder => 3.0,
    };
    let (geo, res) = c.targets.kinds();
    let flags = shape
        + if c.invert { 4.0 } else { 0.0 }
        + if geo { 8.0 } else { 0.0 }
        + if res { 16.0 } else { 0.0 };
    let f = c.frame();
    let h = c.size.map(|x| 0.5 * x.abs());
    let axis = |k: usize| [f[k][0] as f32, f[k][1] as f32, f[k][2] as f32, h[k] as f32];
    [
        [
            (c.centre[0] - origin[0]) as f32,
            (c.centre[1] - origin[1]) as f32,
            (c.centre[2] - origin[2]) as f32,
            flags,
        ],
        axis(0),
        axis(1),
        axis(2),
    ]
}

/// Clip planes a frame can cut with on the GPU (`View::clip_planes`; the
/// display has at most eight).
pub const MAX_PREVIEW_PLANES: usize = 8;

/// Width of the contour lines in pixels.
const LINE_PX: f32 = 1.5;

/// The width of thick lines (kept feature lines) at a line width of one
/// pixel; they scale with [`View::line_width`] in exports.
const THICK_PX: f32 = 3.0;

/// The dash of block edges behind the wall, pixels (on, then off), at a
/// line width of one pixel.
const DASH_PX: f32 = 6.0;
/// The halo about a block edge on each side, pixels.
const HALO_PX: f32 = 2.0;
/// How far a halo lies behind its edge, as a share of the blocking's
/// radius: far enough that edges meeting at a corner keep it whole.
const HALO_PUSH: f64 = 0.02;

/// A segment of the blocking as one instance (the layout of the wide
/// lines): its ends relative to the surface's origin, its colour, and in
/// `extra` its width in pixels and its flags (1 selected, 2 a corner
/// mark).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlockVertex {
    p0: [f32; 3],
    color: [f32; 3],
    p1: [f32; 3],
    extra: [f32; 3],
}

/// What to draw in one frame.
pub struct View<'a> {
    /// Width of edge and outline lines in pixels: 1 in the window, the
    /// export scale in exported pictures (lines wider than one pixel are
    /// drawn as screen-aligned quads).
    pub line_width: f32,
    /// Leave the background out (alpha 0) instead of the gradient.
    pub transparent: bool,
    pub surface: Option<&'a Surface>,
    /// Changes whenever `surface` changes, so it is uploaded once.
    pub revision: u64,
    pub camera: &'a Camera,
    pub size: [u32; 2],
    /// The floor's colour without one of its material (linear).
    pub floor_color: [f32; 3],
    /// Linear colours of the viewport gradient.
    pub bg_top: [f32; 3],
    pub bg_bottom: [f32; 3],
    /// The gradient's direction in degrees, clockwise from top to bottom
    /// (0 in the window; an export's own gradient may turn it).
    pub bg_angle: f32,
    /// Draw the shaded faces (render modes 1 and 2).
    pub faces: bool,
    /// Draw the edge lines (render modes 1, 3 and 4).
    pub edges: bool,
    /// Colour mode field: how the faces with values are coloured.
    pub field: Option<&'a murmel_engine::FieldPaint>,
    /// Physical pixels per logical pixel, so contour lines keep their
    /// width on a HiDPI screen.
    pub scale: f32,
    /// Planes that cut the surface on the GPU (`[n, d]` relative to the
    /// surface's origin; a point `p` is cut away where `n · p + d > 0`):
    /// the window's clip preview while the exact cut is built
    /// ([`murmel_engine::Session::drawn`]); empty otherwise.
    pub clip_planes: &'a [[f32; 4]],
    /// What each of `clip_planes` cuts: 1 the geometries, 2 the results,
    /// 3 both ([`murmel_engine::Drawn::kinds`]); a plane without an entry
    /// cuts both.
    pub clip_kinds: &'a [u8],
    /// The cutouts that cut ([`murmel_engine::Display::active_cutouts`]):
    /// the fragments they take away are dropped.
    pub cutouts: &'a [murmel_engine::cutout::Cutout],
    /// The thin layer of a clip drag ([`murmel_engine::Drawn::layer`])
    /// and its revision: drawn over `surface`, not cut by `clip_planes`.
    pub layer: Option<(&'a Surface, u64)>,
    /// The slices dragged in the window, drawn from the field's grid
    /// while their exact faces are built ([`murmel_engine::Session::slice_drawn`]).
    pub slice: Option<&'a murmel_engine::slice_preview::SliceDraw>,
    /// The iso-surface whose value changed in the window, ray cast
    /// through its field's grid while its exact faces are built
    /// ([`murmel_engine::Session::iso_drawn`]).
    pub iso: Option<&'a murmel_engine::slice_preview::IsoDraw>,
    /// The porous structure shown, ray cast through its solid field
    /// ([`murmel_engine::Session::porous_drawn`]).
    pub porous: Option<&'a murmel_engine::porous::PorousDraw>,
    /// Flames, smoke and fog ([`murmel_engine::Session::gas_drawn`]).
    pub gas: Option<&'a murmel_engine::gas::GasDraw>,
    /// The SPH particles shown
    /// ([`murmel_engine::Session::particles_drawn`]).
    pub particles: Option<&'a murmel_engine::particles::ParticleDraw>,
    /// How opaque the geometry's faces are drawn
    /// ([`murmel_engine::Display::geometry_alpha`]): below 1 they are
    /// blended, with the see-through results, by weighted blended
    /// order-independent transparency.
    pub geometry_alpha: f32,
    /// The schlieren image along the line of sight
    /// ([`murmel_engine::Session::sight_drawn`]): drawn over the
    /// background in place of the faces, edges and lines.
    pub sight: Option<&'a murmel_engine::sight::SightDraw>,
    /// The part of a larger picture this frame draws; `None`: all of it.
    pub tile: Option<Tile>,
    /// The render settings ([`murmel_engine::Session::look`]).
    pub look: murmel_engine::look::Look,
    /// The sky of your own open ([`murmel_engine::Session::sky`]).
    pub sky: Option<&'a murmel_engine::sky::Sky>,
    /// The materials and the faces each covers
    /// ([`murmel_engine::Session::material_slots`]).
    pub materials: &'a murmel_engine::session::MaterialSlots,
    /// How many clear bodies (water, glass) behind one another are told
    /// apart, [`CLEAR_LAYERS`] at most; the window takes one while the
    /// view turns on a slow GPU.
    pub clear_layers: usize,
    /// The open blocking of the Blocking editor
    /// ([`murmel_engine::Session::block_draw`]): its edges and corners
    /// drawn over everything else, tested against the wall's depth.
    pub blocks: Option<&'a murmel_engine::blocking::BlockDraw>,
    /// The object in front of a ride along a streamline
    /// ([`murmel_engine::Session::rider_drawn`]).
    pub rider: Option<&'a murmel_engine::rider::RiderDraw>,
}

/// The iso preview's uniform (`IsoGrid` in the shader).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct IsoUniform {
    lo: [f32; 4],
    size: [f32; 4],
    dims: [f32; 4],
    color: [f32; 4],
    view: [f32; 4],
    clips: [[f32; 4]; MAX_PREVIEW_PLANES],
}

/// The slice preview's uniform (`SliceGrid` in the shader).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SliceUniform {
    lo: [f32; 4],
    side: [f32; 4],
    dims: [f32; 4],
    clips: [[f32; 4]; MAX_PREVIEW_PLANES],
}

struct Targets {
    size: [u32; 2],
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolve: wgpu::Texture,
    resolve_view: wgpu::TextureView,
    /// The same texels viewed as plain `Rgba8Unorm`: egui samples gamma
    /// encoded colours, so it must not decode the sRGB a second time.
    gamma_view: wgpu::TextureView,
    /// The targets of the see-through faces, made with the first frame
    /// that has any.
    oit: Option<OitTargets>,
}

/// The targets of weighted blended order-independent transparency: the
/// weighted colours and opacities added up (`accum`) and the share of
/// the picture behind left showing (`reveal`), each multisampled and
/// resolved, and the composite's bind group reading the resolved ones.
struct OitTargets {
    accum: wgpu::TextureView,
    reveal: wgpu::TextureView,
    accum_resolved: wgpu::TextureView,
    reveal_resolved: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

const ACCUM: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const REVEAL: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// A surface's part as GPU buffers, each at most [`MeshRenderer`]'s
/// piece size: one piece for most meshes, several for a surface larger
/// than a GPU buffer may be (the boundary of a 100 M cell overview takes
/// 1.6 GB of face vertices, a device gives 256 MiB per buffer).
struct Geometry {
    /// The added geometries with an inside colour, in the extras' indices
    /// (drawn before the results).
    two_sided: Vec<std::ops::Range<u32>>,
    faces: Vec<FacePiece>,
    index_count: u32,
    edges: Vec<LinePiece>,
    edge_count: u32,
    /// The outline of the picked cells and faces, drawn over everything.
    outline: Vec<LinePiece>,
    outline_count: u32,
    /// Streamlines drawn as lines: in every render mode, behind faces.
    streams: Vec<LinePiece>,
    stream_count: u32,
    /// The thick lines (kept feature lines), drawn as the streams are.
    thick: Vec<LinePiece>,
    thick_count: u32,
    /// Whether any of its faces is see-through (a result's opacity).
    see_through: bool,
}

/// Triangles of a part and the vertices they use: the indices `at` of
/// the part's index list, numbered from the first vertex of the piece.
struct FacePiece {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    at: std::ops::Range<u32>,
    /// Whether a face of it has an inside colour.
    two_sided: bool,
}

/// The vertices `at` of a part's line list (an even count, so no segment
/// is split).
struct LinePiece {
    vertices: wgpu::Buffer,
    at: std::ops::Range<u32>,
}

/// The pieces holding the elements `r`, each with the elements within it.
fn within<'a, P>(
    pieces: &'a [P],
    at: impl Fn(&P) -> std::ops::Range<u32> + 'a,
    r: std::ops::Range<u32>,
) -> impl Iterator<Item = (&'a P, std::ops::Range<u32>)> + 'a {
    pieces.iter().filter_map(move |p| {
        let a = at(p);
        let (start, end) = (r.start.max(a.start), r.end.min(a.end));
        (start < end).then(|| (p, start - a.start..end - a.start))
    })
}

/// How far the ambient occlusion reaches, in radii of the mesh.
const AO_REACH: f32 = 1.0;

/// The floor's half size, in radii of the mesh.
const FLOOR_SIZE: f32 = 4.0;

pub struct MeshRenderer {
    /// The clear bodies' pipelines and pictures ([`refract`]), made
    /// with the first frame that has any.
    clear: Option<refract::ClearGpu>,
    globals: wgpu::Buffer,
    /// The colour table of the field's colour map, and which map and
    /// direction it holds.
    lut: wgpu::Texture,
    lut_key: Option<(&'static str, bool)>,
    /// The picture's first bind group and the clear bodies'
    /// ([`CLEAR_LEAVES_OUT`]).
    bind_groups: [wgpu::BindGroup; 2],
    /// The opaque faces: the mesh's, and the extras' in front of them
    /// where both lie in one plane ([`MESH_BIAS`]).
    mesh_pipeline: wgpu::RenderPipeline,
    /// The added geometries, and the fronts of the faces with an inside
    /// colour over them ([`murmel_engine::sides`]).
    geometry_pipeline: wgpu::RenderPipeline,
    front_pipeline: wgpu::RenderPipeline,
    face_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    outline_pipeline: wgpu::RenderPipeline,
    /// Lines wider than one pixel: each segment an instance of two
    /// triangles, widened on screen ([`View::line_width`]).
    wide_pipeline: wgpu::RenderPipeline,
    wide_outline_pipeline: wgpu::RenderPipeline,
    /// Thick lines (kept feature lines), [`THICK_PX`] wide.
    thick_pipeline: wgpu::RenderPipeline,
    bg_pipeline: wgpu::RenderPipeline,
    /// The planes of slices being dragged, coloured from the field's grid.
    slice_pipeline: wgpu::RenderPipeline,
    /// See-through faces into the targets of order-independent
    /// transparency, and their composite onto the picture
    /// ([`OitTargets`]).
    mesh_oit_pipeline: wgpu::RenderPipeline,
    oit_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    composite_layout: wgpu::BindGroupLayout,
    /// What the bind groups are made from: their layouts, the colour table's
    /// view and sampler, the slice preview's uniform and grid (a 1 × 1 × 1
    /// texture until a grid is uploaded) and that grid's id.
    layouts: [wgpu::BindGroupLayout; 2],
    lut_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    slice_uniform: wgpu::Buffer,
    grid: wgpu::Texture,
    grid_id: Option<u64>,
    /// The iso preview: its pipeline (the grid's box, its back faces),
    /// uniform, and grid (`Rg16Float`, mixed by the sampler) with its id.
    iso_pipeline: wgpu::RenderPipeline,
    iso_uniform: wgpu::Buffer,
    iso_grid: wgpu::Texture,
    iso_id: Option<u64>,
    /// The mesh's own faces and the extras (slices, iso-surfaces, arrows
    /// and the like), uploaded apart so a change of the extras leaves the
    /// mesh's buffers as they are.
    geometry: [Option<Geometry>; 2],
    /// The build key of the mesh's faces uploaded.
    mesh_key: Option<(u64, u8)>,
    /// The crease angle of the smooth normals uploaded ([`smooth`]);
    /// `None` when flat.
    crease: Option<Option<u32>>,
    revision: Option<u64>,
    /// Which faces take which material ([`MaterialSlots::key`]) in the
    /// buffers uploaded.
    slots_key: Option<u64>,
    /// The thin layer of a clip drag ([`View::layer`]) and its revision.
    layer: Option<Geometry>,
    layer_revision: Option<u64>,
    /// The blocking's segments (corner marks as segments of no length),
    /// as [`BlockVertex`] instances, and the revision uploaded.
    blocks: Option<(wgpu::Buffer, u32)>,
    blocks_revision: Option<u64>,
    /// The wall's depth alone (no colour), for the blocking's test of
    /// what lies behind a see-through wall.
    wall_depth_pipeline: wgpu::RenderPipeline,
    block_hidden_pipeline: wgpu::RenderPipeline,
    block_halo_pipeline: wgpu::RenderPipeline,
    block_front_pipeline: wgpu::RenderPipeline,
    block_selected_pipeline: wgpu::RenderPipeline,
    targets: Option<Targets>,
    /// The most bytes one buffer of the surface takes: [`PIECE_BYTES`],
    /// or less where the device allows less.
    piece: u64,
    /// The schlieren image along the line of sight ([`View::sight`]).
    sight: sight::SightGpu,
    /// The porous structure's preview ([`View::porous`]).
    porous: porous::PorousGpu,
    /// Flames, smoke and fog ([`View::gas`]), made when first drawn.
    gas: Option<gas::GasGpu>,
    /// The SPH particles ([`View::particles`]), made when some show.
    particles: Option<particles::ParticlesGpu>,
    /// The object in front of a ride ([`View::rider`]).
    rider: Option<rider::RiderGpu>,
    /// The shadows' depth maps ([`shadow`]) and the ground's shadow.
    shadows: shadow::ShadowMaps,
    /// The sky of your own.
    sky: sky::SkyMaps,
    /// The box of the extras' faces (the added geometries and the
    /// results), relative to the surface's origin.
    extras_box: Option<Box3>,
    /// What the last frame sets for a traced picture, and the tracer,
    /// made for the first one (trace.rs).
    setting: Option<trace::Setting>,
    tracer: Option<trace::Tracer>,
    ground_pipeline: wgpu::RenderPipeline,
    floor_pipeline: wgpu::RenderPipeline,
}

/// Which part of a surface a [`Geometry`] holds.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// The mesh's own faces, edges and the outline of what is picked.
    Mesh,
    /// The slices, iso-surfaces, arrows, streamlines, parcels and block
    /// boxes ([`murmel_engine::surface::ExtrasAt`]).
    Extras,
}

/// The shader of the faces, lines and previews: mesh.wgsl and the
/// render settings' shading (look.wgsl).
pub(crate) fn shader_source() -> String {
    format!(
        "{}\n{}\n{}\n{}",
        include_str!("mesh.wgsl"),
        include_str!("look.wgsl"),
        include_str!("sky.wgsl"),
        include_str!("refract.wgsl")
    )
}

/// The most bytes one buffer of a [`Geometry`] takes: wgpu's default
/// limit, which every device gives without asking (the window's device
/// asks for no more).
const PIECE_BYTES: u64 = 1 << 28;

/// The buffers of part `part` of `s`, none over `piece` bytes; `None`
/// when it has nothing to draw.
fn geometry(
    device: &wgpu::Device,
    s: &Surface,
    part: Part,
    piece: u64,
    slots: &murmel_engine::session::MaterialSlots,
    crease: Option<f32>,
) -> Option<Geometry> {
    let at = s.extras_at;
    // A surface built before the extras were marked holds them all in
    // the mesh's part.
    let (v0, v1, i0, i1, e0, e1) = match part {
        Part::Mesh => (0, at.vertices, 0, at.indices, 0, at.edges),
        Part::Extras => (
            at.vertices,
            s.positions.len(),
            at.indices,
            s.indices.len(),
            at.edges,
            s.edge_positions.len(),
        ),
    };
    let (v1, i1, e1) = (
        v1.min(s.positions.len()),
        i1.min(s.indices.len()),
        e1.min(s.edge_positions.len()),
    );
    let (v0, i0, e0) = (v0.min(v1), i0.min(i1), e0.min(e1));
    // Smooth shading: the part's corner normals blended (smooth.rs).
    let smoothed = crease.map(|deg| {
        let local: Vec<u32> = s.indices[i0..i1]
            .iter()
            .map(|&k| k.saturating_sub(v0 as u32))
            .collect();
        smooth::smooth_normals(
            &s.positions[v0..v1],
            s.normals.get(v0..v1.min(s.normals.len())).unwrap_or(&[]),
            &local,
            deg,
        )
    });
    let normals = |i: usize| -> [f32; 3] {
        smoothed
            .as_ref()
            .and_then(|n| n.get(i - v0))
            .or_else(|| s.normals.get(i))
            .copied()
            .unwrap_or([0.0; 3])
    };
    let faces = face_pieces(device, s, v0..v1, i0..i1, piece, slots, &normals);
    // The mesh's edges are the geometry's; the extras' are the results'
    // but for the added geometries' feature edges.
    let mesh = part == Part::Mesh;
    let edge_result = |k: usize| {
        let at = (e0 + k) as u32;
        !mesh && !s.geometry_edges.iter().any(|r| r.contains(&at))
    };
    let edges = line_pieces(
        device,
        "murmel-edges",
        &s.edge_positions[e0..e1],
        &s.edge_colors[e0.min(s.edge_colors.len())..e1.min(s.edge_colors.len())],
        None,
        &edge_result,
        piece,
    );
    let thick = match part {
        Part::Mesh => Vec::new(),
        Part::Extras => line_pieces(
            device,
            "murmel-thick-lines",
            &s.thick_positions,
            &s.thick_colors,
            None,
            &|_| true,
            piece,
        ),
    };
    let (outline, streams) = match part {
        Part::Mesh => (
            line_pieces(
                device,
                "murmel-outline",
                &s.outline,
                &[],
                Some(s.outline_color),
                &|_| false,
                piece,
            ),
            Vec::new(),
        ),
        Part::Extras => (
            Vec::new(),
            line_pieces(
                device,
                "murmel-streams",
                &s.stream_positions,
                &s.stream_colors,
                None,
                &|_| true,
                piece,
            ),
        ),
    };
    // What the pieces hold, counted as the part's elements (a piece left
    // out leaves a gap).
    let count = |at: Option<&std::ops::Range<u32>>| at.map_or(0, |r| r.end);
    // The added geometries with an inside colour, as parts of the
    // extras' indices.
    let two_sided = match part {
        Part::Mesh => Vec::new(),
        Part::Extras => s
            .item_faces
            .iter()
            .filter(|(item, r)| {
                let first = s.indices.get(r.start as usize).map(|&v| v as usize);
                let inside = first.and_then(|v| s.extras_inside.get(v.checked_sub(v0)?));
                matches!(item, murmel_engine::Item::Geometry(_))
                    && inside.is_some_and(|i| i[3] != murmel_engine::sides::ONE_SIDED)
            })
            .map(|(_, r)| r.start.saturating_sub(i0 as u32)..r.end.saturating_sub(i0 as u32))
            .collect(),
    };
    let g = Geometry {
        two_sided,
        see_through: part == Part::Extras && s.alpha.iter().any(|&a| a < 1.0),
        index_count: count(faces.last().map(|p| &p.at)),
        edge_count: count(edges.last().map(|p| &p.at)),
        outline_count: count(outline.last().map(|p| &p.at)),
        stream_count: count(streams.last().map(|p| &p.at)),
        thick_count: count(thick.last().map(|p| &p.at)),
        faces,
        edges,
        outline,
        streams,
        thick,
    };
    (g.index_count > 0
        || g.edge_count > 0
        || g.outline_count > 0
        || g.stream_count > 0
        || g.thick_count > 0)
        .then_some(g)
}

/// A vertex buffer holding `data`, or `None` beyond `piece` bytes (a
/// piece of one polygon wider than that: never made by the surface
/// builders, and left out rather than failing the device).
fn vertex_buffer(
    device: &wgpu::Device,
    label: &str,
    data: &[u8],
    usage: wgpu::BufferUsages,
    piece: u64,
) -> Option<wgpu::Buffer> {
    use wgpu::util::DeviceExt;
    (!data.is_empty() && data.len() as u64 <= piece).then(|| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: data,
            usage,
        })
    })
}

/// The triangles `tris` (positions in `s.indices`) of the vertices
/// `verts` as pieces of at most `piece` bytes each. A piece takes the
/// triangles in order while the vertices they span and their indices
/// fit; the builders add each polygon's vertices and triangles together,
/// so the pieces hold every vertex once.
fn face_pieces(
    device: &wgpu::Device,
    s: &Surface,
    verts: std::ops::Range<usize>,
    tris: std::ops::Range<usize>,
    piece: u64,
    slots: &murmel_engine::session::MaterialSlots,
    normals: &dyn Fn(usize) -> [f32; 3],
) -> Vec<FacePiece> {
    let indices = &s.indices[tris.start..tris.start + (tris.len() / 3) * 3];
    let (lo_ok, hi_ok) = (verts.start as u32, verts.end as u32);
    // A result's opacity rides in the values' w (1 with a value) as
    // twice its transparency in 255ths; vs_face takes it apart.
    let base = s.extras_at.vertices;
    // The extras' vertices of added geometries, which cutouts cut as
    // geometry: + 512 in the values' w; of scenery, which nothing cuts:
    // + 1024.
    let mut geometry = vec![0.0f32; s.positions.len().saturating_sub(base)];
    for (item, r) in &s.item_faces {
        let murmel_engine::Item::Geometry(k) = item else {
            continue;
        };
        let class = if s.scenery.contains(k) { 1024.0 } else { 512.0 };
        let r = (r.start as usize).min(s.indices.len())..(r.end as usize).min(s.indices.len());
        for &i in &s.indices[r] {
            if let Some(g) = (i as usize)
                .checked_sub(base)
                .and_then(|k| geometry.get_mut(k))
            {
                *g = class;
            }
        }
    }
    let class = |i: usize| -> f32 {
        i.checked_sub(base)
            .and_then(|k| geometry.get(k))
            .copied()
            .unwrap_or(0.0)
    };
    // The material slot of each vertex: the mesh's for its own faces,
    // else that of the item whose faces use it (look.wgsl).
    let mut slot_of = vec![0u8; s.positions.len().saturating_sub(base)];
    for (r, k) in &slots.ranges {
        let r = (r.start as usize).min(s.indices.len())..(r.end as usize).min(s.indices.len());
        for &i in &s.indices[r] {
            if let Some(x) = (i as usize)
                .checked_sub(base)
                .and_then(|j| slot_of.get_mut(j))
            {
                *x = *k;
            }
        }
    }
    let slot = |i: usize| -> f32 {
        if i < base {
            f32::from(slots.mesh)
        } else {
            f32::from(slot_of.get(i - base).copied().unwrap_or(0))
        }
    };
    let transparency = |i: usize| -> f32 {
        let a = i
            .checked_sub(base)
            .and_then(|k| s.alpha.get(k))
            .copied()
            .unwrap_or(1.0);
        2.0 * ((1.0 - a.clamp(0.0, 1.0)) * 255.0).round()
    };
    let mut pieces = Vec::new();
    let mut t = 0;
    while t < indices.len() {
        let start = t;
        let (mut lo, mut hi) = (u32::MAX, 0u32);
        while t < indices.len() {
            let tri = &indices[t..t + 3];
            let (a, b) = (
                lo.min(tri[0].min(tri[1]).min(tri[2])),
                hi.max(tri[0].max(tri[1]).max(tri[2])),
            );
            let span = u64::from(b - a.min(b)) + 1;
            let fits = span * FACE_STRIDE <= piece && (t + 3 - start) as u64 * 4 <= piece;
            if t > start && !fits {
                break;
            }
            (lo, hi) = (a, b);
            t += 3;
        }
        // Vertices outside the part's (a broken surface) are left out.
        let (lo, hi) = (lo.max(lo_ok), hi.min(hi_ok.saturating_sub(1)));
        let n = (hi + 1).saturating_sub(lo) as usize;
        let mut data: Vec<u32> = Vec::with_capacity(n * FACE_STRIDE as usize / 4);
        let mut two_sided = false;
        for i in lo as usize..=hi as usize {
            if i >= hi_ok as usize {
                break;
            }
            let mut put = |x: &[f32]| data.extend(x.iter().map(|v| v.to_bits()));
            put(&s.positions[i]);
            put(&normals(i));
            put(s.colors.get(i).unwrap_or(&[0.0; 3]));
            let mut v = *s.values.get(i).unwrap_or(&[0.0; 4]);
            v[3] = if v[3] > 0.5 { 1.0 } else { 0.0 } + transparency(i) + class(i);
            put(&v);
            put(&[slot(i)]);
            let inside = match i.checked_sub(base) {
                None => s.inside.get(i),
                Some(k) => s.extras_inside.get(k),
            };
            let inside = inside.copied().unwrap_or(murmel_engine::sides::NONE);
            two_sided |= inside[3] != murmel_engine::sides::ONE_SIDED;
            data.push(u32::from_ne_bytes(inside));
        }
        let local: Vec<u32> = indices[start..t]
            .iter()
            .map(|&k| k.saturating_sub(lo))
            .collect();
        let at = (start as u32)..(t as u32);
        let v = vertex_buffer(
            device,
            "murmel-faces",
            bytemuck::cast_slice(&data),
            wgpu::BufferUsages::VERTEX,
            piece,
        );
        let i = vertex_buffer(
            device,
            "murmel-indices",
            bytemuck::cast_slice(&local),
            wgpu::BufferUsages::INDEX,
            piece,
        );
        if let (Some(vertices), Some(indices)) = (v, i) {
            pieces.push(FacePiece {
                vertices,
                indices,
                at,
                two_sided,
            });
        }
    }
    pieces
}

/// The line list `points` (each with its colour from `colors`, or
/// `color`) as pieces of at most `piece` bytes, an even number of
/// vertices each.
fn line_pieces(
    device: &wgpu::Device,
    label: &str,
    points: &[[f32; 3]],
    colors: &[[f32; 3]],
    color: Option<[f32; 3]>,
    result: &dyn Fn(usize) -> bool,
    piece: u64,
) -> Vec<LinePiece> {
    let per = ((piece / LINE_STRIDE) as usize / 2 * 2).max(2);
    let mut pieces = Vec::new();
    for (k, chunk) in points.chunks(per).enumerate() {
        let first = k * per;
        let mut data: Vec<f32> = Vec::with_capacity(chunk.len() * 6);
        for (j, p) in chunk.iter().enumerate() {
            data.extend_from_slice(p);
            let mut c = color
                .or_else(|| colors.get(first + j).copied())
                .unwrap_or([0.0; 3]);
            // A result's line (which cutouts cut as a result): its red
            // as -(1 + red); vs_line takes it apart.
            if result(first + j) {
                c[0] = -1.0 - c[0].max(0.0);
            }
            data.extend_from_slice(&c);
        }
        if let Some(vertices) = vertex_buffer(
            device,
            label,
            bytemuck::cast_slice(&data),
            wgpu::BufferUsages::VERTEX,
            piece,
        ) {
            pieces.push(LinePiece {
                vertices,
                at: first as u32..(first + chunk.len()) as u32,
            });
        }
    }
    pieces
}

/// Faces are pushed back so their edges win the depth test.
const FACE_BIAS: wgpu::DepthBiasState = wgpu::DepthBiasState {
    constant: 2,
    slope_scale: 1.5,
    clamp: 0.0,
};

/// The mesh's own faces go back further than the results', so a slice in
/// the plane of a flat clip plane that cuts only the geometry shows
/// whole: the section that closes the geometry lies at the same depth
/// and would break it up. Less than the blocking wall's.
const MESH_BIAS: wgpu::DepthBiasState = wgpu::DepthBiasState {
    constant: 4,
    slope_scale: 2.0,
    clamp: 0.0,
};

/// The added geometries' faces with an inside colour lie between: behind
/// the results on them, before the mesh's own faces.
const GEOMETRY_BIAS: wgpu::DepthBiasState = wgpu::DepthBiasState {
    constant: 3,
    slope_scale: 1.75,
    clamp: 0.0,
};

/// Bytes per face vertex: position, normal, colour, field values, the
/// material's slot and the inside colour (four bytes).
const FACE_STRIDE: u64 = 4 * (3 + 3 + 3 + 4 + 1 + 1);
/// Its parts: place, normal, colour, values, material, inside colour.
const FACE_ATTRS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32x3,
    2 => Float32x3,
    3 => Float32x4,
    4 => Float32,
    5 => Unorm8x4
];
/// Bytes per line vertex: position, colour.
const LINE_STRIDE: u64 = 4 * (3 + 3);

fn f32x3(v: [f32; 3]) -> [f32; 4] {
    [v[0], v[1], v[2], 0.0]
}

/// A grid texture of `dims` cells, two values each in `format`.
fn grid_texture(
    device: &wgpu::Device,
    dims: [u32; 3],
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("murmel-preview-grid"),
        size: wgpu::Extent3d {
            width: dims[0].max(1),
            height: dims[1].max(1),
            depth_or_array_layers: dims[2].max(1),
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// What the passes of clear bodies leave out of the first bind group: the
/// grids of the slice and iso previews. A stage may hold sixteen textures
/// on every graphics card, and those passes bring nine of their own.
const CLEAR_LEAVES_OUT: std::ops::RangeInclusive<u32> = 3..=6;

/// The first bind group of a picture, and of the clear bodies' passes,
/// which leave the previews' grids out ([`CLEAR_LEAVES_OUT`]).
fn bind_groups(
    device: &wgpu::Device,
    layouts: &[wgpu::BindGroupLayout; 2],
    globals: &wgpu::Buffer,
    (lut_view, sampler): (&wgpu::TextureView, &wgpu::Sampler),
    (grid, slice_uniform): (&wgpu::Texture, &wgpu::Buffer),
    (iso_grid, iso_uniform): (&wgpu::Texture, &wgpu::Buffer),
    (shadows, sky): (&shadow::ShadowMaps, &sky::SkyMaps),
) -> [wgpu::BindGroup; 2] {
    let grid_view = grid.create_view(&Default::default());
    let iso_view = iso_grid.create_view(&Default::default());
    let entries = [
        wgpu::BindGroupEntry {
            binding: 0,
            resource: globals.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::TextureView(lut_view),
        },
        wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::Sampler(sampler),
        },
        wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::TextureView(&grid_view),
        },
        wgpu::BindGroupEntry {
            binding: 4,
            resource: slice_uniform.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 5,
            resource: wgpu::BindingResource::TextureView(&iso_view),
        },
        wgpu::BindGroupEntry {
            binding: 6,
            resource: iso_uniform.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 7,
            resource: wgpu::BindingResource::TextureView(&shadows.sun_view),
        },
        wgpu::BindGroupEntry {
            binding: 8,
            resource: wgpu::BindingResource::TextureView(&shadows.ao_view),
        },
        wgpu::BindGroupEntry {
            binding: 9,
            resource: wgpu::BindingResource::TextureView(&sky.sharp),
        },
        wgpu::BindGroupEntry {
            binding: 10,
            resource: wgpu::BindingResource::TextureView(&sky.soft),
        },
        wgpu::BindGroupEntry {
            binding: 11,
            resource: wgpu::BindingResource::Sampler(&sky.sampler),
        },
    ];
    let group = |layout, entries: &[wgpu::BindGroupEntry<'_>]| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("murmel-globals"),
            layout,
            entries,
        })
    };
    let fewer: Vec<_> = entries
        .iter()
        .filter(|e| !CLEAR_LEAVES_OUT.contains(&e.binding))
        .cloned()
        .collect();
    [group(&layouts[0], &entries), group(&layouts[1], &fewer)]
}

/// Upload `texels` (`bytes` bytes each) into a new grid texture of `dims`
/// cells in `format`; `None` when they do not fill it.
fn upload_grid<T: Pod>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    dims: [u32; 3],
    format: wgpu::TextureFormat,
    bytes: u32,
    texels: &[T],
) -> Option<wgpu::Texture> {
    let size = wgpu::Extent3d {
        width: dims[0].max(1),
        height: dims[1].max(1),
        depth_or_array_layers: dims[2].max(1),
    };
    let n = (size.width * size.height * size.depth_or_array_layers) as usize;
    if texels.len() != n {
        return None;
    }
    let texture = grid_texture(device, dims, format);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(texels),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width * bytes),
            rows_per_image: Some(size.height),
        },
        size,
    );
    Some(texture)
}

/// An axis-aligned box, relative to the surface's origin.
#[derive(Clone, Copy, Debug)]
struct Box3 {
    lo: [f32; 3],
    hi: [f32; 3],
}

/// `b` taking in `p` as well.
fn grown(b: Option<Box3>, p: [f32; 3]) -> Box3 {
    let b = b.unwrap_or(Box3 { lo: p, hi: p });
    Box3 {
        lo: std::array::from_fn(|k| b.lo[k].min(p[k])),
        hi: std::array::from_fn(|k| b.hi[k].max(p[k])),
    }
}

/// The 36 corners of the twelve triangles of the box from `lo` to `hi`.
fn box_vertices(lo: [f32; 3], hi: [f32; 3]) -> Vec<f32> {
    let c = |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 1 { hi[k] } else { lo[k] });
    // Each face as two triangles, wound outward.
    const FACES: [[usize; 4]; 6] = [
        [0, 2, 6, 4],
        [1, 5, 7, 3],
        [0, 4, 5, 1],
        [2, 3, 7, 6],
        [0, 1, 3, 2],
        [4, 6, 7, 5],
    ];
    let mut out = Vec::with_capacity(36 * 3);
    for f in FACES {
        for i in [f[0], f[1], f[2], f[0], f[2], f[3]] {
            out.extend_from_slice(&c(i));
        }
    }
    out
}

/// The triangles of the slice preview's planes (each convex polygon a
/// fan), as face vertices: the slice's colour, and the selection mix.
fn slice_vertices(d: &murmel_engine::slice_preview::SliceDraw) -> Vec<f32> {
    let mut out = Vec::new();
    for (poly, n) in &d.polygons {
        for i in 1..poly.len().saturating_sub(1) {
            for p in [poly[0], poly[i], poly[i + 1]] {
                out.extend_from_slice(&p);
                out.extend_from_slice(n);
                out.extend_from_slice(&d.color);
                // no value, no material, no inside colour
                out.extend_from_slice(&[0.0, 0.0, d.selection_mix, 0.0, 0.0, 0.0]);
            }
        }
    }
    out
}

impl MeshRenderer {
    /// Put the previews' grids on the GPU (each once) and their uniforms;
    /// the vertices of the slice planes and of the iso grid's box, if
    /// any. `to_eye` is the unit vector from the target to the eye.
    fn prepare_previews(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &View<'_>,
        to_eye: [f32; 3],
    ) -> [Option<(wgpu::Buffer, u32)>; 2] {
        use wgpu::util::DeviceExt;
        let (slice, iso) = (view.slice, view.iso);
        // The field shown: what slice planes, and iso-surfaces coloured by
        // it, read.
        let grid = slice
            .and_then(|d| d.grid.as_deref())
            .or_else(|| iso.and_then(|d| d.field.as_deref()));
        let mut changed = false;
        if let Some(g) = grid
            && self.grid_id != Some(g.id)
            && let Some(t) = upload_grid(
                device,
                queue,
                g.dims,
                wgpu::TextureFormat::Rg32Float,
                8,
                &g.texels,
            )
        {
            self.grid = t;
            self.grid_id = Some(g.id);
            changed = true;
        }
        if let Some(d) = iso
            && self.iso_id != Some(d.texels.id)
            && let Some(t) = upload_grid(
                device,
                queue,
                d.grid.dims,
                wgpu::TextureFormat::Rg16Float,
                4,
                &d.texels.texels,
            )
        {
            self.iso_grid = t;
            self.iso_id = Some(d.texels.id);
            changed = true;
        }
        if changed {
            self.bind_groups = bind_groups(
                device,
                &self.layouts,
                &self.globals,
                (&self.lut_view, &self.sampler),
                (&self.grid, &self.slice_uniform),
                (&self.iso_grid, &self.iso_uniform),
                (&self.shadows, &self.sky),
            );
        }
        let has_grid = grid.is_some_and(|g| self.grid_id == Some(g.id));
        let clips = |c: &[[f32; 4]]| -> [[f32; 4]; MAX_PREVIEW_PLANES] {
            std::array::from_fn(|i| c.get(i).copied().unwrap_or([0.0; 4]))
        };
        let slice_clips = slice.map_or(&[][..], |d| d.clips.as_slice());
        let u = SliceUniform {
            lo: grid.map_or([0.0; 4], |g| {
                let planes = slice.is_some_and(|d| d.grid.is_some());
                [
                    g.lo[0],
                    g.lo[1],
                    g.lo[2],
                    if has_grid && planes { 1.0 } else { 0.0 },
                ]
            }),
            side: grid.map_or([1.0; 4], |g| [g.side[0], g.side[1], g.side[2], 0.0]),
            dims: {
                let dims = grid.map_or([1; 3], |g| g.dims);
                [
                    dims[0] as f32,
                    dims[1] as f32,
                    dims[2] as f32,
                    slice_clips.len().min(MAX_PREVIEW_PLANES) as f32,
                ]
            },
            clips: clips(slice_clips),
        };
        queue.write_buffer(&self.slice_uniform, 0, bytemuck::bytes_of(&u));
        let buffer = |label: &str, verts: &[f32], stride: usize| {
            (!verts.is_empty()).then(|| {
                let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: bytemuck::cast_slice(verts),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                (buf, (verts.len() / stride) as u32)
            })
        };
        let floats = (FACE_STRIDE / 4) as usize;
        let planes = slice.and_then(|d| buffer("murmel-slice-planes", &slice_vertices(d), floats));
        let iso_box = iso
            .filter(|d| self.iso_id == Some(d.texels.id))
            .and_then(|d| {
                let g = &d.grid;
                let size: [f32; 3] = std::array::from_fn(|k| g.side[k] * g.dims[k] as f32);
                let u = IsoUniform {
                    lo: [g.lo[0], g.lo[1], g.lo[2], 0.0],
                    size: [
                        size[0],
                        size[1],
                        size[2],
                        if d.field.is_some() && has_grid {
                            1.0
                        } else {
                            0.0
                        },
                    ],
                    dims: [
                        g.dims[0] as f32,
                        g.dims[1] as f32,
                        g.dims[2] as f32,
                        d.clips.len().min(MAX_PREVIEW_PLANES) as f32,
                    ],
                    color: [d.color[0], d.color[1], d.color[2], d.selection_mix],
                    view: f32x3(to_eye),
                    clips: clips(&d.clips),
                };
                queue.write_buffer(&self.iso_uniform, 0, bytemuck::bytes_of(&u));
                let hi: [f32; 3] = std::array::from_fn(|k| g.lo[k] + size[k]);
                buffer("murmel-iso-box", &box_vertices(g.lo, hi), 3)
            });
        [planes, iso_box]
    }

    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("murmel-mesh"),
            source: wgpu::ShaderSource::Wgsl(shader_source().into()),
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("murmel-globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sky_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT.union(wgpu::ShaderStages::COMPUTE),
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let entries = [
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT.union(wgpu::ShaderStages::COMPUTE),
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT.union(wgpu::ShaderStages::COMPUTE),
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT.union(wgpu::ShaderStages::COMPUTE),
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            // The shadows' depth maps (shadow.rs), read texel by texel.
            wgpu::BindGroupLayoutEntry {
                binding: 7,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 8,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            // A sky of your own: its picture and its blurred copies.
            sky_entry(9),
            sky_entry(10),
            wgpu::BindGroupLayoutEntry {
                binding: 11,
                visibility: wgpu::ShaderStages::FRAGMENT.union(wgpu::ShaderStages::COMPUTE),
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ];
        let fewer: Vec<_> = entries
            .iter()
            .filter(|e| !CLEAR_LEAVES_OUT.contains(&e.binding))
            .copied()
            .collect();
        let layouts = [&entries[..], &fewer].map(|entries| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("murmel-globals"),
                entries,
            })
        });
        let layout = &layouts[0];
        // The colour table: LUT_SIZE sRGB texels in one row, mixed
        // linearly between texels.
        let lut = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("murmel-colormap"),
            size: wgpu::Extent3d {
                width: murmel_engine::colormap::LUT_SIZE as u32,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("murmel-colormap"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let lut_view = lut.create_view(&Default::default());
        let slice_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("murmel-slice-grid"),
            size: std::mem::size_of::<SliceUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let grid = grid_texture(device, [1, 1, 1], wgpu::TextureFormat::Rg32Float);
        let iso_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("murmel-iso-grid"),
            size: std::mem::size_of::<IsoUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let iso_grid = grid_texture(device, [1, 1, 1], wgpu::TextureFormat::Rg16Float);
        let face_attrs = FACE_ATTRS;
        let shadows = shadow::ShadowMaps::new(
            device,
            &globals,
            wgpu::VertexBufferLayout {
                array_stride: FACE_STRIDE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &face_attrs,
            },
        );
        let sky = sky::SkyMaps::new(device);
        let bind_groups = bind_groups(
            device,
            &layouts,
            &globals,
            (&lut_view, &sampler),
            (&grid, &slice_uniform),
            (&iso_grid, &iso_uniform),
            (&shadows, &sky),
        );
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("murmel"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let pipeline = |label: &str,
                        vs: &str,
                        fs: &str,
                        buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                        topology: wgpu::PrimitiveTopology,
                        depth: wgpu::DepthStencilState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology,
                    ..Default::default()
                },
                depth_stencil: Some(depth),
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let line_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let faces = |label: &str, bias: wgpu::DepthBiasState| {
            pipeline(
                label,
                "vs_face",
                "fs_face",
                &[Some(wgpu::VertexBufferLayout {
                    array_stride: FACE_STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &face_attrs,
                })],
                wgpu::PrimitiveTopology::TriangleList,
                wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias,
                },
            )
        };
        let mesh_pipeline = faces("murmel-mesh-faces", MESH_BIAS);
        let face_pipeline = faces("murmel-faces", FACE_BIAS);
        let geometry_pipeline = faces("murmel-geometry-faces", GEOMETRY_BIAS);
        let front_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("murmel-faces-front"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_face_front"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: FACE_STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &face_attrs,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            // Over the faces drawn before it, whose depth stays, so the
            // edges and results that come after lie as they did.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_face"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let line_pipeline = pipeline(
            "murmel-edges",
            "vs_line",
            "fs_line",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: 24,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &line_attrs,
            })],
            wgpu::PrimitiveTopology::LineList,
            wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            },
        );
        let outline_pipeline = pipeline(
            "murmel-outline",
            "vs_line",
            "fs_line",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: 24,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &line_attrs,
            })],
            wgpu::PrimitiveTopology::LineList,
            wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            },
        );
        // A segment is two line vertices (position, colour) in a row: as an
        // instance, the first vertex at offset 0, the second at 24.
        let wide_attrs = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x3
        ];
        let wide_layout = wgpu::VertexBufferLayout {
            array_stride: 48,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wide_attrs,
        };
        let wide_pipeline = pipeline(
            "murmel-wide-edges",
            "vs_wide",
            "fs_line",
            &[Some(wide_layout.clone())],
            wgpu::PrimitiveTopology::TriangleList,
            wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            },
        );
        let thick_pipeline = pipeline(
            "murmel-thick-lines",
            "vs_thick",
            "fs_line",
            &[Some(wide_layout.clone())],
            wgpu::PrimitiveTopology::TriangleList,
            wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            },
        );
        // The blocking (Blocking editor, stage M1): the wall's depth, then
        // the edges behind it (dimmed, dashed), the halos, the edges in
        // front, and the selection over all.
        let depth_only = |compare, write| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: Default::default(),
        };
        let wall_depth_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("murmel-wall-depth"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_face"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: FACE_STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &face_attrs,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            // Pushed back further than the see-through faces' own bias,
            // so those still pass the depth test against it, and edges
            // lying on the wall count as in front.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 8,
                    slope_scale: 3.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_wall_depth"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let block_pipeline = |label: &str, vs: &str, fs: &str, depth| {
            pipeline(
                label,
                vs,
                fs,
                &[Some(wide_layout.clone())],
                wgpu::PrimitiveTopology::TriangleList,
                depth,
            )
        };
        let block_hidden_pipeline = block_pipeline(
            "murmel-blocks-hidden",
            "vs_block",
            "fs_block_hidden",
            depth_only(wgpu::CompareFunction::Greater, false),
        );
        let block_halo_pipeline = block_pipeline(
            "murmel-blocks-halo",
            "vs_block_halo",
            "fs_block_halo",
            depth_only(wgpu::CompareFunction::Less, true),
        );
        let block_front_pipeline = block_pipeline(
            "murmel-blocks-front",
            "vs_block",
            "fs_block_front",
            depth_only(wgpu::CompareFunction::LessEqual, true),
        );
        let block_selected_pipeline = block_pipeline(
            "murmel-blocks-selected",
            "vs_block",
            "fs_block_selected",
            depth_only(wgpu::CompareFunction::Always, false),
        );
        let wide_outline_pipeline = pipeline(
            "murmel-wide-outline",
            "vs_wide",
            "fs_line",
            &[Some(wide_layout)],
            wgpu::PrimitiveTopology::TriangleList,
            wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            },
        );
        // The ground's shadow: a darkening blended over what is behind,
        // tested against the faces' depth but writing none.
        let ground_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("murmel-ground"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_ground"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_ground"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // The visible floor: blended at its rim, tested against the faces
        // and written into the depth, so what lies under it stays hidden.
        let floor_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("murmel-floor"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_floor"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_floor"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let bg_pipeline = pipeline(
            "murmel-background",
            "vs_bg",
            "fs_bg",
            &[],
            wgpu::PrimitiveTopology::TriangleList,
            wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            },
        );
        let slice_pipeline = pipeline(
            "murmel-slice-preview",
            "vs_face",
            "fs_slice",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: FACE_STRIDE,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &face_attrs,
            })],
            wgpu::PrimitiveTopology::TriangleList,
            wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: FACE_BIAS,
            },
        );
        // The iso preview draws the back faces of its grid's box (so the
        // eye may be inside it) and writes the depth of the surface found.
        let box_attrs = wgpu::vertex_attr_array![0 => Float32x3];
        let iso_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("murmel-iso-preview"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_box"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 12,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &box_attrs,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Front),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_iso"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let see_through = |label: &str, bias: wgpu::DepthBiasState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_face"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: FACE_STRIDE,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &face_attrs,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                // Tested against the opaque faces, never written: every
                // see-through face behind none adds in.
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias,
                }),
                multisample: wgpu::MultisampleState {
                    count: SAMPLES,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_face_oit"),
                    compilation_options: Default::default(),
                    targets: &[
                        Some(wgpu::ColorTargetState {
                            format: ACCUM,
                            blend: Some(wgpu::BlendState {
                                color: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::One,
                                    dst_factor: wgpu::BlendFactor::One,
                                    operation: wgpu::BlendOperation::Add,
                                },
                                alpha: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::One,
                                    dst_factor: wgpu::BlendFactor::One,
                                    operation: wgpu::BlendOperation::Add,
                                },
                            }),
                            write_mask: wgpu::ColorWrites::ALL,
                        }),
                        Some(wgpu::ColorTargetState {
                            format: REVEAL,
                            blend: Some(wgpu::BlendState {
                                color: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::Zero,
                                    dst_factor: wgpu::BlendFactor::OneMinusSrc,
                                    operation: wgpu::BlendOperation::Add,
                                },
                                alpha: wgpu::BlendComponent {
                                    src_factor: wgpu::BlendFactor::Zero,
                                    dst_factor: wgpu::BlendFactor::OneMinusSrc,
                                    operation: wgpu::BlendOperation::Add,
                                },
                            }),
                            write_mask: wgpu::ColorWrites::ALL,
                        }),
                    ],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let mesh_oit_pipeline = see_through("murmel-mesh-faces-oit", MESH_BIAS);
        let oit_pipeline = see_through("murmel-faces-oit", FACE_BIAS);
        let oit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("murmel-oit"),
            source: wgpu::ShaderSource::Wgsl(include_str!("oit.wgsl").into()),
        });
        let texture_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("murmel-oit"),
            entries: &[texture_entry(0), texture_entry(1)],
        });
        let composite_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("murmel-oit"),
                bind_group_layouts: &[Some(&composite_layout)],
                immediate_size: 0,
            });
        let composite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("murmel-oit-composite"),
            layout: Some(&composite_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &oit_shader,
                entry_point: Some("vs_full"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &oit_shader,
                entry_point: Some("fs_composite"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            globals,
            lut,
            lut_key: None,
            mesh_oit_pipeline,
            oit_pipeline,
            composite_pipeline,
            composite_layout,
            bind_groups,
            iso_pipeline,
            iso_uniform,
            iso_grid,
            iso_id: None,
            slice_pipeline,
            layouts,
            lut_view,
            sampler,
            slice_uniform,
            grid,
            grid_id: None,
            mesh_pipeline,
            geometry_pipeline,
            front_pipeline,
            face_pipeline,
            line_pipeline,
            outline_pipeline,
            wide_pipeline,
            wide_outline_pipeline,
            thick_pipeline,
            bg_pipeline,
            geometry: [None, None],
            mesh_key: None,
            crease: None,
            slots_key: None,
            layer: None,
            layer_revision: None,
            blocks: None,
            blocks_revision: None,
            wall_depth_pipeline,
            block_hidden_pipeline,
            block_halo_pipeline,
            block_front_pipeline,
            block_selected_pipeline,
            revision: None,
            targets: None,
            piece: PIECE_BYTES.min(device.limits().max_buffer_size),
            sight: sight::SightGpu::new(device),
            porous: porous::PorousGpu::new(device),
            gas: None,
            particles: None,
            rider: None,
            clear: None,
            shadows,
            sky,
            extras_box: None,
            setting: None,
            tracer: None,
            ground_pipeline,
            floor_pipeline,
        }
    }

    /// Upload `surface`: its extras alone when its own faces are those
    /// uploaded already (the same [`murmel_engine::surface::BuildKey`]),
    /// else both parts.
    fn upload(
        &mut self,
        device: &wgpu::Device,
        surface: Option<&Surface>,
        slots: &murmel_engine::session::MaterialSlots,
        crease: Option<f32>,
    ) {
        let Some(s) = surface else {
            self.geometry = [None, None];
            self.mesh_key = None;
            self.extras_box = None;
            return;
        };
        if self.mesh_key != Some((s.key.0, slots.mesh)) {
            self.geometry[0] = geometry(device, s, Part::Mesh, self.piece, slots, crease);
            self.mesh_key = Some((s.key.0, slots.mesh));
        }
        self.geometry[1] = geometry(device, s, Part::Extras, self.piece, slots, crease);
        let extras = s.positions.get(s.extras_at.vertices..).unwrap_or_default();
        self.extras_box = extras.iter().fold(None, |b, &p| Some(grown(b, p)));
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let tex = |label: &str, format, samples, usage, view_formats: &[wgpu::TextureFormat]| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats,
            })
        };
        let msaa = tex(
            "murmel-msaa",
            FORMAT,
            SAMPLES,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
            &[],
        );
        let depth = tex(
            "murmel-depth",
            DEPTH,
            SAMPLES,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            &[],
        );
        let resolve = tex(
            "murmel-view",
            FORMAT,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            &[wgpu::TextureFormat::Rgba8Unorm],
        );
        self.targets = Some(Targets {
            size,
            msaa: msaa.create_view(&Default::default()),
            depth: depth.create_view(&Default::default()),
            resolve_view: resolve.create_view(&Default::default()),
            gamma_view: resolve.create_view(&wgpu::TextureViewDescriptor {
                format: Some(wgpu::TextureFormat::Rgba8Unorm),
                ..Default::default()
            }),
            resolve,
            oit: None,
        });
    }

    /// Make the targets of the see-through faces for the current size,
    /// unless made.
    fn ensure_oit(&mut self, device: &wgpu::Device) {
        let Some(t) = &mut self.targets else { return };
        if t.oit.is_some() {
            return;
        }
        let extent = wgpu::Extent3d {
            width: t.size[0],
            height: t.size[1],
            depth_or_array_layers: 1,
        };
        let tex = |label: &str, format, samples, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let read = attach | wgpu::TextureUsages::TEXTURE_BINDING;
        let accum_resolved = tex("murmel-oit-accum", ACCUM, 1, read);
        let reveal_resolved = tex("murmel-oit-reveal", REVEAL, 1, read);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("murmel-oit"),
            layout: &self.composite_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&accum_resolved),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&reveal_resolved),
                },
            ],
        });
        t.oit = Some(OitTargets {
            accum: tex("murmel-oit-accum-msaa", ACCUM, SAMPLES, attach),
            reveal: tex("murmel-oit-reveal-msaa", REVEAL, SAMPLES, attach),
            accum_resolved,
            reveal_resolved,
            bind_group,
        });
    }

    /// Make the pipelines and the pictures of the clear bodies for the
    /// current size, unless made.
    fn ensure_clear(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: [u32; 2]) {
        let Some(t) = &self.targets else { return };
        let clear = self.clear.get_or_insert_with(|| {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("murmel-clear"),
                source: wgpu::ShaderSource::Wgsl(shader_source().into()),
            });
            refract::ClearGpu::new(
                device,
                queue,
                &self.layouts[1],
                &shader,
                &FACE_ATTRS,
                FACE_BIAS,
            )
        });
        clear.prepare(device, size, &t.depth);
    }

    /// Draw `view` into the renderer's texture and submit the work.
    pub fn render(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, view: &View<'_>) {
        let size = [view.size[0].max(1), view.size[1].max(1)];
        let slots_key = view.materials.key();
        let crease = view.look.smooth.then_some(view.look.crease_deg);
        if self.crease != Some(crease.map(f32::to_bits)) {
            // every buffer of faces holds normals: make them again
            self.crease = Some(crease.map(f32::to_bits));
            self.revision = None;
            self.mesh_key = None;
            self.layer_revision = None;
        }
        if self.revision != Some(view.revision) || self.slots_key != Some(slots_key) {
            self.upload(device, view.surface, view.materials, crease);
            self.revision = Some(view.revision);
            self.slots_key = Some(slots_key);
        }
        match view.layer {
            Some((s, r)) if self.layer_revision != Some(r) => {
                self.layer = geometry(device, s, Part::Mesh, self.piece, view.materials, crease);
                self.layer_revision = Some(r);
            }
            None => {
                self.layer = None;
                self.layer_revision = None;
            }
            _ => {}
        }
        self.ensure_targets(device, size);
        // See-through faces: the geometry's (a uniform) and the results'
        // (per vertex), drawn by order-independent transparency.
        let geometry_alpha = if view.geometry_alpha.is_finite() {
            view.geometry_alpha.clamp(0.0, 1.0)
        } else {
            1.0
        };
        // a material below opacity 1 makes its faces see-through too
        let table = &view.materials.table;
        // (a clear body is none of them, where the light bends)
        let lit = view.look.physical();
        let clear = |m: &murmel_engine::look::Material| lit && m.bends().is_some();
        let seen_through = |m: &murmel_engine::look::Material| m.opacity < 1.0 && !clear(m);
        let mesh_see_through = geometry_alpha < 1.0
            || table
                .get(usize::from(view.materials.mesh))
                .is_some_and(seen_through);
        let extras_see_through = self.geometry[1].as_ref().is_some_and(|g| g.see_through)
            || (self.geometry[1].is_some() && table.iter().any(seen_through));
        // The line-of-sight image stands in for the faces, edges and lines.
        let sight = view.sight;
        let faces = view.faces && sight.is_none();
        let edges = view.edges && sight.is_none();
        let rider = view.rider.filter(|_| sight.is_none());
        rider::RiderGpu::prepare(&mut self.rider, device, rider, crease, self.piece);
        let rider_see_through = rider.is_some_and(|d| seen_through(&d.material));
        // Clear bodies: which of the faces' parts may hold any.
        let clear_mesh = faces
            && table
                .get(usize::from(view.materials.mesh))
                .is_some_and(clear);
        let clear_extras = faces && self.geometry[1].is_some() && table.iter().any(clear);
        let clear_rider = rider.is_some_and(|d| clear(&d.material));
        let clear_liquid = sight.is_none()
            && view
                .particles
                .is_some_and(|d| d.surface.is_some() && d.paint.is_none() && clear(&d.material));
        let clears = clear_mesh || clear_extras || clear_rider || clear_liquid;
        if clears {
            self.ensure_clear(device, queue, size);
        }
        let oit = faces && (mesh_see_through || extras_see_through) || rider_see_through;
        if oit {
            self.ensure_oit(device);
        }
        let (origin, mut radius) = view
            .surface
            .map_or(([0.0; 3], 1.0), |s| (s.origin, s.radius));
        // The blocking may reach past the wall: the depth range holds it.
        if let Some(b) = view
            .blocks
            .filter(|b| !b.lines.is_empty() || !b.marks.is_empty())
        {
            let c = b.centre();
            let off = (0..3)
                .map(|k| (c[k] - origin[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            radius = radius.max(off + b.radius());
        }
        // The porous structure need not lie in the mesh: the depth range
        // takes in its box too (its corners are relative to `origin`).
        let radius = view.porous.map_or(radius, |d| {
            d.corners.iter().fold(radius, |r, c| {
                r.max(((c[0] * c[0] + c[1] * c[1] + c[2] * c[2]) as f64).sqrt())
            })
        });
        // Nor need the particles.
        let radius = view.particles.map_or(radius, |d| {
            let far = |k: usize| f64::from(d.corners[0][k].abs().max(d.corners[1][k].abs()));
            radius.max((far(0).powi(2) + far(1).powi(2) + far(2).powi(2)).sqrt())
        });
        // Nor need an added geometry: the depth range reaches it too.
        let reach = self.extras_box.map_or(radius, |b| {
            let far = |k: usize| b.lo[k].abs().max(b.hi[k].abs()) as f64;
            (far(0).powi(2) + far(1).powi(2) + far(2).powi(2)).sqrt()
        });
        let reach = if view.look.floor.shown {
            reach.max(radius) * f64::from(FLOOR_SIZE) * 1.5
                + f64::from(view.look.floor.height.abs())
        } else {
            reach
        };
        self.upload_blocks(device, view.blocks, origin);
        let frame = view.camera.frame_reaching(
            origin,
            radius,
            reach,
            view.tile.map_or(size[0] as f64 / size[1] as f64, |t| {
                t.full[0].max(1) as f64 / t.full[1].max(1) as f64
            }),
        );
        // The shadows: the sun's place in the lights' frame and in the
        // model, the maps' matrices round the scene's sphere, the ground.
        let look = view.look;
        let sh = look.shadows;
        let physical = look.physical() && faces;
        let sky = view
            .sky
            .filter(|_| look.environment == murmel_engine::look::Environment::Sky);
        // (a sky without a small bright spot casts no sharp shadow)
        let sun_on = physical && sh.sun && sky.is_none_or(|k| k.sun.is_some());
        let ao_on = physical && sh.occlusion > 0.0;
        // the floor takes the shadows itself
        let ground_on = physical && sh.ground && (sun_on || ao_on) && !look.floor.shown;
        let new_sky = sky.is_some_and(|k| self.sky.ensure(device, queue, k));
        if ((sun_on || ao_on) && self.shadows.ensure(device)) || new_sky {
            self.bind_groups = bind_groups(
                device,
                &self.layouts,
                &self.globals,
                (&self.lut_view, &self.sampler),
                (&self.grid, &self.slice_uniform),
                (&self.iso_grid, &self.iso_uniform),
                (&self.shadows, &self.sky),
            );
        }
        let up = glam::Vec3::from(look.up.up());
        let sun_env = glam::Vec3::from(match sky {
            Some(k) => k.sun_dir(sh.azimuth),
            None => sh.sun_dir(),
        });
        let sun_world = if look.follow_view {
            glam::Vec3::from(frame.right) * sun_env.x
                + glam::Vec3::from(frame.up) * sun_env.y
                + glam::Vec3::from(frame.to_eye) * sun_env.z
        } else {
            let right = glam::Vec3::from(look.up.right());
            right * sun_env.x + up * sun_env.y + right.cross(up) * sun_env.z
        }
        .normalize_or(up);
        // What the shadows cover: everything drawn. The mesh's sphere,
        // or a wider one when an added geometry or a result reaches out
        // of the mesh's box.
        let mesh_radius = radius as f32;
        let mesh_box = view.surface.and_then(|s| s.bounds.as_ref()).map(|b| {
            let rel = |v: [f64; 3]| std::array::from_fn(|k| (v[k] - origin[k]) as f32);
            Box3 {
                lo: rel(b.min),
                hi: rel(b.max),
            }
        });
        let mut drawn = mesh_box;
        let extras = self.extras_box.filter(|_| faces);
        let porous = view.porous.map(|d| d.corners.as_slice());
        for p in extras
            .iter()
            .flat_map(|b| [b.lo, b.hi])
            .chain(porous.into_iter().flatten().copied())
            .chain(view.particles.iter().flat_map(|d| d.corners))
        {
            drawn = Some(grown(drawn, p));
        }
        // How far along the up direction the model's lowest point is,
        // and the point in the middle of its plan at a height.
        let low = drawn.map(|b| {
            (0..3)
                .map(|k| (up[k] * b.lo[k]).min(up[k] * b.hi[k]))
                .sum::<f32>()
        });
        let middle = drawn.map_or(glam::Vec3::ZERO, |b| {
            0.5 * (glam::Vec3::from(b.lo) + glam::Vec3::from(b.hi))
        });
        let at_height = |h: f32| middle + up * (h - middle.dot(up));
        let floor_on = look.floor.shown && faces && drawn.is_some();
        let floor_height = low.unwrap_or(0.0) + look.floor.height - 1e-3 * mesh_radius;
        // A floor moved away from the model takes the shadows with it.
        let floor_apart = floor_on && look.floor.height != 0.0;
        if floor_apart {
            drawn = Some(grown(drawn, at_height(floor_height).to_array()));
        }
        let beyond = floor_apart
            || extras.is_some_and(|e| {
                let slack = 1e-3 * mesh_radius;
                mesh_box.is_none_or(|m| {
                    (0..3).any(|k| e.lo[k] < m.lo[k] - slack || e.hi[k] > m.hi[k] + slack)
                })
            });
        let (centre, r) = match drawn.filter(|_| beyond) {
            Some(b) => {
                let half = glam::Vec3::from(b.hi) - glam::Vec3::from(b.lo);
                let centre = glam::Vec3::from(b.lo) + 0.5 * half;
                (centre, (0.5 * half.length()).max(1e-6))
            }
            None => (glam::Vec3::ZERO, mesh_radius),
        };
        let light =
            |towards| shadow::light_matrix(towards, r) * glam::Mat4::from_translation(-centre);
        let sun_proj = light(sun_world);
        let dirs = shadow::ao_dirs();
        // the ground under the lowest point of what is drawn, in the
        // middle of its plan
        let ground_height = low.unwrap_or(-r) - 1e-3 * r;
        let ground_at = at_height(ground_height);
        // seen from below, the ground and the floor fade away
        let shows = |at: glam::Vec3| {
            let above = if frame.orthographic {
                glam::Vec3::from(frame.to_eye).dot(up)
            } else {
                let e = glam::Vec3::from(frame.eye);
                (e - at).dot(up) / e.distance(at).max(1e-9)
            };
            let t = (above / 0.12).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let floor_at = at_height(floor_height);
        let penumbra = match look.environment {
            murmel_engine::look::Environment::Studio => 0.10,
            murmel_engine::look::Environment::SoftBox => 0.22,
            _ => 0.02,
        };
        let f = view.field;
        if let Some(p) = f
            && self.lut_key != Some((p.map, p.reverse))
        {
            self.write_lut(queue, p.map, p.reverse);
        }
        let view_proj = match view.tile {
            Some(t) => t.matrix(size) * frame.view_proj,
            None => frame.view_proj,
        };
        // How large what is shown is: the depth of a clear body's colour
        // is a share of it unless given.
        let extent = drawn.map_or(2.0 * mesh_radius, |b| {
            glam::Vec3::from(b.hi).distance(glam::Vec3::from(b.lo))
        });
        let mut g = Globals {
            view_proj: view_proj.to_cols_array_2d(),
            eye: f32x3(frame.eye),
            to_eye: f32x3(frame.light),
            params: [
                if frame.orthographic { 1.0 } else { 0.0 },
                view.line_width.max(1.0),
                size[0] as f32,
                size[1] as f32,
            ],
            // w: the sine and cosine of the gradient's angle.
            bg_top: {
                let [r, g, b] = view.bg_top;
                [r, g, b, view.bg_angle.to_radians().sin()]
            },
            bg_bottom: {
                let [r, g, b] = view.bg_bottom;
                [r, g, b, view.bg_angle.to_radians().cos()]
            },
            field: f.map_or([0.0, 1.0, 1.0, 0.0], |p| {
                [p.lo, p.hi, p.bands as f32, p.lines as f32]
            }),
            field_mode: {
                let thick = THICK_PX * view.line_width.max(1.0);
                f.map_or([0.0, 0.0, 0.0, thick], |p| {
                    let mode = match p.mode {
                        murmel_engine::FieldMode::Flat => 1.0,
                        murmel_engine::FieldMode::Smooth => 2.0,
                        murmel_engine::FieldMode::Banded => 3.0,
                    };
                    // Lines keep their width in pixels on a HiDPI target.
                    [mode, p.line_mix, LINE_PX * view.scale.max(1.0), thick]
                })
            },
            contour: f.map_or([0.0; 4], |p| f32x3(p.line_color)),
            // the selection colour also for a surface in a material's own
            // colour (look.wgsl)
            selection: f.map_or(
                view.surface.map_or([0.0; 4], |s| f32x3(s.outline_color)),
                |p| f32x3(p.selection),
            ),
            clip_planes: std::array::from_fn(|i| {
                view.clip_planes.get(i).copied().unwrap_or([0.0; 4])
            }),
            clip_count: [
                view.clip_planes.len().min(MAX_PREVIEW_PLANES) as f32,
                0.0,
                0.0,
                0.0,
            ],
            alpha: [geometry_alpha, 0.0, 0.0, 0.0],
            clip_kinds: {
                let kind = |i: usize| f32::from(view.clip_kinds.get(i).copied().unwrap_or(3));
                [
                    [kind(0), kind(1), kind(2), kind(3)],
                    [kind(4), kind(5), kind(6), kind(7)],
                ]
            },
            cutouts: {
                let mut u = [[0.0; 4]; 4 * MAX_CUTOUTS];
                for (k, c) in view.cutouts.iter().take(MAX_CUTOUTS).enumerate() {
                    u[4 * k..4 * k + 4].copy_from_slice(&cutout_uniform(c, origin));
                }
                u
            },
            cutout_count: [view.cutouts.len().min(MAX_CUTOUTS) as f32, 0.0, 0.0, 0.0],
            tile: view.tile.map_or([1.0, 1.0, 0.0, 0.0], |t| t.ndc(size)),
            look: [
                match (view.look.environment, sky) {
                    (murmel_engine::look::Environment::Sky, None) => {
                        murmel_engine::look::Environment::Outdoor
                    }
                    (e, _) => e,
                }
                .code(),
                view.look.exposure,
                if view.look.follow_view { 1.0 } else { 0.0 },
                if view.look.smooth { 1.0 } else { 0.0 },
            ],
            cam_right: f32x3(frame.right),
            cam_up: f32x3(frame.up),
            cam_back: f32x3(frame.to_eye),
            materials: {
                let mut u = [[0.0; 4]; 3 * MAX_MATERIALS];
                let fallback = murmel_engine::look::Material::default();
                for k in 0..MAX_MATERIALS {
                    let m = table.get(k).or(table.first()).unwrap_or(&fallback);
                    u[3 * k..3 * k + 3].copy_from_slice(&m.uniform(extent));
                }
                u
            },
            shadow: [0.0, 0.0, 0.0, r],
            sun: [sun_world.x, sun_world.y, sun_world.z, penumbra],
            sun_env: f32x3(sun_env.into()),
            shadow_texel: [
                2.0 * r / shadow::SUN_SIDE as f32,
                2.0 * r / shadow::AO_SIDE as f32,
                AO_REACH * mesh_radius,
                shows(ground_at),
            ],
            ground: [ground_at.x, ground_at.y, ground_at.z, 1.6 * r],
            up: f32x3(up.to_array()),
            up_right: f32x3(look.up.right()),
            floor_at: [floor_at.x, floor_at.y, floor_at.z, FLOOR_SIZE * mesh_radius],
            floor_material: look.floor.material.uniform(extent),
            floor_color: {
                let [r, g, b] = view.floor_color;
                [r, g, b, shows(floor_at)]
            },
            sun_proj: sun_proj.to_cols_array_2d(),
            ao_proj: std::array::from_fn(|k| light(dirs[k]).to_cols_array_2d()),
            ao_dir: std::array::from_fn(|k| f32x3(dirs[k].into())),
            blocks: view.blocks.map_or([0.0; 4], |b| {
                let l = &b.look;
                let w = view.line_width.max(1.0);
                let dimmed = l.hidden == murmel_engine::blocking::Hidden::Dimmed;
                [
                    if dimmed { l.dim } else { 0.0 },
                    l.fade,
                    if dimmed { DASH_PX * w } else { 0.0 },
                    HALO_PX * w,
                ]
            }),
            blocks_depth: view.blocks.map_or([0.0; 4], |b| {
                let c = b.centre();
                let e = frame.eye;
                let d = (0..3)
                    .map(|k| (c[k] - origin[k] - f64::from(e[k])).powi(2))
                    .sum::<f64>()
                    .sqrt();
                let r = b.radius().max(1e-9);
                [
                    (d - r).max(0.0) as f32,
                    (d + r) as f32,
                    (HALO_PUSH * r) as f32,
                    0.0,
                ]
            }),
            rider: rider::placed(rider, origin),
            rider_material: rider.map_or([[0.0; 4]; 3], |d| d.material.uniform(extent)),
            particle_material: view
                .particles
                .map_or([[0.0; 4]; 3], |d| d.material.uniform(extent)),
            view_inverse: view_proj.as_dmat4().inverse().as_mat4().to_cols_array_2d(),
            sky: sky.map_or([1.0, 0.0, 0.0, 0.0], |k| {
                let [c, s] = k.turned(sh.azimuth);
                [c, s, if look.sky_behind { 1.0 } else { 0.0 }, 0.0]
            }),
            sky_sun: f32x3(sky.and_then(|k| k.sun).unwrap_or_default()),
            sky_matte: sky.map_or([[0.0; 4]; 9], |k| k.matte.map(f32x3)),
            view_kind: [
                if view.transparent { 1.0 } else { 0.0 },
                view.particles.map_or(0.0, |p| 2.0 * p.radius),
                0.0,
                0.0,
            ],
        };
        // What casts the shadows: the faces drawn, cut and see-through as
        // the view draws them. The maps are drawn again only when it (or
        // the sun) changed; the occlusion's not while a clip plane is
        // dragged.
        let casts = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (view.revision, slots_key, self.layer_revision, self.crease).hash(&mut h);
            for part in [
                bytemuck::bytes_of(&g.clip_planes),
                bytemuck::bytes_of(&g.clip_count),
                bytemuck::bytes_of(&g.clip_kinds),
                bytemuck::bytes_of(&g.cutouts),
                bytemuck::bytes_of(&g.cutout_count),
                bytemuck::bytes_of(&g.alpha),
                bytemuck::bytes_of(&g.materials),
                bytemuck::bytes_of(&r),
                bytemuck::bytes_of(&centre.to_array()),
            ] {
                part.hash(&mut h);
            }
            h.finish()
        };
        let sun_key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            casts.hash(&mut h);
            bytemuck::bytes_of(&g.sun_proj).hash(&mut h);
            h.finish()
        };
        let draw_sun = sun_on && self.shadows.sun_key != Some(sun_key);
        let dragging = view.layer.is_some() && self.shadows.ao_key.is_some();
        let draw_ao = ao_on && self.shadows.ao_key != Some(casts) && !dragging;
        if draw_sun {
            self.shadows.sun_key = Some(sun_key);
        }
        if draw_ao {
            self.shadows.ao_key = Some(casts);
        }
        g.shadow = [
            if sun_on { 1.0 } else { 0.0 },
            if ao_on && self.shadows.ao_key.is_some() {
                sh.occlusion
            } else {
                0.0
            },
            if ground_on { 1.0 } else { 0.0 },
            r,
        ];
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));
        let full = view.tile.map_or(size[1], |t| t.full[1]).max(1) as f32;
        self.setting = Some(trace::Setting {
            origin,
            radius: r,
            pixel: if frame.orthographic {
                2.0 * view.camera.half_height() as f32 / full
            } else {
                2.0 * (0.5 * view.camera.fov_deg.to_radians()).tan() as f32 / full
            },
            eye: (!frame.orthographic).then_some(frame.eye),
            floor: floor_on,
            ground: sh.ground && faces && !look.floor.shown,
            exposure: look.exposure,
        });
        let [planes, iso_box] = self.prepare_previews(device, queue, view, frame.to_eye);
        if let Some(d) = sight {
            self.sight.prepare(device, queue, d, size);
        }
        self.porous.prepare(
            device,
            queue,
            &self.layouts[0],
            view.porous.filter(|_| sight.is_none()),
        );
        let gas = view.gas.filter(|_| sight.is_none());
        if gas.is_some() && self.gas.is_none() {
            self.gas = Some(gas::GasGpu::new(device, queue));
        }
        if let Some(k) = &mut self.gas {
            k.prepare(device, queue, gas);
        }
        let shown = view.particles.filter(|_| sight.is_none());
        if shown.is_some() && self.particles.is_none() {
            self.particles = Some(particles::ParticlesGpu::new(device, &self.layouts[0]));
        }
        if let Some(gpu) = &mut self.particles {
            let eye = (!frame.orthographic).then_some(frame.eye);
            let px = shown.map_or(0.0, |d| {
                particles::largest_px(d, &g.view_proj, eye, size[1] as f32)
            });
            gpu.prepare(device, queue, shown, px);
            if let Some(c) = self.clear.as_ref().filter(|_| clear_liquid) {
                gpu.prepare_clear(device, &self.layouts[1], &c.layouts);
            }
        }
        // What the slice preview leaves out of the extras, as ranges of
        // their own buffers: the moving slices where they were built.
        let at = view.surface.map(|s| s.extras_at);
        let hide_faces = murmel_engine::slice_preview::merged(
            view.slice
                .iter()
                .flat_map(|d| d.hide_faces.iter().cloned())
                .chain(view.iso.iter().flat_map(|d| d.hide_faces.iter().cloned()))
                .collect(),
        );
        let shown = |hide: &[std::ops::Range<u32>], base: usize, len: u32| {
            let base = base as u32;
            let hide: Vec<std::ops::Range<u32>> = hide
                .iter()
                .filter(|r| r.end > base)
                .map(|r| r.start.max(base) - base..r.end - base)
                .collect();
            murmel_engine::slice_preview::shown_ranges(len, &hide)
        };
        let Some(t) = &self.targets else { return };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("murmel-frame"),
        });
        let all = |_: usize, len: u32, _: bool| std::iter::once(0..len).collect();
        let cast = |pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline| {
            self.draw_faces(pass, pipeline, [true, true], &all);
        };
        if draw_sun {
            self.shadows.pass(&mut encoder, 0, &cast);
        }
        if draw_ao {
            for k in 1..=shadow::AO_DIRS {
                self.shadows.pass(&mut encoder, k, &cast);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("murmel-view"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.msaa,
                    depth_slice: None,
                    resolve_target: Some(&t.resolve_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(if view.transparent {
                            wgpu::Color::TRANSPARENT
                        } else {
                            wgpu::Color::BLACK
                        }),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        // The see-through faces test against it after.
                        store: if oit || clears || gas.is_some() {
                            wgpu::StoreOp::Store
                        } else {
                            wgpu::StoreOp::Discard
                        },
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_groups[0], &[]);
            if !view.transparent {
                pass.set_pipeline(&self.bg_pipeline);
                pass.draw(0..3, 0..1);
            }
            if sight.is_some() {
                self.sight.draw(&mut pass);
                pass.set_bind_group(0, &self.bind_groups[0], &[]);
            }
            // One-pixel lines keep the line list, so the window and the
            // render tests draw exactly as before.
            let wide = view.line_width > 1.0;
            // Faces, then edges, then streamlines, then the outline, each
            // the mesh's first and then the extras', as one buffer drew
            // them.
            let parts = || self.geometry.iter().flatten();
            // The ranges of each part drawn: all of the mesh's; of the
            // extras, what a slice preview does not leave out.
            let ranges = |k: usize, len: u32, faces: bool| match (k, view.slice, at) {
                (1, _, Some(at)) if faces => shown(&hide_faces, at.indices, len),
                (1, Some(d), Some(at)) => shown(&d.hide_edges, at.edges, len),
                _ => std::iter::once(0..len).collect(),
            };
            if faces {
                // The opaque faces: the mesh's unless see-through, the
                // extras' (as instance 2) whose results are opaque.
                if !mesh_see_through {
                    self.draw_faces(&mut pass, &self.mesh_pipeline, [true, false], &ranges);
                    self.draw_fronts(&mut pass, [true, false], &ranges);
                }
                // The geometries with an inside colour first, so that
                // the results lying on them come over them.
                let two_sided = self.geometry[1].as_ref().map_or(&[][..], |g| &g.two_sided);
                let own = |k: usize, len: u32, faces: bool| -> Vec<std::ops::Range<u32>> {
                    ranges(k, len, faces)
                        .into_iter()
                        .flat_map(|r| {
                            two_sided
                                .iter()
                                .map(move |t| t.start.max(r.start)..t.end.min(r.end))
                        })
                        .filter(|r| r.start < r.end)
                        .collect()
                };
                let rest = |k: usize, len: u32, faces: bool| -> Vec<std::ops::Range<u32>> {
                    let mut out = Vec::new();
                    for r in ranges(k, len, faces) {
                        let mut at = r.start;
                        for t in two_sided {
                            let (lo, hi) = (t.start.max(at), t.end.min(r.end));
                            if lo < hi {
                                out.push(at..lo);
                                at = hi;
                            }
                        }
                        out.push(at..r.end);
                    }
                    out.retain(|r| r.start < r.end);
                    out
                };
                if !two_sided.is_empty() {
                    self.draw_faces(&mut pass, &self.geometry_pipeline, [false, true], &own);
                    self.draw_fronts(&mut pass, [false, true], &own);
                }
                self.draw_faces(&mut pass, &self.face_pipeline, [false, true], &rest);
                if let Some((buf, count)) = &planes {
                    pass.set_pipeline(&self.slice_pipeline);
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..*count, 0..1);
                }
                if let Some((buf, count)) = &iso_box {
                    pass.set_pipeline(&self.iso_pipeline);
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..*count, 0..1);
                }
            }
            // The object in front of a ride is solid in every render mode.
            if let Some(r) = self.rider.as_ref().filter(|_| !rider_see_through) {
                r.draw(&mut pass, &self.geometry_pipeline);
            }
            // So is the porous structure.
            self.porous.draw(&mut pass);
            if let Some(gpu) = &self.particles {
                pass.set_bind_group(0, &self.bind_groups[0], &[]);
                gpu.draw(&mut pass);
            }
            if floor_on {
                pass.set_bind_group(0, &self.bind_groups[0], &[]);
                pass.set_pipeline(&self.floor_pipeline);
                pass.draw(0..6, 0..1);
            }
            if ground_on {
                pass.set_bind_group(0, &self.bind_groups[0], &[]);
                pass.set_pipeline(&self.ground_pipeline);
                pass.draw(0..6, 0..1);
            }
            let lines = |pass: &mut wgpu::RenderPass<'_>,
                         pieces: &[LinePiece],
                         count: std::ops::Range<u32>,
                         narrow: &wgpu::RenderPipeline,
                         widened: &wgpu::RenderPipeline| {
                for (p, count) in within(pieces, |p| p.at.clone(), count) {
                    pass.set_vertex_buffer(0, p.vertices.slice(..));
                    if wide {
                        pass.set_pipeline(widened);
                        pass.draw(0..6, count.start / 2..count.end / 2);
                    } else {
                        pass.set_pipeline(narrow);
                        pass.draw(count, 0..1);
                    }
                }
            };
            if edges {
                for (k, geo) in self.geometry.iter().enumerate() {
                    let Some(geo) = geo else { continue };
                    for r in ranges(k, geo.edge_count, false) {
                        let (n, w) = (&self.line_pipeline, &self.wide_pipeline);
                        lines(&mut pass, &geo.edges, r, n, w);
                    }
                }
                // The layer's edges as instance 1 of one-pixel lines (a
                // clip drag is only drawn in the window; pictures settle
                // the exact cut first).
                if let Some(geo) = &self.layer {
                    pass.set_pipeline(&self.line_pipeline);
                    for p in &geo.edges {
                        pass.set_vertex_buffer(0, p.vertices.slice(..));
                        pass.draw(0..p.at.len() as u32, 1..2);
                    }
                }
            }
            for geo in parts().filter(|_| sight.is_none()) {
                let (n, w) = (&self.line_pipeline, &self.wide_pipeline);
                lines(&mut pass, &geo.streams, 0..geo.stream_count, n, w);
                // Thick lines always widened, whatever the line width.
                pass.set_pipeline(&self.thick_pipeline);
                for (p, count) in within(&geo.thick, |p| p.at.clone(), 0..geo.thick_count) {
                    pass.set_vertex_buffer(0, p.vertices.slice(..));
                    pass.draw(0..6, count.start / 2..count.end / 2);
                }
            }
            for geo in parts().filter(|_| sight.is_none()) {
                let (n, w) = (&self.outline_pipeline, &self.wide_outline_pipeline);
                lines(&mut pass, &geo.outline, 0..geo.outline_count, n, w);
            }
            if let (Some((buf, count)), Some(b)) = (&self.blocks, view.blocks)
                && sight.is_none()
            {
                // A see-through wall leaves no depth: lay it down alone.
                if faces && mesh_see_through {
                    self.draw_faces(&mut pass, &self.wall_depth_pipeline, [true, false], &ranges);
                }
                pass.set_vertex_buffer(0, buf.slice(..));
                let mut steps = Vec::new();
                if b.look.hidden != murmel_engine::blocking::Hidden::Off {
                    steps.push(&self.block_hidden_pipeline);
                }
                if b.look.halos && !view.transparent {
                    steps.push(&self.block_halo_pipeline);
                }
                steps.push(&self.block_front_pipeline);
                steps.push(&self.block_selected_pipeline);
                for p in steps {
                    pass.set_pipeline(p);
                    pass.draw(0..6, 0..*count);
                }
            }
        }
        if let Some(o) = t.oit.as_ref().filter(|_| oit) {
            // The see-through faces, behind none of the opaque ones,
            // added up without sorting.
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("murmel-see-through"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &o.accum,
                        depth_slice: None,
                        resolve_target: Some(&o.accum_resolved),
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Discard,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &o.reveal,
                        depth_slice: None,
                        resolve_target: Some(&o.reveal_resolved),
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                            store: wgpu::StoreOp::Discard,
                        },
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: if clears || gas.is_some() {
                            wgpu::StoreOp::Store
                        } else {
                            wgpu::StoreOp::Discard
                        },
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_groups[0], &[]);
            let ranges = |k: usize, len: u32, faces: bool| match (k, view.slice, at) {
                (1, _, Some(at)) if faces => shown(&hide_faces, at.indices, len),
                _ => std::iter::once(0..len).collect(),
            };
            self.draw_faces(
                &mut pass,
                &self.mesh_oit_pipeline,
                [faces && mesh_see_through, false],
                &ranges,
            );
            self.draw_faces(
                &mut pass,
                &self.oit_pipeline,
                [false, faces && extras_see_through],
                &ranges,
            );
            if let Some(r) = self.rider.as_ref().filter(|_| rider_see_through) {
                r.draw(&mut pass, &self.oit_pipeline);
            }
            drop(pass);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("murmel-see-through-composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.resolve_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.composite_pipeline);
            pass.set_bind_group(0, &o.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some(k) = self.gas.as_mut().filter(|k| k.on) {
            k.draw(
                device,
                &mut encoder,
                (&self.layouts[0], &self.bind_groups[0]),
                &t.resolve_view,
                &t.depth,
            );
        }
        if let Some(c) = self.clear.as_ref().filter(|_| clears) {
            // The clear bodies last, over the picture of all the rest.
            let ranges = |k: usize, len: u32, faces: bool| match (k, view.slice, at) {
                (1, _, Some(at)) if faces => shown(&hide_faces, at.indices, len),
                _ => std::iter::once(0..len).collect(),
            };
            let draw = |pass: &mut wgpu::RenderPass<'_>, step: refract::Step| {
                let (pipeline, which, rider) = match c.faces.pipeline(step) {
                    Some(p) => (p, [clear_mesh, clear_extras], clear_rider),
                    None => (
                        &c.veil,
                        [faces && mesh_see_through, faces && extras_see_through],
                        rider_see_through,
                    ),
                };
                self.draw_faces(pass, pipeline, which, &ranges);
                if let Some(r) = self.rider.as_ref().filter(|_| rider) {
                    r.draw(pass, pipeline);
                }
                if let Some(p) = self.particles.as_ref().filter(|_| clear_liquid) {
                    p.draw_clear(pass, step);
                }
            };
            c.draw(
                &mut encoder,
                &self.bind_groups[1],
                (&t.resolve, &t.resolve_view),
                (&t.msaa, &t.depth),
                view.clear_layers,
                &draw,
            );
        }
        queue.submit([encoder.finish()]);
    }

    /// Upload the blocking's segments when it changed: positions
    /// relative to `origin`, a corner mark as a segment of no length.
    fn upload_blocks(
        &mut self,
        device: &wgpu::Device,
        blocks: Option<&murmel_engine::blocking::BlockDraw>,
        origin: [f64; 3],
    ) {
        let Some(b) = blocks else {
            self.blocks = None;
            self.blocks_revision = None;
            return;
        };
        if self.blocks_revision == Some(b.revision) && self.blocks.is_some() {
            return;
        }
        let rel = |p: [f64; 3]| std::array::from_fn(|k| (p[k] - origin[k]) as f32);
        let w = b.look.line_px;
        let mut v: Vec<BlockVertex> = b
            .lines
            .iter()
            .map(|l| BlockVertex {
                p0: rel(l.a),
                color: l.color,
                p1: rel(l.b),
                extra: [w * l.width, if l.selected { 1.0 } else { 0.0 }, 0.0],
            })
            .collect();
        // A corner mark: flags 2, plus 1 selected, 4 x its shape (the
        // tie), 16 hollow (in no block yet); the hovered one larger.
        v.extend(b.marks.iter().map(|m| {
            let flags =
                2 + u32::from(m.selected) + 4 * m.shape.code() + if m.loose { 16 } else { 0 };
            BlockVertex {
                p0: rel(m.at),
                color: m.color,
                p1: rel(m.at),
                extra: [
                    b.look.corner_px * if m.hover { 1.5 } else { 1.0 },
                    flags as f32,
                    0.0,
                ],
            }
        }));
        self.blocks = vertex_buffer(
            device,
            "murmel-blocks",
            bytemuck::cast_slice(&v),
            wgpu::BufferUsages::VERTEX,
            self.piece,
        )
        .map(|buf| (buf, v.len() as u32));
        self.blocks_revision = Some(b.revision);
    }

    /// Draw the faces with `pipeline`: the mesh's and the clip drag's
    /// thin layer (instances 0 and 1) when `which[0]`, the extras'
    /// (instance 2, each face with its result's opacity) when `which[1]`,
    /// within `ranges` of each part.
    fn draw_faces(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        which: [bool; 2],
        ranges: &dyn Fn(usize, u32, bool) -> Vec<std::ops::Range<u32>>,
    ) {
        self.draw_pieces(pass, pipeline, which, ranges, &|_| true);
    }

    /// Draw the fronts of the faces with an inside colour once more at
    /// their true depth (vs_face_front in mesh.wgsl says why).
    fn draw_fronts(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        which: [bool; 2],
        ranges: &dyn Fn(usize, u32, bool) -> Vec<std::ops::Range<u32>>,
    ) {
        self.draw_pieces(pass, &self.front_pipeline, which, ranges, &|p| p.two_sided);
    }

    /// [`MeshRenderer::draw_faces`] of the pieces `of` takes.
    fn draw_pieces(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        which: [bool; 2],
        ranges: &dyn Fn(usize, u32, bool) -> Vec<std::ops::Range<u32>>,
        of: &dyn Fn(&FacePiece) -> bool,
    ) {
        for (k, geo) in self.geometry.iter().enumerate() {
            let Some(geo) = geo.as_ref().filter(|g| g.index_count > 0 && which[k]) else {
                continue;
            };
            let inst = if k == 0 { 0..1 } else { 2..3 };
            pass.set_pipeline(pipeline);
            for r in ranges(k, geo.index_count, true) {
                for (p, r) in within(&geo.faces, |p| p.at.clone(), r).filter(|(p, _)| of(p)) {
                    pass.set_vertex_buffer(0, p.vertices.slice(..));
                    pass.set_index_buffer(p.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(r, 0, inst.clone());
                }
            }
        }
        // The thin layer as instance 1, which the preview planes leave
        // uncut.
        if let Some(geo) = self
            .layer
            .as_ref()
            .filter(|g| g.index_count > 0 && which[0])
        {
            pass.set_pipeline(pipeline);
            for p in geo.faces.iter().filter(|p| of(p)) {
                pass.set_vertex_buffer(0, p.vertices.slice(..));
                pass.set_index_buffer(p.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..p.at.len() as u32, 0, 1..2);
            }
        }
    }

    /// Fill the colour table with colour map `id`, turned when `reverse`.
    fn write_lut(&mut self, queue: &wgpu::Queue, id: &'static str, reverse: bool) {
        let Some(map) = murmel_engine::colormap::get(id) else {
            return;
        };
        let texels = map.lut(reverse);
        let n = texels.len() as u32;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.lut,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * n),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: n,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        self.lut_key = Some((id, reverse));
    }

    /// The rendered image (sRGB), valid after [`MeshRenderer::render`].
    pub fn texture(&self) -> Option<&wgpu::Texture> {
        self.targets.as_ref().map(|t| &t.resolve)
    }

    pub fn texture_view(&self) -> Option<&wgpu::TextureView> {
        self.targets.as_ref().map(|t| &t.resolve_view)
    }

    /// The image as gamma-encoded `Rgba8Unorm`, the way egui samples its
    /// own textures; use this view to show the image in egui.
    pub fn egui_view(&self) -> Option<&wgpu::TextureView> {
        self.targets.as_ref().map(|t| &t.gamma_view)
    }

    /// Trace the view last rendered ([`MeshRenderer::render`]) ray by
    /// ray, and give its pixels as [`MeshRenderer::read_rgba`] does, but
    /// with straight alpha.
    pub fn trace(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &View<'_>,
        trace: &Trace,
        watch: Watch<'_>,
    ) -> Result<Vec<u8>, RenderError> {
        let set = self
            .setting
            .as_ref()
            .ok_or_else(|| RenderError::new("RENDER002", "nothing rendered yet"))?;
        let layout = &self.layouts[0];
        let gas = self
            .gas
            .get_or_insert_with(|| gas::GasGpu::new(device, queue));
        self.tracer
            .get_or_insert_with(|| trace::Tracer::new(device, layout))
            .trace(
                device,
                queue,
                (&self.bind_groups[0], gas),
                view,
                set,
                trace,
                watch,
            )
    }

    /// Read the rendered image back as tightly packed RGBA8 rows.
    pub fn read_rgba(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Vec<u8>, RenderError> {
        let t = self
            .targets
            .as_ref()
            .ok_or_else(|| RenderError::new("RENDER002", "nothing rendered yet"))?;
        let [w, h] = t.size;
        let row = 4 * w;
        let padded =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("murmel-readback"),
            size: padded as u64 * h as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &t.resolve,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| RenderError::new("RENDER002", format!("poll: {e}")))?;
        rx.recv()
            .map_err(|e| RenderError::new("RENDER002", format!("map: {e}")))?
            .map_err(|e| RenderError::new("RENDER002", format!("map: {e}")))?;
        let data = slice
            .get_mapped_range()
            .map_err(|e| RenderError::new("RENDER002", format!("map: {e}")))?;
        let mut out = Vec::with_capacity((row * h) as usize);
        for y in 0..h as usize {
            let start = y * padded as usize;
            out.extend_from_slice(&data[start..start + row as usize]);
        }
        drop(data);
        buffer.unmap();
        Ok(out)
    }
}

/// An offscreen image of the session's view.
pub struct Shot {
    pub width: u32,
    pub height: u32,
    /// RGBA8 rows, sRGB, straight (not premultiplied) alpha.
    pub rgba: Vec<u8>,
    pub adapter: String,
}

/// How an offscreen picture is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shoot {
    pub width: u32,
    pub height: u32,
    /// Leave the background out: alpha 0 where no face or line is.
    pub transparent: bool,
    /// Width of edge lines in pixels (1 as in the window).
    pub line_width: f32,
    /// The background in place of the theme's viewport gradient (an
    /// export's solid colour or own gradient); `None`: the theme's.
    /// Ignored when `transparent`.
    pub backdrop: Option<murmel_engine::export_look::Backdrop>,
    /// The part of a larger picture to draw (`width` × `height` of it);
    /// `None`: the whole picture.
    pub tile: Option<Tile>,
    /// Follow the light ray by ray; `None`: the live picture.
    pub trace: Option<Trace>,
}

impl Shoot {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            transparent: false,
            line_width: 1.0,
            backdrop: None,
            tile: None,
            trace: None,
        }
    }
}

/// A renderer on the shared offscreen device, for one picture or the
/// frames of a movie (the mesh is uploaded once per surface revision).
pub struct Offscreen<'g> {
    gpu: &'g Gpu,
    renderer: MeshRenderer,
}

impl Offscreen<'_> {
    /// Render `session` as `shoot` says and read the picture back.
    pub fn shoot(
        &mut self,
        session: &murmel_engine::Session,
        shoot: &Shoot,
    ) -> Result<Shot, RenderError> {
        self.shoot_watched(session, shoot, &mut |_| true)
    }

    /// [`Offscreen::shoot`], with `watch` told how far a traced picture
    /// is and able to stop it (RENDER008).
    pub fn shoot_watched(
        &mut self,
        session: &murmel_engine::Session,
        shoot: &Shoot,
        watch: Watch<'_>,
    ) -> Result<Shot, RenderError> {
        let (width, height) = (shoot.width, shoot.height);
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(RenderError::new(
                "RENDER003",
                format!("{width} x {height} is outside 1..{MAX_SIDE}"),
            ));
        }
        // Pictures show the exact line-of-sight image, made here.
        let sight = if session.sight_shown() {
            let d = session
                .sight_exact([width, height])
                .map_err(|e| RenderError::new(e.code(), e.message()))?;
            Some(d)
        } else {
            None
        };
        self.shoot_with(session, shoot, sight.as_ref(), watch)
    }

    /// Render `session` as `shoot` says with `sight` as its line-of-sight
    /// image (none: the faces and lines), and read the picture back.
    pub fn shoot_sight(
        &mut self,
        session: &murmel_engine::Session,
        shoot: &Shoot,
        sight: Option<&murmel_engine::sight::SightDraw>,
    ) -> Result<Shot, RenderError> {
        self.shoot_with(session, shoot, sight, &mut |_| true)
    }

    fn shoot_with(
        &mut self,
        session: &murmel_engine::Session,
        shoot: &Shoot,
        sight: Option<&murmel_engine::sight::SightDraw>,
        watch: Watch<'_>,
    ) -> Result<Shot, RenderError> {
        let (width, height) = (shoot.width, shoot.height);
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(RenderError::new(
                "RENDER003",
                format!("{width} x {height} is outside 1..{MAX_SIDE}"),
            ));
        }
        let dark = session.theme.is_dark(None);
        let p = session.tokens.palette(dark);
        let field = session.field_paint();
        // What the window shows: during a clip preview, the surface cut on
        // the GPU (tools settle it first, so their pictures are exact).
        let drawn = session.drawn();
        let (surface, revision, planes, kinds, layer) = match &drawn {
            Some(d) => (
                Some(d.surface),
                d.revision,
                d.planes.as_slice(),
                d.kinds.as_slice(),
                d.layer,
            ),
            None => (None, session.surface_revision, &[][..], &[][..], None),
        };
        let cutouts: Vec<_> = session.display.active_cutouts().copied().collect();
        let slice = session.slice_drawn();
        let iso = session.iso_drawn();
        let porous = session.porous_drawn();
        let gas = session.gas_drawn();
        let particles = session.particles_drawn();
        let materials = session.material_slots();
        let blocks = session.block_draw();
        let rider = session.rider_drawn();
        let view = View {
            surface,
            revision,
            camera: &session.camera,
            size: [width, height],
            floor_color: session.tokens.mesh.floor.linear(),
            bg_top: shoot.backdrop.map_or(p.viewport_top.linear(), |b| b.top),
            bg_bottom: shoot
                .backdrop
                .map_or(p.viewport_bottom.linear(), |b| b.bottom),
            bg_angle: shoot.backdrop.map_or(0.0, |b| b.angle),
            faces: session.display.draw_faces(),
            edges: session.display.draw_edges(),
            line_width: shoot.line_width,
            transparent: shoot.transparent,
            field: field.as_ref(),
            // Contour lines widen with the edges of a scaled export.
            scale: shoot.line_width,
            clip_planes: planes,
            clip_kinds: kinds,
            cutouts: &cutouts,
            layer,
            slice: slice.as_ref(),
            iso: iso.as_ref(),
            porous: porous.as_ref(),
            gas: gas.as_ref(),
            particles: particles.as_ref(),
            geometry_alpha: session.display.geometry_alpha(),
            sight,
            tile: shoot.tile,
            look: session.look,
            sky: session.sky.as_deref(),
            materials: &materials,
            // (only the lights and colours are wanted of it)
            clear_layers: if shoot.trace.is_some() {
                1
            } else {
                CLEAR_LAYERS
            },
            blocks: blocks.as_ref(),
            rider: rider.as_ref(),
        };
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        self.renderer.render(device, queue, &view);
        let rgba = match &shoot.trace {
            // (the image along the line of sight is light traced already)
            Some(t) if sight.is_none() => self.renderer.trace(device, queue, &view, t, watch)?,
            _ => {
                let mut rgba = self.renderer.read_rgba(device, queue)?;
                if shoot.transparent {
                    unpremultiply_linear(&mut rgba);
                }
                rgba
            }
        };
        Ok(Shot {
            width,
            height,
            rgba,
            adapter: self.gpu.adapter.clone(),
        })
    }
}

/// Run `f` with a renderer on the shared offscreen device, which stays
/// locked meanwhile (one offscreen job at a time).
pub fn with_offscreen<R>(f: impl FnOnce(&mut Offscreen<'_>) -> R) -> Result<R, RenderError> {
    let gpu = Gpu::shared()?;
    let gpu = gpu
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut o = Offscreen {
        renderer: MeshRenderer::new(&gpu.device),
        gpu: &gpu,
    };
    Ok(f(&mut o))
}

/// Render `session` at `width` × `height` on a headless GPU.
pub fn render_session(
    session: &murmel_engine::Session,
    width: u32,
    height: u32,
) -> Result<Shot, RenderError> {
    render_session_with(session, &Shoot::new(width, height))
}

/// Render `session` at `width` × `height` on a headless GPU with `sight`
/// as its line-of-sight image (the GPU preview of a grid, say).
pub fn render_sight(
    session: &murmel_engine::Session,
    sight: &murmel_engine::sight::SightDraw,
    width: u32,
    height: u32,
) -> Result<Shot, RenderError> {
    with_offscreen(|o| o.shoot_sight(session, &Shoot::new(width, height), Some(sight)))?
}

/// Render `session` as `shoot` says on a headless GPU.
pub fn render_session_with(
    session: &murmel_engine::Session,
    shoot: &Shoot,
) -> Result<Shot, RenderError> {
    if !(1..=MAX_SIDE).contains(&shoot.width) || !(1..=MAX_SIDE).contains(&shoot.height) {
        return Err(RenderError::new(
            "RENDER003",
            format!(
                "{} x {} is outside 1..{MAX_SIDE}",
                shoot.width, shoot.height
            ),
        ));
    }
    with_offscreen(|o| o.shoot(session, shoot))?
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// The GPU resolves multisampled edges of a transparent picture to
/// colours premultiplied in linear light and stored as sRGB; PNG wants
/// straight alpha. Divide by alpha in linear light where 0 < alpha < 1.
pub fn unpremultiply_linear(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a == 0 || a == 255 {
            continue;
        }
        let af = a as f32 / 255.0;
        for c in &mut px[..3] {
            let lin = srgb_to_linear(*c as f32 / 255.0) / af;
            *c = (linear_to_srgb(lin.min(1.0)) * 255.0).round() as u8;
        }
    }
}

/// Encode RGBA8 rows as a PNG file.
pub fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), RenderError> {
    write_png_with(path, width, height, rgba, None)
}

/// Encode RGBA8 rows as a PNG file, with the resolution `dpi` stored in
/// its pHYs chunk when given (print size = pixels / dpi).
pub fn write_png_with(
    path: &Path,
    width: u32,
    height: u32,
    rgba: &[u8],
    dpi: Option<f64>,
) -> Result<(), RenderError> {
    let file = std::fs::File::create(path)
        .map_err(|e| RenderError::new("RENDER004", format!("{}: {e}", path.display())))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    if let Some(d) = dpi.filter(|d| d.is_finite() && *d > 0.0) {
        let ppm = (d / 0.0254).round() as u32;
        enc.set_pixel_dims(Some(png::PixelDimensions {
            xppu: ppm,
            yppu: ppm,
            unit: png::Unit::Meter,
        }));
    }
    let mut w = enc
        .write_header()
        .map_err(|e| RenderError::new("RENDER004", format!("{}: {e}", path.display())))?;
    w.write_image_data(rgba)
        .map_err(|e| RenderError::new("RENDER004", format!("{}: {e}", path.display())))?;
    w.finish()
        .map_err(|e| RenderError::new("RENDER004", format!("{}: {e}", path.display())))
}

/// Decode a PNG into RGBA8 (for render tests).
pub fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "PNG too large".to_string())?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err(format!("{}: not 8-bit RGBA", path.display()));
    }
    Ok((info.width, info.height, buf))
}

/// The share of pixels whose largest channel difference exceeds `tol`.
pub fn diff_share(a: &[u8], b: &[u8], tol: u8) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 1.0;
    }
    let bad = a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .filter(|(p, q)| p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > tol))
        .count();
    bad as f64 / (a.len() / 4) as f64
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// Keep rule: a surface drawn in pieces draws the picture of the same
    /// surface in one buffer each, with one-pixel and widened lines. A
    /// piece that drops or doubles a triangle, numbers its vertices from
    /// the wrong first one, or splits an edge between two pieces moves
    /// pixels here. The render tests draw every fixture in one piece (far
    /// below a GPU buffer), and only a mesh of tens of millions of cells
    /// needs several, so no other test draws pieces.
    /// Keep rule: of the GPU errors before the window shows one, the
    /// first is shown (the cause; those after it mostly follow from it),
    /// once. Keeping the last instead, or showing one again on every
    /// frame, fails here; the window has no GPU in its tests.
    #[test]
    fn the_first_gpu_error_is_shown_once() {
        let errors = GpuErrors::default();
        let e = |what: &str| wgpu::Error::Validation {
            source: Box::new(std::io::Error::other(what.to_string())),
            description: what.to_string(),
        };
        assert_eq!(errors.take(), None);
        errors.keep(&e("buffer too large"));
        errors.keep(&e("buffer is invalid"));
        let first = errors.take().unwrap();
        assert_eq!(first.code, "RENDER006");
        assert!(first.message.contains("buffer too large"), "{first:?}");
        assert_eq!(errors.take(), None);
    }

    #[test]
    fn a_surface_in_pieces_draws_the_same_picture() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut s = murmel_engine::Session::new(murmel_engine::Tokens::builtin().unwrap());
        s.viewport = [320.0, 240.0];
        s.open(&root.join("test-fixtures/vtkhdf/channel_fields.vtkhdf"))
            .unwrap();
        s.camera.set_standard(murmel_engine::StandardView::ISO);
        s.fit();
        // A slice, so the extras are drawn in pieces too; the mesh shows
        // its outline meanwhile.
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        s.display.slices = vec![murmel_engine::Slice::new(b.center(), [1.0, 0.0, 0.0])];
        s.display.mesh_look = murmel_engine::MeshLook::Outline;
        s.redraw();
        let gpu = Gpu::shared().unwrap();
        let gpu = gpu
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let pieces = |r: &MeshRenderer| -> Vec<(usize, usize)> {
            r.geometry
                .iter()
                .flatten()
                .map(|g| (g.faces.len(), g.edges.len()))
                .collect()
        };
        for line_width in [1.0, 2.0] {
            let shoot = Shoot {
                line_width,
                ..Shoot::new(320, 240)
            };
            let mut one = Offscreen {
                renderer: MeshRenderer::new(&gpu.device),
                gpu: &gpu,
            };
            let a = one.shoot(&s, &shoot).unwrap();
            let mut split = Offscreen {
                renderer: MeshRenderer::new(&gpu.device),
                gpu: &gpu,
            };
            split.renderer.piece = 4096;
            let b = split.shoot(&s, &shoot).unwrap();
            // The mesh as its faint outline (lines only) and the slice
            // (faces and edges): one piece each, or many.
            assert_eq!(pieces(&one.renderer), [(0, 1), (1, 1)]);
            let p = pieces(&split.renderer);
            assert!(
                p[0].0 == 0 && p[0].1 > 1 && p[1].0 > 1 && p[1].1 > 1,
                "{p:?}"
            );
            let differ = a.rgba.iter().zip(&b.rgba).filter(|(x, y)| x != y).count();
            assert_eq!(differ, 0, "line width {line_width}");
        }
    }

    /// Invariant (cards 2 to 4 of 2026-12-01): the see-through geometry
    /// shows the slice inside it, which its opaque faces hide; a
    /// see-through slice lets the geometry behind it show; and the
    /// blend draws the same picture from one piece or many.
    #[test]
    fn see_through_faces_show_what_is_behind() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut s = murmel_engine::Session::new(murmel_engine::Tokens::builtin().unwrap());
        s.viewport = [320.0, 240.0];
        s.open(&root.join("test-fixtures/vtkhdf/channel_fields.vtkhdf"))
            .unwrap();
        s.camera.set_standard(murmel_engine::StandardView::ISO);
        s.fit();
        let b = s.mesh.as_ref().unwrap().mesh.bounds();
        s.display.slices = vec![murmel_engine::Slice::new(b.center(), [1.0, 0.0, 0.0])];
        s.redraw();
        // The first results turn the geometry see-through.
        assert!(s.display.see_through());
        assert!(s.display.geometry_alpha() < 1.0);
        let gpu = Gpu::shared().unwrap();
        let gpu = gpu
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let shoot = |s: &murmel_engine::Session, piece: Option<u64>| {
            let mut o = Offscreen {
                renderer: MeshRenderer::new(&gpu.device),
                gpu: &gpu,
            };
            if let Some(p) = piece {
                o.renderer.piece = p;
            }
            o.shoot(s, &Shoot::new(320, 240)).unwrap().rgba
        };
        let differ = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(x, y)| x != y).count();
        let see_through = shoot(&s, None);
        assert_eq!(differ(&see_through, &shoot(&s, Some(4096))), 0);
        s.display.geometry.look = murmel_engine::MeshLook::Faces;
        s.redraw();
        let faces = shoot(&s, None);
        assert!(
            differ(&see_through, &faces) > 1000,
            "the slice shows through"
        );
        // An opaque geometry with a see-through slice in the outline: the
        // slice's pixels change.
        s.display.geometry.look = murmel_engine::MeshLook::Outline;
        s.redraw();
        let opaque_slice = shoot(&s, None);
        s.display.set_opacity(murmel_engine::Item::Slice(0), 0.3);
        s.redraw();
        assert!(!s.mesh.as_ref().unwrap().surface.alpha.is_empty());
        let clear_slice = shoot(&s, None);
        assert!(differ(&opaque_slice, &clear_slice) > 1000);
    }
}
