//! The ray-traced picture (docs/ray-tracing.md): what the live picture
//! draws, lit as light goes. This file puts the drawn surfaces into
//! shapes and a search tree (bvh.rs), runs trace.wgsl over the picture
//! block by block, one sample of each pixel after another, and brings the
//! sums to the screen's colours.
//!
//! The live picture is drawn first, so everything it sets up (colours,
//! cuts, materials, lights) is the traced picture's too. Each call to the
//! graphics card is kept short, so that the screen stays alive and Stop
//! is heard ([`Watch`]).

use bytemuck::{Pod, Zeroable};
use murmel_engine::Surface;
use wgpu::util::DeviceExt;

use crate::bvh::{self, Bounds, Node};
use crate::{RenderError, View, smooth};

/// How a picture is ray traced.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trace {
    /// The rays of each pixel: twice as many leave 0.7 of the noise.
    pub samples: u32,
    /// Draw everything white in white light, which must stay white: the
    /// check that no light is lost or made (tests).
    #[doc(hidden)]
    pub white: bool,
}

impl Trace {
    /// The rays a pixel may have.
    pub const SAMPLES: std::ops::RangeInclusive<u32> = 1..=4096;

    pub fn new(samples: u32) -> Trace {
        Trace {
            samples,
            white: false,
        }
    }
}

/// Told how much of a render is done (0 to 1); `false` stops it.
pub type Watch<'a> = &'a mut dyn FnMut(f32) -> bool;

/// The most surfaces a path goes through.
const DEEPEST_PATH: u32 = 200;
/// The widest block of pixels traced at once.
const BLOCK: u32 = 1024;
/// The bytes of a pixel's sums.
const SUM_BYTES: u64 = 64;
/// How long one call to the graphics card should take.
const CALL: std::time::Duration = std::time::Duration::from_millis(60);
/// The planes an SPH liquid's surface is cut by, as its own shader's.
const PLANES: usize = crate::particles::PLANES;
/// The side of the table of what facets return, and the facets looked at
/// for each of its entries.
const TABLE: usize = 32;
const TABLE_RAYS: usize = 1024;

/// A shape as the shader reads it (`Shape3`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Shape {
    a: [f32; 3],
    a_look: u32,
    b: [f32; 3],
    b_look: u32,
    c: [f32; 3],
    c_look: u32,
}

const SPHERE: u32 = u32::MAX;
const LINE: u32 = u32::MAX - 1;

/// How a corner looks (`CornerLook`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Look {
    normal: u32,
    color_rg: u32,
    color_b_selection: u32,
    flags: u32,
    cell: f32,
    node: f32,
    inside: u32,
    spare: u32,
}

// Look::flags; bits 1 and 2 are what cuts it (1 a geometry, 2 a result),
// 8 to 15 its transparency, 16 to 20 its material's slot, 24 and 25 how
// much it wins over what lies at the same place.
const VALUE: u32 = 1;
const UNCUT: u32 = 8;
const LIQUID: u32 = 16;
const SECTION: u32 = 32;
const PAINTED: u32 = 64;
const MESH: u32 = 128;
const GEOMETRY: u32 = 1 << 1;
const RESULT: u32 = 2 << 1;
const fn wins(k: u32) -> u32 {
    k << 24
}
const fn slot_bits(k: u32) -> u32 {
    (k & 31) << 16
}
const RIDER_SLOT: u32 = 16;
const PARTICLE_SLOT: u32 = 17;

// TraceRun's flags.
const RUN_WHITE: u32 = 1;
const RUN_FLOOR: u32 = 2;
const RUN_GROUND: u32 = 4;
const RUN_LINES: u32 = 8;
const RUN_PLAIN: u32 = 16;
const RUN_CUTS: u32 = 32;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Run {
    block: [u32; 4],
    part: [u32; 4],
    place: [u32; 4],
    gaps: [f32; 4],
    pixel: [f32; 4],
    planes: [[f32; 4]; PLANES],
    table: [[f32; 4]; TABLE * TABLE / 2],
}

/// A number of 16 bits (IEEE 754 half precision), rounded; nothing below
/// its normal range.
pub(crate) fn half(x: f32) -> u32 {
    let b = x.to_bits();
    let sign = (b >> 16) & 0x8000;
    let x = x.abs().min(65504.0);
    if x < 6.2e-5 {
        return sign;
    }
    let b = x.to_bits() + 0x1000;
    sign | (((b >> 13) - (112 << 10)) & 0x7fff)
}

