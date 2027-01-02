//! SPH particles on the GPU (`particles.wgsl`,
//! [`murmel_engine::particles`]): one instance a particle, sixteen bytes
//! each, uploaded when the particles drawn change; their size, colours,
//! slab and clip planes are uniforms.

use bytemuck::{Pod, Zeroable};
use murmel_engine::particles::{ParticleDraw, Sheet};
use wgpu::util::DeviceExt;

use crate::{DEPTH, FORMAT, SAMPLES, refract};

/// Planes the shader takes: the clip planes a session may have, and the
/// two of the slab and the section's.
pub(crate) const PLANES: usize = crate::MAX_PREVIEW_PLANES + 3;
/// Particles in one buffer: 128 MB, under wgpu's default limit of 256.
const PIECE: usize = 8 << 20;
/// Below this radius in pixels a sphere's own depth cannot be told from
/// a disc's.
const SMALL_PX: f32 = 2.5;

/// A vertex or instance of four numbers, in place 0 or 1.
const ATTRS: [[wgpu::VertexAttribute; 1]; 2] = [
    wgpu::vertex_attr_array![0 => Float32x4],
    wgpu::vertex_attr_array![1 => Float32x4],
];

/// `ParticleView` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    shift: [f32; 4],
    range: [f32; 4],
    solid: [f32; 4],
    none: [f32; 4],
    thin: [f32; 4],
    planes: [[f32; 4]; PLANES],
}

pub(crate) struct ParticlesGpu {
    /// Spheres with their own depth, and the flat ones of a few pixels.
    pipelines: [wgpu::RenderPipeline; 2],
    /// The liquid's surface and its section.
    sheet: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    lut: wgpu::Texture,
    lut_key: Option<(&'static str, bool)>,
    bind_group: wgpu::BindGroup,
    /// The instances uploaded and their id.
    pieces: Vec<(wgpu::Buffer, u32)>,
    id: Option<u64>,
    small: bool,
    sheets: [Option<SheetGpu>; 2],
    /// The surface of a clear liquid ([`crate::refract`]), made when
    /// there is one; the shader and the layout for it.
    clear: Option<refract::Faces>,
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
}

/// A sheet uploaded: its id, vertices, normals, corners and their number.
struct SheetGpu {
    id: u64,
    vertices: wgpu::Buffer,
    normals: wgpu::Buffer,
    corners: wgpu::Buffer,
    count: u32,
}

impl SheetGpu {
    fn new(device: &wgpu::Device, s: &Sheet) -> Self {
        let buffer = |contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("murmel-liquid"),
                contents,
                usage,
            })
        };
        Self {
            id: s.id,
            vertices: buffer(
                bytemuck::cast_slice(&s.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            normals: buffer(bytemuck::cast_slice(&s.normals), wgpu::BufferUsages::VERTEX),
            corners: buffer(
                bytemuck::cast_slice(&s.triangles),
                wgpu::BufferUsages::INDEX,
            ),
            count: 3 * s.triangles.len() as u32,
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.normals.slice(..));
        pass.set_index_buffer(self.corners.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.count, 0, 0..1);
    }
}

