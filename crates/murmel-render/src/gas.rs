//! Flames, smoke and fog on the GPU ([`murmel_engine::gas`]): their grid
//! as two 3D textures, which the live picture's own pass (gas_live.wgsl)
//! and the traced picture (trace.wgsl) both read.

use bytemuck::{Pod, Zeroable};
use murmel_engine::gas::{GasDraw, GasGrid};
use wgpu::util::DeviceExt;

use crate::{FORMAT, MAX_PREVIEW_PLANES};

/// `Gas` in gas.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Uniform {
    lo: [f32; 4],
    size: [f32; 4],
    how: [f32; 4],
    planes: [[f32; 4]; MAX_PREVIEW_PLANES],
}

/// The gas as both pictures read it.
pub(crate) struct GasGpu {
    pub uniform: wgpu::Buffer,
    pub light: wgpu::TextureView,
    pub sent: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    /// The grid in the textures; 0 none.
    id: u64,
    /// Drawn in this frame.
    pub on: bool,
    layout: wgpu::BindGroupLayout,
    pipeline: Option<wgpu::RenderPipeline>,
}

/// The bindings of the gas from `at` on for the stages `who`, in the
/// order of [`GasGpu::entries`].
pub(crate) fn layout_entries(at: u32, who: wgpu::ShaderStages) -> [wgpu::BindGroupLayoutEntry; 4] {
    let entry = |k, ty| wgpu::BindGroupLayoutEntry {
        binding: at + k,
        visibility: who,
        ty,
        count: None,
    };
    let volume = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D3,
        multisampled: false,
    };
    [
        entry(
            0,
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        ),
        entry(1, volume),
        entry(2, volume),
        entry(
            3,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ),
    ]
}

/// One of the gas's textures; `texels` empty: one that holds nothing.
fn volume(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    dims: [u32; 3],
    texels: &[[u16; 4]],
) -> wgpu::TextureView {
    let (dims, texels) = if texels.is_empty() {
        ([1; 3], &[[0u16; 4]][..])
    } else {
        (dims, texels)
    };
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("murmel-gas"),
                size: wgpu::Extent3d {
                    width: dims[0],
                    height: dims[1],
                    depth_or_array_layers: dims[2],
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(texels),
        )
        .create_view(&Default::default())
}

impl GasGpu {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> GasGpu {
        let mut entries = layout_entries(0, wgpu::ShaderStages::FRAGMENT).to_vec();
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: true,
            },
            count: None,
        });
        GasGpu {
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("murmel-gas"),
                size: size_of::<Uniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            light: volume(device, queue, [1; 3], &[]),
            sent: volume(device, queue, [1; 3], &[]),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("murmel-gas"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            id: 0,
            on: false,
            layout: device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("murmel-gas"),
                entries: &entries,
            }),
            pipeline: None,
        }
    }

    /// The textures of `grid`, and what this frame draws of it.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, d: Option<&GasDraw>) {
        self.on = d.is_some();
        let Some(d) = d else {
            queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&Uniform::default()));
            if self.id != 0 {
                // (they may hold many megabytes)
                self.id = 0;
                self.light = volume(device, queue, [1; 3], &[]);
                self.sent = volume(device, queue, [1; 3], &[]);
            }
            return;
        };
        let k: &GasGrid = &d.grid;
        if self.id != k.id {
            self.id = k.id;
            self.light = volume(device, queue, k.dims, &k.light);
            self.sent = volume(device, queue, k.dims, &k.sent);
        }
        let size: [f32; 3] = std::array::from_fn(|i| k.side[i] * k.dims[i] as f32);
        let planes = d.clips.len().min(MAX_PREVIEW_PLANES);
        let u = Uniform {
            lo: [k.lo[0], k.lo[1], k.lo[2], k.emits],
            size: [size[0], size[1], size[2], k.loses],
            how: [
                1.0,
                k.side.iter().copied().fold(f32::INFINITY, f32::min),
                planes as f32,
                0.0,
            ],
            planes: std::array::from_fn(|i| d.clips.get(i).copied().unwrap_or([0.0; 4])),
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// The gas as bindings from `at` on ([`layout_entries`]).
    pub fn entries(&self, at: u32) -> [wgpu::BindGroupEntry<'_>; 4] {
        let entry = |k, resource| wgpu::BindGroupEntry {
            binding: at + k,
            resource,
        };
        [
            entry(0, self.uniform.as_entire_binding()),
            entry(1, wgpu::BindingResource::TextureView(&self.light)),
            entry(2, wgpu::BindingResource::TextureView(&self.sent)),
            entry(3, wgpu::BindingResource::Sampler(&self.sampler)),
        ]
    }

    /// Draw the gas over `picture`, in front of what `depth` holds.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        (globals_layout, globals): (&wgpu::BindGroupLayout, &wgpu::BindGroup),
        picture: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) {
        let mut entries = self.entries(0).to_vec();
        entries.push(wgpu::BindGroupEntry {
            binding: 4,
            resource: wgpu::BindingResource::TextureView(depth),
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("murmel-gas"),
            layout: &self.layout,
            entries: &entries,
        });
        let layout = &self.layout;
        let pipeline = self
            .pipeline
            .get_or_insert_with(|| pipeline(device, globals_layout, layout));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("murmel-gas"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: picture,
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
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, globals, &[]);
        pass.set_bind_group(1, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The source of the live picture's pass.
pub fn source() -> String {
    format!(
        "{}\n{}\n{}",
        crate::shader_source(),
        include_str!("gas.wgsl"),
        include_str!("gas_live.wgsl")
    )
}

fn pipeline(
    device: &wgpu::Device,
    globals: &wgpu::BindGroupLayout,
    layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("murmel-gas"),
        source: wgpu::ShaderSource::Wgsl(source().into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("murmel-gas"),
        bind_group_layouts: &[Some(globals), Some(layout)],
        immediate_size: 0,
    });
    // What the gas lets through of the picture, and its own light.
    let over = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("murmel-gas"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_gas"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_gas"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: Some(wgpu::BlendState {
                    color: over,
                    alpha: over,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