/// A unit normal on an octahedron, 16 bits each way (Cigolle et al. 2014).
fn packed(n: [f32; 3]) -> u32 {
    let s = n[0].abs() + n[1].abs() + n[2].abs();
    if s <= 0.0 || !s.is_finite() {
        return 0;
    }
    let (mut x, mut y) = (n[0] / s, n[1] / s);
    if n[2] < 0.0 {
        let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
        (x, y) = ((1.0 - y.abs()) * sign(x), (1.0 - x.abs()) * sign(y));
    }
    let q = |v: f32| ((v.clamp(-1.0, 1.0) * 32767.0).round() as i32 as u32) & 0xffff;
    q(x) | (q(y) << 16)
}

fn colored(c: [f32; 3], selection: f32) -> (u32, u32) {
    (
        half(c[0]) | (half(c[1]) << 16),
        half(c[2]) | (half(selection) << 16),
    )
}

/// The shapes of a picture, before they are sorted.
#[derive(Default)]
struct Shapes {
    shapes: Vec<Shape>,
    looks: Vec<Look>,
    lines: bool,
}

impl Shapes {
    /// The triangles of a surface: the mesh's faces, then the extras'.
    fn surface(&mut self, s: &Surface, view: &View<'_>, layer: bool) {
        let slots = view.materials;
        let crease = view.look.smooth.then_some(view.look.crease_deg);
        let base = s.extras_at.vertices.min(s.positions.len());
        let split = s.extras_at.indices.min(s.indices.len());
        let first = self.looks.len() as u32;
        let mut normals = s.normals.clone();
        normals.resize(s.positions.len(), [0.0; 3]);
        if let Some(deg) = crease {
            for (v, i) in [
                (0..base, 0..split),
                (base..s.positions.len(), split..s.indices.len()),
            ] {
                let local: Vec<u32> = s.indices[i]
                    .iter()
                    .map(|&k| k.saturating_sub(v.start as u32))
                    .collect();
                let n = smooth::smooth_normals(
                    &s.positions[v.clone()],
                    &normals[v.clone()],
                    &local,
                    deg,
                );
                for (to, from) in normals[v].iter_mut().zip(n) {
                    *to = from;
                }
            }
        }
        // What each vertex of the extras belongs to, by the faces that
        // use it.
        let mut class = vec![RESULT | wins(2); s.positions.len() - base];
        let mut mark = |r: &std::ops::Range<u32>, set: &dyn Fn(u32) -> u32| {
            let r = (r.start as usize).min(s.indices.len())..(r.end as usize).min(s.indices.len());
            for &i in &s.indices[r] {
                if let Some(c) = (i as usize)
                    .checked_sub(base)
                    .and_then(|k| class.get_mut(k))
                {
                    *c = set(*c);
                }
            }
        };
        for (item, r) in &s.item_faces {
            if let murmel_engine::Item::Geometry(k) = item {
                let kind = if s.scenery.contains(k) { 0 } else { GEOMETRY };
                mark(r, &|_| kind | wins(1));
            }
        }
        for (r, k) in &slots.ranges {
            mark(r, &|c| c | slot_bits(u32::from(*k)));
        }
        let mesh =
            GEOMETRY | MESH | slot_bits(u32::from(slots.mesh)) | if layer { UNCUT } else { 0 };
        let looks = murmel_mesh::par::collect(s.positions.len(), 1 << 14, |r| {
            r.map(|i| {
                let v = s.values.get(i).copied().unwrap_or([0.0; 4]);
                let (color_rg, color_b_selection) =
                    colored(s.colors.get(i).copied().unwrap_or([0.0; 3]), v[2]);
                let (flags, inside) = match i.checked_sub(base) {
                    None => (mesh, s.inside.get(i)),
                    Some(k) => {
                        let a = s.alpha.get(k).copied().unwrap_or(1.0f32).clamp(0.0, 1.0);
                        let clear = ((1.0 - a) * 255.0).round() as u32;
                        (class[k] | (clear << 8), s.extras_inside.get(k))
                    }
                };
                let inside = inside.copied().unwrap_or(murmel_engine::sides::NONE);
                Look {
                    normal: packed(normals[i]),
                    color_rg,
                    color_b_selection,
                    flags: flags | if v[3] > 0.5 { VALUE } else { 0 },
                    cell: v[0],
                    node: v[1],
                    inside: u32::from_le_bytes(inside),
                    spare: 0,
                }
            })
            .collect()
        });
        self.looks.extend(looks);
        let triangles = if view.faces { s.indices.len() / 3 } else { 0 };
        let n = s.positions.len() as u32;
        // The spray's parcels, 20 facets each in the window, are whole
        // spheres here.
        let parcels = match s
            .item_faces
            .iter()
            .find(|(i, _)| *i == murmel_engine::Item::Parcels)
        {
            Some((_, r)) if view.faces => r.start as usize / 3..r.end as usize / 3,
            _ => 0..0,
        };
        for t in parcels.clone().step_by(murmel_engine::parcel::FACETS) {
            let Some((centre, radius, look)) = murmel_engine::parcel::sphere(s, t) else {
                continue;
            };
            self.shapes.push(Shape {
                a: centre,
                a_look: SPHERE,
                b: [radius, 0.0, 0.0],
                b_look: first + look,
                c: [0.0; 3],
                c_look: 0,
            });
        }
        self.shapes
            .extend(murmel_mesh::par::collect(triangles, 1 << 14, |r| {
                r.filter(|t| !parcels.contains(t))
                    .filter_map(|t| {
                        let i = &s.indices[3 * t..3 * t + 3];
                        if i.iter().any(|&k| k >= n) {
                            return None;
                        }
                        let p = |k: usize| s.positions[i[k] as usize];
                        Some(Shape {
                            a: p(0),
                            a_look: first + i[0],
                            b: p(1),
                            b_look: first + i[1],
                            c: p(2),
                            c_look: first + i[2],
                        })
                    })
                    .collect()
            }));
        let edges = s.extras_at.edges.min(s.edge_positions.len());
        let thin = 0.5 * view.line_width.max(1.0);
        let thick = 0.5 * crate::THICK_PX * view.line_width.max(1.0);
        let geometry_edge =
            |k: u32| (k as usize) < edges || s.geometry_edges.iter().any(|r| r.contains(&k));
        if view.edges {
            let kind = |k: usize| {
                if geometry_edge(k as u32) {
                    GEOMETRY
                } else {
                    RESULT
                }
            };
            self.lines(&s.edge_positions, &s.edge_colors, thin, &kind);
        }
        if !layer {
            self.lines(&s.stream_positions, &s.stream_colors, thin, &|_| RESULT);
            self.lines(&s.thick_positions, &s.thick_colors, thick, &|_| RESULT);
        }
    }

