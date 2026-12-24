//! The porous structure's preview on the GPU (`porous.wgsl`,
//! [`murmel_engine::porous`]): the back faces of the box shown, each
//! fragment a ray traced through the zone's solid field. The field's
//! code comes from KoflCraft's crate `mesh-porous`, so the pipeline is
//! built again only when that code changes (another type or formula);
//! sizes, walls and frames are uniforms. In a housing the code reads the
//! housing's distances from a 3D texture, uploaded when the housing
//! changes; graded walls and cells read their curves from a uniform and,
//! where the cells follow a formula, their phases from another texture.

use bytemuck::{Pod, Zeroable};
use murmel_engine::porous::{GRADE_PARAMS, GradeDraw, HOUSING_PARAMS, HousedDraw, PorousDraw};
use wgpu::util::DeviceExt;

use crate::{DEPTH, FORMAT, MAX_PREVIEW_PLANES, SAMPLES};

/// `PorousView` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ViewUniform {
    lo: [f32; 4],
    hi: [f32; 4],
    color: [f32; 4],
    clips: [[f32; 4]; MAX_PREVIEW_PLANES],
    /// The walls' material ([`murmel_engine::look::Material::uniform`]).
    material: [[f32; 4]; 2],
    /// File units in one unit of the viewer, 1 in a housing.
    scale: [f32; 4],
}

/// The pass: its pipeline for the code drawn last (by the code's id),
/// the two uniforms and the box's triangles.
pub(crate) struct PorousGpu {
    layout: wgpu::BindGroupLayout,
    pipeline: Option<(u64, wgpu::RenderPipeline)>,
    params: wgpu::Buffer,
    view: wgpu::Buffer,
    housing: wgpu::Buffer,
    grade: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// The bindings, with the ids of the housing's texture and of the
    /// phases' in them (0: the empty one); made when first drawn.
    bound: Option<([u64; 2], wgpu::BindGroup)>,
    vertices: Option<wgpu::Buffer>,
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// The housing's three bindings from `binding` on in `group`: the names
/// `mesh_porous::wgsl` asks its host for.
fn housing_bindings(group: u32, binding: u32) -> String {
    format!(
        "@group({group}) @binding({}) var porous_grid: texture_3d<f32>;\n\
         @group({group}) @binding({}) var porous_sampler: sampler;\n\
         @group({group}) @binding({}) var<uniform> ph: PorousHousing;\n",
        binding,
        binding + 1,
        binding + 2
    )
}

/// The bindings the generated `code` needs from `binding` on: three for a
/// housing, then the grading's numbers and its phases.
fn host(code: &str, group: u32, binding: u32) -> String {
    let mut out = String::new();
    if code.contains("struct PorousHousing") {
        out += &housing_bindings(group, binding);
    }
    if code.contains("struct PorousGrade") {
        out += &format!(
            "@group({group}) @binding({}) var<uniform> pg: PorousGrade;\n",
            binding + 3
        );
    }
    if code.contains("porous_phases") {
        out += &format!(
            "@group({group}) @binding({}) var porous_phases: texture_3d<f32>;\n",
            binding + 4
        );
    }
    out
}

fn grid_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("murmel-porous-grid"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

/// The housing's grid as a texture; one empty node without a housing.
fn grid_view(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    h: Option<&HousedDraw>,
) -> wgpu::TextureView {
    let (nodes, texels) = h.map_or(([1; 3], &[[0u16; 4]][..]), |h| (h.nodes, &h.texels[..]));
    let format = wgpu::TextureFormat::Rgba16Float;
    volume_view(device, queue, nodes, format, bytemuck::cast_slice(texels))
}

/// The phases solved for graded cells as a texture; one empty node when
/// there are none.
fn phase_view(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    g: Option<&GradeDraw>,
) -> wgpu::TextureView {
    let (nodes, texels) = g.map_or(([1; 3], &[[0f32; 4]][..]), |g| (g.nodes, &g.phases[..]));
    let format = wgpu::TextureFormat::Rgba32Float;
    volume_view(device, queue, nodes, format, bytemuck::cast_slice(texels))
}

fn volume_view(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    nodes: [u32; 3],
    format: wgpu::TextureFormat,
    texels: &[u8],
) -> wgpu::TextureView {
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("murmel-porous-volume"),
            size: wgpu::Extent3d {
                width: nodes[0],
                height: nodes[1],
                depth_or_array_layers: nodes[2],
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        texels,
    );
    texture.create_view(&Default::default())
}

/// The shader of `code`: mesh.wgsl (globals, clips, `vs_box`), the
/// generated field and the preview's fragment.
pub fn source(code: &str) -> String {
    format!(
        "{}\n{code}\n{}\n{}",
        crate::shader_source(),
        host(code, 1, 2),
        include_str!("porous.wgsl")
    )
}

/// The box's twelve triangles from its corners (corner `i` has bit `k`
/// set where it is at the high end of lattice axis `k`), wound outward
/// when the frame is right-handed.
fn box_vertices(c: &[[f32; 3]; 8]) -> Vec<f32> {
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
            out.extend_from_slice(&c[i]);
        }
    }
    out
}

