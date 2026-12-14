//! The schlieren image along the line of sight on the GPU
//! (`sight.wgsl`): the exact image the engine made cell by cell
//! ([`murmel_engine::sight::raw`]) as a texture, or, while the view
//! moves, rays marched through the preview grid
//! ([`murmel_engine::sight::SightGrid`]), each shown in its look as
//! [`murmel_engine::sight::Shade::pixel`] shows it.

use bytemuck::{Pod, Zeroable};
use murmel_engine::schlieren::Look;
use murmel_engine::sight::SightDraw;

use crate::{DEPTH, FORMAT, SAMPLES, grid_texture, upload_grid};

/// The most steps a preview ray takes (the grid's ~2 M cells are at most
/// about 600 along a diagonal at 0.7 of a cell per step).
const MAX_STEPS: f32 = 768.0;

/// `Sight` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SightUniform {
    corner: [f32; 4],
    du: [f32; 4],
    dv: [f32; 4],
    light: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    lo: [f32; 4],
    size: [f32; 4],
    dims: [f32; 4],
    body: [f32; 4],
    image: [f32; 4],
}

/// The pass and what it reads: the exact image (`Rgba32Float`, read
/// texel by texel) and the preview grid's three textures (`Rgba16Float`,
/// mixed by the sampler), each uploaded once by its id.
pub(crate) struct SightGpu {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    exact: wgpu::Texture,
    exact_id: Option<u64>,
    exact_size: [u32; 2],
    grids: [wgpu::Texture; 3],
    grid_id: Option<u64>,
    bind_group: wgpu::BindGroup,
}

fn image_texture(device: &wgpu::Device, size: [u32; 2]) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("murmel-sight-image"),
        size: wgpu::Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn texture_entry(
    binding: u32,
    dimension: wgpu::TextureViewDimension,
    filterable: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: dimension,
            multisampled: false,
        },
        count: None,
    }
}