    /// Line pairs, `half` their half width in pixels.
    fn lines(
        &mut self,
        points: &[[f32; 3]],
        colors: &[[f32; 3]],
        half: f32,
        kind: &dyn Fn(usize) -> u32,
    ) {
        let mut last: Option<(Look, u32)> = None;
        for (k, p) in points.as_chunks::<2>().0.iter().enumerate() {
            self.lines = true;
            let (rg, b) = colored(colors.get(2 * k).copied().unwrap_or([0.0; 3]), 0.0);
            let flags = kind(2 * k) | PAINTED;
            // neighbours share a colour, which is kept once
            let same = |l: &Look| l.color_rg == rg && l.color_b_selection == b && l.flags == flags;
            let at = match last {
                Some((l, at)) if same(&l) => at,
                _ => {
                    let l = Look {
                        color_rg: rg,
                        color_b_selection: b,
                        flags,
                        ..Look::default()
                    };
                    let at = self.looks.len() as u32;
                    self.looks.push(l);
                    last = Some((l, at));
                    at
                }
            };
            self.shapes.push(Shape {
                a: p[0],
                a_look: LINE,
                b: p[1],
                b_look: at,
                c: [half, 0.0, 0.0],
                c_look: 0,
            });
        }
    }

    /// The object in front of a ride.
    fn rider(
        &mut self,
        d: &murmel_engine::rider::RiderDraw,
        origin: [f64; 3],
        crease: Option<f32>,
    ) {
        let m = glam::Mat4::from_cols_array_2d(&crate::rider::placed(Some(d), origin));
        let p = &d.model.positions;
        let smoothed = crease.map(|deg| {
            let all: Vec<u32> = (0..p.len() as u32).collect();
            smooth::smooth_normals(p, &d.model.normals, &all, deg)
        });
        let normals = smoothed.as_ref().unwrap_or(&d.model.normals);
        let c = d.material.color.map_or([0.8; 3], |c| c.linear());
        let (color_rg, color_b_selection) = colored(c, 0.0);
        let first = self.looks.len() as u32;
        self.looks.extend(normals.iter().map(|n| Look {
            normal: packed(m.transform_vector3((*n).into()).normalize_or_zero().into()),
            color_rg,
            color_b_selection,
            flags: UNCUT | slot_bits(RIDER_SLOT) | wins(1),
            ..Look::default()
        }));
        let at = |k: usize| -> [f32; 3] { m.transform_point3(p[k].into()).into() };
        self.shapes.extend((0..p.len() / 3).map(|t| {
            let i = first + 3 * t as u32;
            Shape {
                a: at(3 * t),
                a_look: i,
                b: at(3 * t + 1),
                b_look: i + 1,
                c: at(3 * t + 2),
                c_look: i + 2,
            }
        }));
    }