/// Bind group 1: the structure's, the view's, the housing's and the
/// grading's uniforms, the housing's grid and the phases.
fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    [params, view, housing, grade]: [&wgpu::Buffer; 4],
    [grid, phases]: [&wgpu::TextureView; 2],
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("murmel-porous"),
        layout,
        entries: &[
            entry(0, params.as_entire_binding()),
            entry(1, view.as_entire_binding()),
            entry(2, wgpu::BindingResource::TextureView(grid)),
            entry(3, wgpu::BindingResource::Sampler(sampler)),
            entry(4, housing.as_entire_binding()),
            entry(5, grade.as_entire_binding()),
            entry(6, wgpu::BindingResource::TextureView(phases)),
        ],
    })
}

impl PorousGpu {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let volume = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D3,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("murmel-porous"),
            entries: &[
                uniform_entry(0),
                uniform_entry(1),
                volume(2, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                uniform_entry(4),
                uniform_entry(5),
                volume(6, false),
            ],
        });
        let uniform = |label: &str, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let params = uniform("murmel-porous-params", 4 * murmel_engine::porous::PARAMS);
        let view = uniform("murmel-porous-view", std::mem::size_of::<ViewUniform>());
        let housing = uniform("murmel-porous-housing", 4 * HOUSING_PARAMS);
        let grade = uniform("murmel-porous-grade", 4 * GRADE_PARAMS);
        let sampler = grid_sampler(device);
        PorousGpu {
            layout,
            pipeline: None,
            params,
            view,
            housing,
            grade,
            sampler,
            bound: None,
            vertices: None,
        }
    }

    fn pipeline(
        &self,
        device: &wgpu::Device,
        globals: &wgpu::BindGroupLayout,
        code: &str,
    ) -> wgpu::RenderPipeline {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("murmel-porous"),
            source: wgpu::ShaderSource::Wgsl(source(code).into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("murmel-porous"),
            bind_group_layouts: &[Some(globals), Some(&self.layout)],
            immediate_size: 0,
        });
        let attrs = wgpu::vertex_attr_array![0 => Float32x3];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("murmel-porous"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_box"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 12,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attrs,
                })],
            },
            // The back faces, as the iso preview's (so the eye may be in
            // the box); the frame turns without mirroring.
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
                entry_point: Some("fs_porous"),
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
    }

    /// Upload what `d` draws (and build its pipeline if its code is new);
    /// without `d` nothing is drawn.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        globals: &wgpu::BindGroupLayout,
        d: Option<&PorousDraw>,
    ) {
        let Some(d) = d else {
            self.vertices = None;
            return;
        };
        if self.pipeline.as_ref().map(|p| p.0) != Some(d.code_id) {
            let p = self.pipeline(device, globals, &d.code);
            self.pipeline = Some((d.code_id, p));
        }
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&d.params));
        // Only solved phases are a texture; other gradings share the
        // empty one.
        let solved = d.graded.as_ref().filter(|g| g.phases.len() > 1);
        let volumes = [
            d.housed.as_ref().map_or(0, |h| h.texels_id),
            solved.map_or(0, |g| g.id),
        ];
        if self.bound.as_ref().map(|b| b.0) != Some(volumes) {
            let group = bind(
                device,
                &self.layout,
                [&self.params, &self.view, &self.housing, &self.grade],
                [
                    &grid_view(device, queue, d.housed.as_ref()),
                    &phase_view(device, queue, solved),
                ],
                &self.sampler,
            );
            self.bound = Some((volumes, group));
        }
        if let Some(g) = &d.graded {
            queue.write_buffer(&self.grade, 0, bytemuck::cast_slice(&g.params));
        }
        if let Some(h) = &d.housed {
            queue.write_buffer(&self.housing, 0, bytemuck::cast_slice(&h.params));
        }
        let mut clips = [[0.0; 4]; MAX_PREVIEW_PLANES];
        for (c, x) in clips.iter_mut().zip(&d.clips) {
            *c = *x;
        }
        let u = ViewUniform {
            lo: [d.lo[0], d.lo[1], d.lo[2], d.form as f32],
            hi: [
                d.hi[0],
                d.hi[1],
                d.hi[2],
                d.clips.len().min(MAX_PREVIEW_PLANES) as f32,
            ],
            color: [d.color[0], d.color[1], d.color[2], 1.0],
            clips,
            material: d.material.uniform(),
            scale: [d.view, f32::from(u8::from(d.housed.is_some())), 0.0, 0.0],
        };
        queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&u));
        self.vertices = Some(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("murmel-porous-box"),
                contents: bytemuck::cast_slice(&box_vertices(&d.corners)),
                usage: wgpu::BufferUsages::VERTEX,
            }),
        );
    }

    /// Draw the preview prepared; group 0 must be bound.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let (Some((_, p)), Some((_, group)), Some(v)) =
            (&self.pipeline, &self.bound, &self.vertices)
        {
            pass.set_pipeline(p);
            pass.set_bind_group(1, group, &[]);
            pass.set_vertex_buffer(0, v.slice(..));
            pass.draw(0..36, 0..1);
        }
    }
}