impl ParticlesGpu {
    pub(crate) fn new(device: &wgpu::Device, globals: &wgpu::BindGroupLayout) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("murmel-particles"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("murmel-particles-view"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lut = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("murmel-particles-colours"),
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
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("murmel-particles"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &lut.create_view(&Default::default()),
                    ),
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("murmel-particles"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "{}\n{}",
                    crate::shader_source(),
                    include_str!("particles.wgsl")
                )
                .into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("murmel-particles"),
            bind_group_layouts: &[Some(globals), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |vertex: &str, fragment: &str, buffers: &[_]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("murmel-particles"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: Default::default(),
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
                    entry_point: Some(fragment),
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
        let numbers = |k: usize, step_mode| {
            Some(wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode,
                attributes: &ATTRS[k],
            })
        };
        let instance = [numbers(0, wgpu::VertexStepMode::Instance)];
        let pipelines = ["fs_particle", "fs_particle_small"]
            .map(|fragment| pipeline("vs_particle", fragment, &instance));
        let corner = [0, 1].map(|k| numbers(k, wgpu::VertexStepMode::Vertex));
        let sheet = pipeline("vs_sheet", "fs_sheet", &corner);
        ParticlesGpu {
            pipelines,
            sheet,
            uniform,
            lut,
            lut_key: None,
            bind_group,
            pieces: Vec::new(),
            id: None,
            small: false,
            sheets: [None, None],
            clear: None,
            shader,
            layout,
        }
    }

    /// Make the pipelines of a clear liquid, unless made.
    pub(crate) fn prepare_clear(
        &mut self,
        device: &wgpu::Device,
        globals: &wgpu::BindGroupLayout,
        layouts: &refract::Layouts,
    ) {
        if self.clear.is_some() {
            return;
        }
        let corner = [0, 1].map(|k| {
            Some(wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &ATTRS[k],
            })
        });
        let entries = refract::Entries {
            module: &self.shader,
            points: [
                "vs_sheet",
                "fs_sheet_layer",
                "fs_sheet_clear_depth",
                "fs_sheet_clear",
            ],
            buffers: &corner,
            own: Some(&self.layout),
        };
        self.clear = Some(layouts.faces(device, globals, &entries, Default::default()));
    }

    /// Draw the clear liquid's surface for a step of its light; groups 0
    /// and the step's own must be bound.
    pub(crate) fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>, step: refract::Step) {
        let Some(pipeline) = self.clear.as_ref().and_then(|c| c.pipeline(step)) else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &self.bind_group, &[]);
        if let Some(s) = &self.sheets[0] {
            s.draw(pass);
        }
    }

    /// Upload what `d` draws; without `d` nothing is drawn and the
    /// instances are let go. `px` is the radius in pixels of the largest
    /// one on the picture.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        d: Option<&ParticleDraw>,
        px: f32,
    ) {
        let Some(d) = d else {
            self.pieces.clear();
            self.id = None;
            self.sheets = [None, None];
            return;
        };
        self.small = px < SMALL_PX;
        if self.id != Some(d.instances.id) {
            // The old ones first: two steps of ten million need not fit.
            self.pieces.clear();
            self.pieces.extend(d.instances.items.chunks(PIECE).map(|c| {
                let b = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("murmel-particles"),
                    contents: bytemuck::cast_slice(c),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                (b, c.len() as u32)
            }));
            self.id = Some(d.instances.id);
        }
        for (gpu, sheet) in self.sheets.iter_mut().zip([&d.surface, &d.section]) {
            if gpu.as_ref().map(|g| g.id) != sheet.as_ref().map(|s| s.id) {
                *gpu = None;
                *gpu = sheet.as_ref().map(|s| SheetGpu::new(device, s));
            }
        }
        if let Some((map, reverse, _)) = d.paint
            && self.lut_key != Some((map, reverse))
            && let Some(m) = murmel_engine::colormap::get(map)
        {
            let texels = m.lut(reverse);
            let width = texels.len() as u32;
            queue.write_texture(
                self.lut.as_image_copy(),
                bytemuck::cast_slice(&texels),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * width),
                    rows_per_image: None,
                },
                self.lut.size(),
            );
            self.lut_key = Some((map, reverse));
        }
        let [lo, hi] = d.paint.map_or([0.0, 1.0], |p| p.2);
        let mut planes = [[0.0; 4]; PLANES];
        for (to, from) in planes.iter_mut().zip(&d.planes) {
            *to = *from;
        }
        let u = Uniform {
            shift: [d.shift[0], d.shift[1], d.shift[2], d.radius],
            range: [
                lo,
                hi,
                if d.paint.is_some() { 1.0 } else { 0.0 },
                d.planes.len().min(PLANES) as f32,
            ],
            solid: [
                d.solid[0],
                d.solid[1],
                d.solid[2],
                d.section_plane.map_or(0.0, |k| (k + 1) as f32),
            ],
            none: crate::f32x3(d.none),
            thin: d.thin.map_or([0.0; 4], |c| [c[0], c[1], c[2], 1.0]),
            planes,
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// Draw the particles prepared; group 0 must be bound.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(1, &self.bind_group, &[]);
        if self.sheets.iter().any(Option::is_some) {
            pass.set_pipeline(&self.sheet);
            for s in self.sheets.iter().flatten() {
                s.draw(pass);
            }
        }
        if self.pieces.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipelines[usize::from(self.small)]);
        for (b, n) in &self.pieces {
            pass.set_vertex_buffer(0, b.slice(..));
            pass.draw(0..3, 0..*n);
        }
    }
}

/// The radius in pixels of the largest particle a picture `height`
/// pixels high can show: one at the corner of the particles' box nearest
/// to the eye.
pub(crate) fn largest_px(
    d: &ParticleDraw,
    view_proj: &[[f32; 4]; 4],
    eye: Option<[f32; 3]>,
    height: f32,
) -> f32 {
    let row = |k: usize| glam::Vec3::new(view_proj[0][k], view_proj[1][k], view_proj[2][k]);
    let near = eye.map_or(1.0, |e| {
        let e = glam::Vec3::from(e);
        let p = e.clamp(d.corners[0].into(), d.corners[1].into());
        e.distance(p).max(d.radius)
    });
    0.5 * height * d.radius * row(1).length() / near
}