    /// The SPH particles as spheres, and their liquid's surface.
    fn particles(&mut self, d: &murmel_engine::particles::ParticleDraw, physical: bool) {
        const NO_VALUE: f32 = 3.0e38;
        let lut = d.paint.and_then(|(map, reverse, range)| {
            murmel_engine::colormap::get(map).map(|m| (m.lut(reverse), range))
        });
        let color = |v: f32| -> [f32; 3] {
            let Some((lut, [lo, hi])) = &lut else {
                return d.solid;
            };
            if v >= NO_VALUE {
                return d.none;
            }
            let last = lut.len() - 1;
            let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0) * last as f32;
            let i = (t as usize).min(last);
            let (a, b) = (lut[i], lut[(i + 1).min(last)]);
            let f = t.fract();
            std::array::from_fn(|k| {
                let c = |x: u8| murmel_engine::theme::Rgb([x; 3]).linear()[0];
                c(a[k]) + (c(b[k]) - c(a[k])) * f
            })
        };
        let moved = |p: &[f32; 4]| -> [f32; 3] { std::array::from_fn(|k| p[k] + d.shift[k]) };
        let painted = if lut.is_some() || !physical {
            PAINTED
        } else {
            0
        };
        let flags = RESULT | LIQUID | slot_bits(PARTICLE_SLOT) | wins(2);
        let mut last: Option<(u32, u32)> = None;
        for q in &d.instances.items {
            let p = moved(q);
            let cut = |h: &[f32; 4]| h[0] * p[0] + h[1] * p[1] + h[2] * p[2] + h[3] > 0.0;
            if d.planes.iter().any(cut) {
                continue;
            }
            let value = if lut.is_some() { q[3].to_bits() } else { 0 };
            let at = match last {
                Some((v, at)) if v == value => at,
                _ => {
                    let (color_rg, color_b_selection) = colored(color(q[3]), 0.0);
                    self.looks.push(Look {
                        color_rg,
                        color_b_selection,
                        flags: flags | UNCUT | SECTION | painted,
                        ..Look::default()
                    });
                    self.looks.len() as u32 - 1
                }
            };
            last = Some((value, at));
            self.shapes.push(Shape {
                a: p,
                a_look: SPHERE,
                b: [d.radius, 0.0, 0.0],
                b_look: at,
                c: [0.0; 3],
                c_look: 0,
            });
        }
        for (sheet, cut) in [(&d.surface, false), (&d.section, true)] {
            let Some(s) = sheet else { continue };
            let first = self.looks.len() as u32;
            self.looks
                .extend(s.vertices.iter().zip(&s.normals).map(|(v, n)| {
                    let thin = d.thin.filter(|_| n[3] < -0.5);
                    let (color_rg, color_b_selection) =
                        colored(thin.unwrap_or_else(|| color(v[3])), 0.0);
                    let own = cut || thin.is_some();
                    Look {
                        normal: packed([n[0], n[1], n[2]]),
                        color_rg,
                        color_b_selection,
                        flags: flags
                            | if own { PAINTED } else { painted }
                            | if cut { SECTION } else { 0 },
                        ..Look::default()
                    }
                }));
            self.shapes.extend(s.triangles.iter().map(|t| {
                let p = |k: usize| moved(&s.vertices[t[k] as usize]);
                Shape {
                    a: p(0),
                    a_look: first + t[0],
                    b: p(1),
                    b_look: first + t[1],
                    c: p(2),
                    c_look: first + t[2],
                }
            }));
        }
    }

    /// The box of a shape; a line's is wide enough where the eye is
    /// `px(point)` from a pixel's width.
    fn bounds(s: &Shape, px: &dyn Fn([f32; 3]) -> f32) -> Bounds {
        let ball = |p: [f32; 3], r: f32| [p.map(|x| x - r), p.map(|x| x + r)];
        match s.a_look {
            SPHERE => ball(s.a, s.b[0]),
            LINE => {
                let r = 1.1 * s.c[0] * px(s.a).max(px(s.b));
                let (a, b) = (ball(s.a, r), ball(s.b, r));
                [
                    std::array::from_fn(|k| a[0][k].min(b[0][k])),
                    std::array::from_fn(|k| a[1][k].max(b[1][k])),
                ]
            }
            _ => [
                std::array::from_fn(|k| s.a[k].min(s.b[k]).min(s.c[k])),
                std::array::from_fn(|k| s.a[k].max(s.b[k]).max(s.c[k])),
            ],
        }
    }
}