/// The compute pass of [`field_on_gpu`]: the generated field at points.
const SAMPLE_WGSL: &str = r#"
@group(0) @binding(0) var<uniform> pz: Porous;
@group(0) @binding(1) var<storage, read> points: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> values: array<f32>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= arrayLength(&values)) {
        return;
    }
    values[i] = porous_solid(points[i].xyz, pz);
}
"#;

/// The solid field of `d` at `points` (in file units, relative to
/// `d.shift`),
/// computed on the shared offscreen GPU by the code the preview draws:
/// what PS-39 compares with the CPU's field (`Lattice::solid`).
pub fn field_on_gpu(d: &PorousDraw, points: &[[f32; 3]]) -> Result<Vec<f32>, crate::RenderError> {
    use crate::RenderError;
    if points.is_empty() {
        return Ok(Vec::new());
    }
    let gpu = crate::Gpu::shared()?;
    let gpu = gpu
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (device, queue) = (&gpu.device, &gpu.queue);
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("murmel-porous-samples"),
        source: wgpu::ShaderSource::Wgsl(
            format!("{}\n{}{SAMPLE_WGSL}", d.code, host(&d.code, 0, 3)).into(),
        ),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("murmel-porous-samples"),
        layout: None,
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let init = |label: &str, contents: &[u8], usage: wgpu::BufferUsages| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage,
        })
    };
    let params = init(
        "murmel-porous-samples-params",
        bytemuck::cast_slice(&d.params),
        wgpu::BufferUsages::UNIFORM,
    );
    let at: Vec<[f32; 4]> = points.iter().map(|p| [p[0], p[1], p[2], 0.0]).collect();
    let input = init(
        "murmel-porous-samples-points",
        bytemuck::cast_slice(&at),
        wgpu::BufferUsages::STORAGE,
    );
    let bytes = (4 * points.len()) as u64;
    let values = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("murmel-porous-samples-values"),
        size: bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("murmel-porous-samples-readback"),
        size: bytes,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
    let mut entries = vec![
        entry(0, params.as_entire_binding()),
        entry(1, input.as_entire_binding()),
        entry(2, values.as_entire_binding()),
    ];
    let housing = d.housed.as_ref().map(|h| {
        (
            grid_view(device, queue, Some(h)),
            grid_sampler(device),
            init(
                "murmel-porous-samples-housing",
                bytemuck::cast_slice(&h.params),
                wgpu::BufferUsages::UNIFORM,
            ),
        )
    });
    if let Some((grid, sampler, housing)) = &housing {
        entries.push(entry(3, wgpu::BindingResource::TextureView(grid)));
        entries.push(entry(4, wgpu::BindingResource::Sampler(sampler)));
        entries.push(entry(5, housing.as_entire_binding()));
    }
    let grade = d.graded.as_ref().map(|g| {
        (
            init(
                "murmel-porous-samples-grade",
                bytemuck::cast_slice(&g.params),
                wgpu::BufferUsages::UNIFORM,
            ),
            phase_view(device, queue, Some(g)),
        )
    });
    if let Some((grade, phases)) = &grade {
        entries.push(entry(6, grade.as_entire_binding()));
        if d.code.contains("porous_phases") {
            entries.push(entry(7, wgpu::BindingResource::TextureView(phases)));
        }
    }
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("murmel-porous-samples"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups((points.len() as u32).div_ceil(64), 1, 1);
    }
    encoder.copy_buffer_to_buffer(&values, 0, &readback, 0, bytes);
    queue.submit([encoder.finish()]);
    let slice = readback.slice(..);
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
    let out = bytemuck::cast_slice::<u8, f32>(&data).to_vec();
    drop(data);
    readback.unmap();
    Ok(out)
}