impl SightGpu {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("murmel-sight"),
            source: wgpu::ShaderSource::Wgsl(include_str!("sight.wgsl").into()),
        });
        let d3 = wgpu::TextureViewDimension::D3;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("murmel-sight"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1, wgpu::TextureViewDimension::D2, false),
                texture_entry(2, d3, true),
                texture_entry(3, d3, true),
                texture_entry(4, d3, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("murmel-sight"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("murmel-sight"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sight"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sight"),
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
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("murmel-sight"),
            size: std::mem::size_of::<SightUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("murmel-sight-grid"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let exact = image_texture(device, [1, 1]);
        let grids = std::array::from_fn(|_| {
            grid_texture(device, [1, 1, 1], wgpu::TextureFormat::Rgba16Float)
        });
        let bind_group = Self::group(device, &layout, &uniform, &sampler, &exact, &grids);
        SightGpu {
            pipeline,
            layout,
            uniform,
            sampler,
            exact,
            exact_id: None,
            exact_size: [1, 1],
            grids,
            grid_id: None,
            bind_group,
        }
    }

    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        exact: &wgpu::Texture,
        grids: &[wgpu::Texture; 3],
    ) -> wgpu::BindGroup {
        let exact = exact.create_view(&Default::default());
        let [g, h, k] = grids.each_ref().map(|t| t.create_view(&Default::default()));
        let view = wgpu::BindingResource::TextureView;
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("murmel-sight"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: view(&exact),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: view(&g),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: view(&h),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: view(&k),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// Put what `d` shows on the GPU (each image and grid once) and write
    /// the uniform for a target of `size` pixels.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        d: &SightDraw,
        size: [u32; 2],
    ) {
        let mut changed = false;
        if let Some(i) = &d.image
            && self.exact_id != Some(i.id)
            && i.texels.len() == (i.size[0] as usize) * (i.size[1] as usize)
            && i.size[0] > 0
            && i.size[1] > 0
        {
            let t = image_texture(device, i.size);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &t,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&i.texels),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(i.size[0] * 16),
                    rows_per_image: Some(i.size[1]),
                },
                wgpu::Extent3d {
                    width: i.size[0],
                    height: i.size[1],
                    depth_or_array_layers: 1,
                },
            );
            self.exact = t;
            self.exact_id = Some(i.id);
            self.exact_size = i.size;
            changed = true;
        }
        if d.image.is_none()
            && let Some(g) = &d.grid
            && self.grid_id != Some(g.id)
        {
            let format = wgpu::TextureFormat::Rgba16Float;
            let [a, b, c] = &g.texels;
            if let (Some(a), Some(b), Some(c)) = (
                upload_grid(device, queue, g.dims, format, 8, a),
                upload_grid(device, queue, g.dims, format, 8, b),
                upload_grid(device, queue, g.dims, format, 8, c),
            ) {
                self.grids = [a, b, c];
                self.grid_id = Some(g.id);
                changed = true;
            }
        }
        if changed {
            self.bind_group = Self::group(
                device,
                &self.layout,
                &self.uniform,
                &self.sampler,
                &self.exact,
                &self.grids,
            );
        }
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&self.uniform_of(d, size)),
        );
    }

    /// The uniform of `d` on a target of `size` pixels: mode 0 (nothing)
    /// until its scales are known or what it names is on the GPU.
    fn uniform_of(&self, d: &SightDraw, size: [u32; 2]) -> SightUniform {
        let o = &d.ortho;
        let size = size.map(|x| x.max(1));
        let exact = d.image.as_ref().filter(|i| self.exact_id == Some(i.id));
        let grid = d.grid.as_ref().filter(|g| self.grid_id == Some(g.id));
        let mode = match (&d.shade, exact, grid) {
            (None, _, _) => 0.0,
            (Some(_), Some(_), _) => 1.0,
            (Some(_), None, Some(_)) => 2.0,
            _ => 0.0,
        };
        let shade = d.shade.unwrap_or(murmel_engine::sight::Shade {
            look: Look::Exponential,
            sensitivity: 1.0,
            angle: 0.0,
            refs: murmel_engine::sight::Refs {
                deflection: 1.0,
                laplacian: 1.0,
            },
        });
        // The preview sums the grid's values, which are over its scales.
        let (gs, hs) = match grid {
            Some(g) if mode == 2.0 => (g.g_scale, g.h_scale),
            _ => (1.0, 1.0),
        };
        let origin = grid.map_or(o.centre, |g| g.origin);
        let px = [
            2.0 * o.half[0] / f64::from(size[0]),
            2.0 * o.half[1] / f64::from(size[1]),
        ];
        let corner: [f64; 3] = std::array::from_fn(|k| {
            o.centre[k] - origin[k] - o.half[0] * o.right[k] + o.half[1] * o.up[k]
        });
        let v4 = |v: [f64; 3], w: f64| [v[0] as f32, v[1] as f32, v[2] as f32, w as f32];
        let look = match shade.look {
            Look::Exponential => 0.0,
            Look::KnifeEdge => 1.0,
            Look::Colour => 2.0,
            Look::Shadowgraph => 3.0,
        };
        let (lo, extent, dims) = grid.map_or(([0.0; 3], [1.0; 3], [1.0; 3]), |g| {
            (
                g.lo.map(f64::from),
                std::array::from_fn(|k| f64::from(g.side[k]) * f64::from(g.dims[k])),
                g.dims.map(f64::from),
            )
        });
        let scale = |r: f64, s: f64| {
            let x = r / s;
            if x.is_finite() && x > 0.0 { x } else { 1.0 }
        };
        let image = exact.map_or([1, 1], |_| self.exact_size);
        SightUniform {
            corner: v4(corner, mode),
            du: v4(o.right.map(|x| x * px[0]), look),
            dv: v4(o.up.map(|x| -x * px[1]), shade.sensitivity),
            light: v4(o.light, shade.angle.to_radians()),
            right: v4(o.right, scale(shade.refs.deflection, gs)),
            up: v4(o.up, scale(shade.refs.laplacian, hs)),
            lo: v4(lo, 0.0),
            size: v4(extent, 0.0),
            dims: v4(dims, f64::from(MAX_STEPS)),
            body: [d.body[0], d.body[1], d.body[2], 1.0],
            image: [
                image[0] as f32,
                image[1] as f32,
                size[0] as f32,
                size[1] as f32,
            ],
        }
    }

    /// Draw the image over the background.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