/// The light white facets of each roughness return to each cosine, as
/// scale and bias of the reflectance at normal incidence (the split of
/// Karis 2013), by the normals of Walter et al. 2007 taken evenly.
fn table() -> &'static [[f32; 4]; TABLE * TABLE / 2] {
    static ONCE: std::sync::OnceLock<Box<[[f32; 4]; TABLE * TABLE / 2]>> =
        std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        let side = (TABLE_RAYS as f64).sqrt() as usize;
        let rows = murmel_mesh::par::collect(TABLE * TABLE, TABLE, |r| {
            r.map(|k| {
                let nv = ((k % TABLE) as f64 / (TABLE - 1) as f64)
                    .powi(2)
                    .clamp(1e-3, 1.0);
                let a = ((k / TABLE) as f64 / (TABLE - 1) as f64).powi(2).max(2e-3);
                let a2 = a * a;
                let v = [(1.0 - nv * nv).sqrt(), 0.0, nv];
                let (mut scale, mut bias) = (0.0, 0.0);
                for i in 0..side {
                    for j in 0..2 * side {
                        let u = (i as f64 + 0.5) / side as f64;
                        let w = std::f64::consts::PI * (j as f64 + 0.5) / side as f64;
                        let c2 = (1.0 - u) / (1.0 + (a2 - 1.0) * u);
                        let (c, s) = (c2.sqrt(), (1.0 - c2).sqrt());
                        let h = [s * w.cos(), s * w.sin(), c];
                        let vh = v[0] * h[0] + v[2] * h[2];
                        let nl = 2.0 * vh * c - nv;
                        if vh <= 0.0 || nl <= 0.0 {
                            continue;
                        }
                        let of = |x: f64| (a2 + (1.0 - a2) * x * x).sqrt();
                        let g = 2.0 * nl * nv / (nl * of(nv) + nv * of(nl));
                        let got = g * vh / (nv * c);
                        let f = (1.0 - vh).powi(5);
                        scale += (1.0 - f) * got;
                        bias += f * got;
                    }
                }
                let n = (2 * side * side) as f64;
                [(scale / n) as f32, (bias / n) as f32]
            })
            .collect()
        });
        let mut out = Box::new([[0.0; 4]; TABLE * TABLE / 2]);
        for (to, two) in out.iter_mut().zip(rows.as_chunks::<2>().0) {
            *to = [two[0][0], two[0][1], two[1][0], two[1][1]];
        }
        out
    })
}

// The shader's stack holds one child of each level.
const _: () = assert!(bvh::DEEPEST < 56);

/// What stays on the graphics card between the parts of one picture.
pub(crate) struct Tracer {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    run: wgpu::Buffer,
    scene: Option<Scene>,
    /// The texels of a sky of your own with what rays are sent to them
    /// by ([`murmel_engine::sky::Sky::cells`]), and which sky it is.
    sky: (u64, wgpu::TextureView),
}

struct Scene {
    key: u64,
    nodes: wgpu::Buffer,
    shapes: wgpu::Buffer,
    looks: wgpu::Buffer,
    lines: bool,
}

/// What [`Tracer::trace`] is told besides the view.
pub(crate) struct Setting {
    pub origin: [f64; 3],
    /// The size of what is shown.
    pub radius: f32,
    /// A pixel's size in the model at a distance of 1, or anywhere in a
    /// parallel projection.
    pub pixel: f32,
    pub eye: Option<[f32; 3]>,
    pub floor: bool,
    pub ground: bool,
    pub exposure: f32,
}

impl Tracer {
    pub fn new(device: &wgpu::Device, globals: &wgpu::BindGroupLayout) -> Tracer {
        let buffer = |binding, ty, size: Option<u64>| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: size.and_then(std::num::NonZeroU64::new),
            },
            count: None,
        };
        let read = wgpu::BufferBindingType::Storage { read_only: true };
        let mut entries = crate::gas::layout_entries(6, wgpu::ShaderStages::COMPUTE).to_vec();
        entries.extend([
            buffer(
                0,
                wgpu::BufferBindingType::Uniform,
                Some(size_of::<Run>() as u64),
            ),
            buffer(1, read, None),
            buffer(2, read, None),
            buffer(3, read, None),
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            buffer(
                4,
                wgpu::BufferBindingType::Storage { read_only: false },
                None,
            ),
        ]);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("murmel-trace"),
            entries: &entries,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("murmel-trace"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "{}\n{}\n{}",
                    crate::shader_source(),
                    include_str!("gas.wgsl"),
                    include_str!("trace.wgsl")
                )
                .into(),
            ),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("murmel-trace"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("murmel-trace"),
                    bind_group_layouts: &[Some(globals), Some(&layout)],
                    immediate_size: 0,
                }),
            ),
            module: &module,
            entry_point: Some("trace_pixels"),
            compilation_options: Default::default(),
            cache: None,
        });
        let run = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("murmel-trace-run"),
            size: size_of::<Run>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Tracer {
            pipeline,
            layout,
            run,
            scene: None,
            sky: (0, crate::sky::cells(device, None)),
        }
    }

    /// The shapes of `view` on the graphics card, kept while `key` stays.
    fn scene(
        &mut self,
        device: &wgpu::Device,
        view: &View<'_>,
        set: &Setting,
        key: u64,
    ) -> Result<(), RenderError> {
        if self.scene.as_ref().is_some_and(|s| s.key == key) {
            return Ok(());
        }
        self.scene = None;
        let mut all = Shapes::default();
        if let Some(s) = view.surface {
            all.surface(s, view, false);
        }
        if let Some((s, _)) = view.layer {
            all.surface(s, view, true);
        }
        let crease = view.look.smooth.then_some(view.look.crease_deg);
        if let Some(d) = view.rider {
            all.rider(d, set.origin, crease);
        }
        if let Some(d) = view.particles {
            all.particles(d, true);
        }
        let most = u64::from(u32::MAX)
            .min(device.limits().max_storage_buffer_binding_size)
            .min(device.limits().max_buffer_size);
        // Two nodes a shape at most, so the largest of the three.
        let bytes = (all.shapes.len() * 64).max(all.looks.len() * size_of::<Look>()) as u64;
        if bytes > most {
            return Err(RenderError::new(
                "RENDER007",
                format!(
                    "{} faces, lines and particles are more than this graphics card can trace; \
                     hide the edges or parts of the model",
                    all.shapes.len()
                ),
            ));
        }
        let px = |p: [f32; 3]| match set.eye {
            Some(e) => set.pixel * glam::Vec3::from(p).distance(e.into()),
            None => set.pixel,
        };
        let broken = |b: &Bounds| !b.iter().flatten().all(|x| x.is_finite());
        all.shapes.retain(|s| !broken(&Shapes::bounds(s, &px)));
        let shapes = &all.shapes;
        let boxes = murmel_mesh::par::collect(shapes.len(), 1 << 14, |r| {
            let px = |p: [f32; 3]| match set.eye {
                Some(e) => set.pixel * glam::Vec3::from(p).distance(e.into()),
                None => set.pixel,
            };
            shapes[r].iter().map(|s| Shapes::bounds(s, &px)).collect()
        });
        let (mut nodes, order) = bvh::build(&boxes);
        drop(boxes);
        if shapes.is_empty() {
            // a box no ray meets
            nodes[0].lo = [f32::MAX; 3];
            nodes[0].hi = [f32::MIN; 3];
            nodes[0].count = 1;
        }
        let mut sorted: Vec<Shape> = order.iter().map(|&i| shapes[i as usize]).collect();
        if sorted.is_empty() {
            sorted.push(Shape::zeroed());
        }
        if all.looks.is_empty() {
            all.looks.push(Look::default());
        }
        let buffer = |label, bytes: &[u8]| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage: wgpu::BufferUsages::STORAGE,
            })
        };
        self.scene = Some(Scene {
            key,
            nodes: buffer(
                "murmel-trace-nodes",
                bytemuck::cast_slice::<Node, u8>(&nodes),
            ),
            shapes: buffer("murmel-trace-shapes", bytemuck::cast_slice(&sorted)),
            looks: buffer("murmel-trace-looks", bytemuck::cast_slice(&all.looks)),
            lines: all.lines,
        });
        Ok(())
    }

    /// Trace `view` with the globals of the live picture in `globals`:
    /// the picture's pixels (sRGB, the colour of a see-through one not
    /// multiplied by its cover).
    #[allow(clippy::too_many_arguments)]
    pub fn trace(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (globals, gas): (&wgpu::BindGroup, &crate::gas::GasGpu),
        view: &View<'_>,
        set: &Setting,
        trace: &Trace,
        watch: Watch<'_>,
    ) -> Result<Vec<u8>, RenderError> {
        let key = scene_key(view, set);
        if !watch(0.0) {
            return Err(stopped());
        }
        self.scene(device, view, set, key)?;
        if let Some(k) = view.sky.filter(|k| k.id != self.sky.0) {
            self.sky = (k.id, crate::sky::cells(device, Some((queue, k))));
        }
        let Some(scene) = &self.scene else {
            return Err(stopped());
        };
        let [w, h] = [view.size[0].max(1), view.size[1].max(1)];
        let most = device
            .limits()
            .max_storage_buffer_binding_size
            .min(device.limits().max_buffer_size);
        let side = BLOCK.min(((most / SUM_BYTES) as f64).sqrt() as u32).max(8);
        let table_ = table();
        let veiled = |m: &murmel_engine::look::Material| m.bends().is_some() || m.opacity < 1.0;
        let plain = view.geometry_alpha >= 1.0
            && view
                .surface
                .is_none_or(|s| s.alpha.iter().all(|a| *a >= 1.0))
            && !view.materials.table.iter().any(veiled)
            && !view.rider.is_some_and(|d| veiled(&d.material))
            && !view.particles.is_some_and(|d| veiled(&d.material));
        let cuts = !view.cutouts.is_empty()
            || !view.clip_planes.is_empty()
            || view.particles.is_some_and(|d| !d.planes.is_empty());
        let flag = |on: bool, f: u32| if on { f } else { 0 };
        let flags = flag(trace.white, RUN_WHITE)
            | flag(set.floor, RUN_FLOOR)
            | flag(set.ground, RUN_GROUND)
            | flag(scene.lines && !trace.white, RUN_LINES)
            | flag(plain, RUN_PLAIN)
            | flag(cuts, RUN_CUTS);
        let origin = view.tile.map_or([0, 0], |t| t.origin);
        let mut run = Run {
            block: [0; 4],
            part: [0; 4],
            place: [origin[0], origin[1], DEEPEST_PATH, flags],
            gaps: [
                2e-6 * set.radius,
                4e-6 * set.radius,
                2e-3 * set.radius,
                view.particles
                    .map_or(0.0, |d| 2.0 * d.radius)
                    .max(2e-3 * set.radius),
            ],
            pixel: [
                set.pixel,
                view.particles.map_or(0, |d| d.planes.len().min(PLANES)) as f32,
                view.particles
                    .and_then(|d| d.section_plane)
                    .map_or(0.0, |k| (k + 1) as f32),
                0.0,
            ],
            planes: std::array::from_fn(|k| {
                view.particles
                    .and_then(|d| d.planes.get(k).copied())
                    .unwrap_or([0.0; 4])
            }),
            table: *table_,
        };
        let samples = trace.samples.max(1);
        let all = u64::from(w) * u64::from(h) * u64::from(samples);
        let mut done = 0u64;
        let mut rows = 8u32;
        let mut out = vec![0u8; 4 * w as usize * h as usize];
        for y0 in (0..h).step_by(side as usize) {
            for x0 in (0..w).step_by(side as usize) {
                let (bw, bh) = (side.min(w - x0), side.min(h - y0));
                let bytes = SUM_BYTES * u64::from(bw) * u64::from(bh);
                let sums = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("murmel-trace-sums"),
                    size: bytes,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                });
                let mut entries: Vec<_> = [
                    (0, &self.run),
                    (1, &scene.nodes),
                    (2, &scene.shapes),
                    (3, &scene.looks),
                    (4, &sums),
                ]
                .into_iter()
                .map(|(binding, b)| wgpu::BindGroupEntry {
                    binding,
                    resource: b.as_entire_binding(),
                })
                .collect();
                entries.push(wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&self.sky.1),
                });
                entries.extend(gas.entries(6));
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("murmel-trace"),
                    layout: &self.layout,
                    entries: &entries,
                });
                run.block = [x0, y0, bw, bh];
                for sample in 0..samples {
                    let mut y = 0;
                    while y < bh {
                        let n = rows.min(bh - y);
                        run.part = [y, n, sample, samples];
                        queue.write_buffer(&self.run, 0, bytemuck::bytes_of(&run));
                        let start = std::time::Instant::now();
                        let mut encoder = device.create_command_encoder(&Default::default());
                        let mut pass = encoder.begin_compute_pass(&Default::default());
                        pass.set_pipeline(&self.pipeline);
                        pass.set_bind_group(0, globals, &[]);
                        pass.set_bind_group(1, &group, &[]);
                        pass.dispatch_workgroups(bw.div_ceil(8), n.div_ceil(8), 1);
                        drop(pass);
                        queue.submit([encoder.finish()]);
                        device
                            .poll(wgpu::PollType::wait_indefinitely())
                            .map_err(|e| RenderError::new("RENDER002", format!("poll: {e}")))?;
                        let took = start.elapsed();
                        if n == rows && took < CALL / 2 {
                            rows = (rows * 2).min(BLOCK);
                        } else if took > CALL * 2 {
                            rows = (rows / 2).max(8);
                        }
                        y += n;
                        done += u64::from(n) * u64::from(bw);
                        if !watch((done as f64 / all as f64) as f32) {
                            return Err(stopped());
                        }
                    }
                }
                let sums = read(device, queue, &sums, bytes)?;
                let how = Bring {
                    gain: set.exposure.exp2(),
                    white: trace.white,
                    film: view.gas.is_some_and(|d| d.grid.emits > 0.0),
                    transparent: view.transparent,
                };
                for (y, row) in sums.chunks(4 * bw as usize).enumerate() {
                    for (x, s) in row.as_chunks::<4>().0.iter().enumerate() {
                        let at = 4 * ((y0 as usize + y) * w as usize + x0 as usize + x);
                        out[at..at + 4].copy_from_slice(&screen(s, how));
                    }
                }
            }
        }
        Ok(out)
    }
}

fn stopped() -> RenderError {
    RenderError::new("RENDER008", "stopped")
}

/// What the shapes of `view` are made from.
fn scene_key(view: &View<'_>, set: &Setting) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (view.revision, view.materials.key(), view.faces, view.edges).hash(&mut h);
    (view.layer.map(|l| l.1), view.look.smooth).hash(&mut h);
    [view.look.crease_deg, view.line_width, set.pixel]
        .map(f32::to_bits)
        .hash(&mut h);
    set.eye.map(|e| e.map(f32::to_bits)).hash(&mut h);
    format!("{:?}", view.rider.map(|r| r.key())).hash(&mut h);
    if let Some(d) = view.particles {
        (d.instances.id, d.surface.as_ref().map(|s| s.id)).hash(&mut h);
        (d.section.as_ref().map(|s| s.id), d.section_plane).hash(&mut h);
        format!(
            "{:?}",
            (
                d.paint, d.solid, d.none, d.thin, &d.planes, d.shift, d.radius
            )
        )
        .hash(&mut h);
    }
    h.finish()
}

/// Read a buffer of vectors back.
fn read(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    from: &wgpu::Buffer,
    bytes: u64,
) -> Result<Vec<[f32; 4]>, RenderError> {
    let failed = |e: &dyn std::fmt::Display| RenderError::new("RENDER002", format!("map: {e}"));
    let to = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("murmel-trace-readback"),
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(from, 0, &to, 0, bytes);
    queue.submit([encoder.finish()]);
    let slice = to.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| failed(&e))?;
    rx.recv().map_err(|e| failed(&e))?.map_err(|e| failed(&e))?;
    let data = slice.get_mapped_range().map_err(|e| failed(&e))?;
    Ok(bytemuck::cast_slice::<u8, [f32; 4]>(&data).to_vec())
}

/// Khronos's PBR Neutral tone mapping (2024), as look.wgsl's
/// `tone_neutral`.
fn tone(c: [f32; 3]) -> [f32; 3] {
    let start = 0.8 - 0.04;
    let low = c[0].min(c[1]).min(c[2]);
    let offset = if low < 0.08 {
        low - 6.25 * low * low
    } else {
        0.04
    };
    let c = c.map(|x| x - offset);
    let peak = c[0].max(c[1]).max(c[2]);
    if peak < start {
        return c;
    }
    let d = 1.0 - start;
    let new = 1.0 - d * d / (peak + d - start);
    let g = 1.0 - 1.0 / (0.15 * (peak - new) + 1.0);
    c.map(|x| {
        let x = x * new / peak;
        x + (new - x) * g
    })
}

/// The tone mapping of a picture with a gas that gives light, as
/// look.wgsl's `tone_film`.
fn tone_film(c: [f32; 3]) -> [f32; 3] {
    let start = 0.6;
    let low = c[0].min(c[1]).min(c[2]);
    let offset = if low < 0.08 {
        low - 6.25 * low * low
    } else {
        0.04
    };
    c.map(|x| {
        let x = x - offset;
        let over = (x - start).max(0.0) / (1.0 - start);
        x.min(start) + (1.0 - start) * (1.0 - (-over).exp())
    })
}

/// How a traced picture's light is brought to the screen.
#[derive(Clone, Copy)]
struct Bring {
    gain: f32,
    white: bool,
    /// A gas in it gives light ([`tone_film`]).
    film: bool,
    transparent: bool,
}

/// A pixel of the screen from its sums (trace.wgsl).
fn screen(s: &[[f32; 4]; 4], how: Bring) -> [u8; 4] {
    let Bring {
        gain,
        white,
        film,
        transparent,
    } = how;
    let tone: fn([f32; 3]) -> [f32; 3] = if film { tone_film } else { tone };
    let n = s[3][3].max(1.0);
    let light: [f32; 3] = std::array::from_fn(|k| s[0][k] / n);
    let lit = if white {
        // an eighth as bright, so that light made shows as well
        light.map(|x| 0.125 * x)
    } else {
        // the light of the samples that are lit, brought to the screen
        // together
        let part = (s[1][3] / n).clamp(1e-4, 1.0);
        tone(light.map(|x| x * gain / part)).map(|x| x * part)
    };
    // how much of the ground's light is left
    let left = if s[3][0] > 0.0 {
        (s[2][3] / s[3][0]).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut c: [f32; 3] = std::array::from_fn(|k| lit[k] + (s[1][k] + s[2][k] * left) / n);
    let mut cover = 1.0;
    if transparent {
        cover = ((s[3][1] + s[3][2] * (1.0 - left)) / n).clamp(0.0, 1.0);
        c = c.map(|x| if cover > 1e-4 { x / cover } else { 0.0 });
    }
    let srgb = |l: f32| {
        let l = l.clamp(0.0, 1.0);
        let v = if l <= 0.003_130_8 {
            12.92 * l
        } else {
            1.055 * l.powf(1.0 / 2.4) - 0.055
        };
        (v * 255.0).round() as u8
    };
    [
        srgb(c[0]),
        srgb(c[1]),
        srgb(c[2]),
        (cover * 255.0).round() as u8,
    ]
}
