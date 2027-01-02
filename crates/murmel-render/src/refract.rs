//! Clear bodies on the GPU: water, oil and glass that bend what lies
//! behind them (`refract.wgsl` says how and after whom;
//! [`murmel_engine::look::Material::refraction`]). Everything here is
//! made with the first frame that has any.

use crate::{DEPTH, FACE_STRIDE, FORMAT, SAMPLES};

/// The bodies behind one another that are told apart: the nearest and
/// the farthest others; those between are left out.
pub const LAYERS: usize = 4;

const FACE: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;

/// The opaque depth's first sample as a depth of its own.
const SOLID: &str = "
@group(0) @binding(0) var opaque_depth: texture_depth_multisampled_2d;
@vertex
fn vs_all(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}
@fragment
fn fs_solid(@builtin(position) at: vec4<f32>) -> @builtin(frag_depth) f32 {
    return textureLoad(opaque_depth, vec2<i32>(at.xy), 0);
}
";

/// Two faces sorted into where light goes in and comes out of a layer,
/// and the nearest of the layers drawn so far.
const SORT: &str = "
@group(0) @binding(0) var a_depth: texture_depth_2d;
@group(0) @binding(1) var a_face: texture_2d<u32>;
@group(0) @binding(2) var b_depth: texture_depth_2d;
@group(0) @binding(3) var b_face: texture_2d<u32>;
// The nearest body's way in: how it is wound, all are.
@group(0) @binding(4) var way_in: texture_2d<u32>;
struct Out {
    @location(0) face: u32,
    @builtin(frag_depth) depth: f32,
}
@vertex
fn vs_all(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}
fn none() -> Out { return Out(0u, 1.0); }
fn a(p: vec2<i32>) -> Out {
    return Out(textureLoad(a_face, p, 0).x, textureLoad(a_depth, p, 0));
}
fn b(p: vec2<i32>) -> Out {
    return Out(textureLoad(b_face, p, 0).x, textureLoad(b_depth, p, 0));
}
// Of the nearest faces wound either way, the nearer is the way in.
@fragment
fn fs_near_in(@builtin(position) at: vec4<f32>) -> Out {
    let p = vec2<i32>(at.xy);
    let x = a(p);
    let y = b(p);
    if (x.depth <= y.depth) { return x; }
    return y;
}
@fragment
fn fs_near_out(@builtin(position) at: vec4<f32>) -> Out {
    let p = vec2<i32>(at.xy);
    let x = a(p);
    let y = b(p);
    if (x.depth <= y.depth) { return y; }
    return x;
}
// Of the farthest face and the one before it: the farthest is the way
// out, or a way in whose way out is hidden by the opaque.
fn alone(p: vec2<i32>) -> bool {
    return b(p).face == 0u || (a(p).face >> 31u) == (textureLoad(way_in, p, 0).x >> 31u);
}
@fragment
fn fs_far_in(@builtin(position) at: vec4<f32>) -> Out {
    let p = vec2<i32>(at.xy);
    if (a(p).face == 0u) { return none(); }
    if (alone(p)) { return a(p); }
    return b(p);
}
@fragment
fn fs_far_out(@builtin(position) at: vec4<f32>) -> Out {
    let p = vec2<i32>(at.xy);
    if (a(p).face == 0u || alone(p)) { return none(); }
    return a(p);
}
@fragment
fn fs_ahead(@builtin(position) at: vec4<f32>) -> @builtin(frag_depth) f32 {
    return textureLoad(a_depth, vec2<i32>(at.xy), 0);
}
";

/// The pipelines of one kind of faces (the mesh's, the particles'
/// liquid): the nearest ones wound to the eye and away from it, the
/// farthest, the nearest ones' depth, and their light.
pub(crate) struct Faces {
    pub near: [wgpu::RenderPipeline; 2],
    pub far: wgpu::RenderPipeline,
    pub depth: wgpu::RenderPipeline,
    pub light: wgpu::RenderPipeline,
}

/// The shader of a kind of faces and its entry points: vertex, layer,
/// depth and light.
pub(crate) struct Entries<'a> {
    pub module: &'a wgpu::ShaderModule,
    pub points: [&'a str; 4],
    pub buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    /// What is bound as group 1.
    pub own: Option<&'a wgpu::BindGroupLayout>,
}

/// What the passes read.
pub(crate) struct Layouts {
    /// What a layer's faces lie between.
    between: wgpu::BindGroupLayout,
    /// Two faces to sort ([`SORT`]).
    sort: wgpu::BindGroupLayout,
    /// A layer and the pictures behind it.
    shade: wgpu::BindGroupLayout,
}

impl Layouts {
    pub fn new(device: &wgpu::Device) -> Self {
        let entry = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let depth = wgpu::TextureSampleType::Depth;
        let face = wgpu::TextureSampleType::Uint;
        let color = wgpu::TextureSampleType::Float { filterable: true };
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("murmel-clear"),
                entries,
            })
        };
        Layouts {
            between: layout(&[
                entry(0, depth),
                entry(1, depth),
                entry(2, depth),
                entry(3, face),
            ]),
            sort: layout(&[
                entry(0, depth),
                entry(1, face),
                entry(2, depth),
                entry(3, face),
                entry(4, face),
            ]),
            shade: layout(&[
                entry(0, depth),
                entry(1, face),
                entry(2, depth),
                entry(3, face),
                entry(4, depth),
                entry(5, depth),
                entry(6, color),
                entry(7, color),
                entry(8, depth),
            ]),
        }
    }

    pub fn faces(
        &self,
        device: &wgpu::Device,
        globals: &wgpu::BindGroupLayout,
        e: &Entries<'_>,
        bias: wgpu::DepthBiasState,
    ) -> Faces {
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("murmel-clear"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let layer = layout(&[Some(globals), e.own, Some(&self.between)]);
        let light = layout(&[Some(globals), e.own, None, Some(&self.shade)]);
        let pipeline = |point: &str,
                        layout: &wgpu::PipelineLayout,
                        (compare, cull_mode): (wgpu::CompareFunction, Option<wgpu::Face>),
                        (format, write_mask): (wgpu::TextureFormat, wgpu::ColorWrites),
                        samples| {
            let targets = [Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask,
            })];
            // A layer's depth is compared with the next one's to the
            // bit, so it is left as it falls.
            let bias = if samples == 1 {
                Default::default()
            } else {
                bias
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("murmel-clear"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: e.module,
                    entry_point: Some(e.points[0]),
                    compilation_options: Default::default(),
                    buffers: e.buffers,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias,
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: e.module,
                    entry_point: Some(point),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (all, none) = (wgpu::ColorWrites::ALL, wgpu::ColorWrites::empty());
        let less = wgpu::CompareFunction::Less;
        let near = |cull| pipeline(e.points[1], &layer, (less, Some(cull)), (FACE, all), 1);
        let greater = (wgpu::CompareFunction::Greater, None);
        let equal = (wgpu::CompareFunction::Equal, None);
        Faces {
            near: [near(wgpu::Face::Back), near(wgpu::Face::Front)],
            far: pipeline(e.points[1], &layer, greater, (FACE, all), 1),
            depth: pipeline(e.points[2], &light, (less, None), (FORMAT, none), SAMPLES),
            light: pipeline(e.points[3], &light, equal, (FORMAT, all), SAMPLES),
        }
    }
}

/// A surface light crosses, as a picture: its depth and its faces.
struct Side {
    depth: wgpu::TextureView,
    face: wgpu::TextureView,
}

struct Targets {
    size: [u32; 2],
    solid: wgpu::TextureView,
    solid_group: wgpu::BindGroup,
    veil: wgpu::TextureView,
    /// Two faces of a layer as found, before they are sorted.
    found: [Side; 2],
    /// Where light goes in and comes out: the nearest layer, then the
    /// others from the farthest.
    layers: [[Side; 2]; LAYERS],
    /// What the faces of each lie between, the first and the second.
    between: [[wgpu::BindGroup; 2]; LAYERS],
    /// Those two faces sorted: the nearest layer's, and the others'.
    sort: [wgpu::BindGroup; 2],
    /// Where the nearest of the layers drawn so far begins.
    ahead: wgpu::TextureView,
    /// Each layer's way in, to be that.
    begins: [wgpu::BindGroup; LAYERS],
    /// The pictures of everything behind a layer, in turns.
    pictures: [(wgpu::Texture, wgpu::TextureView); 2],
    whole: wgpu::TextureView,
    /// What a layer's picture reads, by the picture behind it, and the
    /// nearest one on the faces.
    over: [[wgpu::BindGroup; 2]; LAYERS],
    last: [wgpu::BindGroup; 2],
}

pub(crate) struct ClearGpu {
    pub layouts: Layouts,
    pub faces: Faces,
    solid: wgpu::RenderPipeline,
    solid_layout: wgpu::BindGroupLayout,
    /// The see-through faces' depth, the farthest one's.
    pub veil: wgpu::RenderPipeline,
    /// A layer's two faces sorted ([`SORT`]): the nearest layer's way in
    /// and out, and the others'.
    sort: [[wgpu::RenderPipeline; 2]; 2],
    ahead: wgpu::RenderPipeline,
    over: wgpu::RenderPipeline,
    under: wgpu::RenderPipeline,
    /// A depth of 0 (before everything) and one of 1 (behind it), and a
    /// picture of nothing, and a face, one pixel each.
    near: wgpu::TextureView,
    far: wgpu::TextureView,
    some: wgpu::TextureView,
    nothing: wgpu::TextureView,
    targets: Option<Targets>,
}

fn texture(
    device: &wgpu::Device,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("murmel-clear"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage
            | wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    views: &[&wgpu::TextureView],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..)
        .zip(views)
        .map(|(binding, v)| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(v),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("murmel-clear"),
        layout,
        entries: &entries,
    })
}

/// Draws the clear bodies' faces with the pipelines given: `Faces` of
/// the mesh and, where there is one, of the particles' liquid; for
/// [`Step::Veil`] the see-through faces with [`ClearGpu::veil`].
pub(crate) type Draw<'a> = &'a dyn Fn(&mut wgpu::RenderPass<'_>, Step);

/// Which of [`Faces`]' pipelines to draw with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The nearest faces wound to the eye (0) or away from it (1).
    Near(usize),
    /// The farthest faces.
    Far,
    Depth,
    Light,
    /// The see-through faces' depth, with [`ClearGpu::veil`].
    Veil,
}

impl Faces {
    /// The pipeline of a step; the see-through faces have none here.
    pub fn pipeline(&self, step: Step) -> Option<&wgpu::RenderPipeline> {
        match step {
            Step::Near(k) => self.near.get(k),
            Step::Far => Some(&self.far),
            Step::Depth => Some(&self.depth),
            Step::Light => Some(&self.light),
            Step::Veil => None,
        }
    }
}

/// A pass over the whole picture into `color`, or into `depth` alone,
/// which starts at a value or goes on.
fn begin<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    color: Option<&wgpu::TextureView>,
    depth: Option<(&wgpu::TextureView, Option<f32>)>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("murmel-clear"),
        color_attachments: &[color.map(|view| wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })][..usize::from(color.is_some())],
        depth_stencil_attachment: depth.map(|(view, to)| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load: to.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

impl ClearGpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        globals: &wgpu::BindGroupLayout,
        module: &wgpu::ShaderModule,
        attributes: &[wgpu::VertexAttribute],
        bias: wgpu::DepthBiasState,
    ) -> Self {
        let layouts = Layouts::new(device);
        let faces = layouts.faces(
            device,
            globals,
            &Entries {
                module,
                points: ["vs_clear", "fs_layer", "fs_clear_depth", "fs_clear"],
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: FACE_STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes,
                })],
                own: None,
            },
            bias,
        );
        let veil_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("murmel-clear-veil"),
            bind_group_layouts: &[Some(globals), None, Some(&layouts.between)],
            immediate_size: 0,
        });
        let veil = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("murmel-clear-veil"),
            layout: Some(&veil_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_veil"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: FACE_STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes,
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_veil"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            multiview_mask: None,
            cache: None,
        });
        let solid_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("murmel-clear-solid"),
            source: wgpu::ShaderSource::Wgsl(SOLID.into()),
        });
        let solid_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("murmel-clear-solid"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: true,
                },
                count: None,
            }],
        });
        let full = |module: &wgpu::ShaderModule,
                    point: &str,
                    groups: &[Option<&wgpu::BindGroupLayout>],
                    format: Option<wgpu::TextureFormat>,
                    depth: Option<(wgpu::CompareFunction, bool)>,
                    samples| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("murmel-clear"),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            let targets = [format.map(|format| wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("murmel-clear"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_all"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: depth.map(|(compare, write)| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(point),
                    compilation_options: Default::default(),
                    targets: if format.is_some() { &targets } else { &[] },
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let always = wgpu::CompareFunction::Always;
        let sort_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("murmel-clear-sort"),
            source: wgpu::ShaderSource::Wgsl(SORT.into()),
        });
        let sorted = |point, format, compare| {
            let groups = [Some(&layouts.sort)];
            full(
                &sort_module,
                point,
                &groups,
                format,
                Some((compare, true)),
                1,
            )
        };
        let sort = [["fs_near_in", "fs_near_out"], ["fs_far_in", "fs_far_out"]]
            .map(|points| points.map(|p| sorted(p, Some(FACE), always)));
        let ahead = sorted("fs_ahead", None, wgpu::CompareFunction::Less);
        let shade = [Some(globals), None, None, Some(&layouts.shade)];
        let none = wgpu::TextureUsages::empty();
        let dot = |format| texture(device, [1, 1], format, none).create_view(&Default::default());
        let (near, far, nothing) = (dot(DEPTH), dot(DEPTH), dot(FORMAT));
        let face = texture(device, [1, 1], FACE, wgpu::TextureUsages::COPY_DST);
        let pixel = wgpu::Extent3d::default();
        queue.write_texture(
            face.as_image_copy(),
            &1u32.to_le_bytes(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: None,
            },
            pixel,
        );
        let some = face.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        drop(begin(&mut encoder, None, Some((&near, Some(0.0)))));
        drop(begin(&mut encoder, Some(&nothing), Some((&far, Some(1.0)))));
        queue.submit([encoder.finish()]);
        ClearGpu {
            solid: full(
                &solid_module,
                "fs_solid",
                &[Some(&solid_layout)],
                None,
                Some((always, true)),
                1,
            ),
            over: full(module, "fs_over", &shade, Some(FORMAT), None, 1),
            under: full(
                module,
                "fs_under",
                &shade,
                Some(FORMAT),
                Some((always, false)),
                SAMPLES,
            ),
            layouts,
            faces,
            solid_layout,
            veil,
            sort,
            ahead,
            near,
            far,
            some,
            nothing,
            targets: None,
        }
    }

    /// The pictures of a frame `size` large whose opaque depth is
    /// `opaque` (both made anew together).
    pub fn prepare(&mut self, device: &wgpu::Device, size: [u32; 2], opaque: &wgpu::TextureView) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        self.targets = None;
        let none = wgpu::TextureUsages::empty();
        let view = |format| texture(device, size, format, none).create_view(&Default::default());
        let (solid, veil) = (view(DEPTH), view(DEPTH));
        let sides = || {
            [(); 2].map(|()| Side {
                depth: view(DEPTH),
                face: view(FACE),
            })
        };
        let (found, ahead) = (sides(), view(DEPTH));
        let layers: [[Side; 2]; LAYERS] = std::array::from_fn(|_| sides());
        let between = std::array::from_fn(|k| {
            [0, 1].map(|second| {
                let nearest = if k == 0 {
                    &self.near
                } else {
                    &layers[0][1].depth
                };
                let (depth, face) = match (k, second) {
                    (0, _) | (1, 0) => (&self.far, &self.some),
                    (k, 0) => (&layers[k - 1][0].depth, &layers[k - 1][0].face),
                    _ => (&found[0].depth, &found[0].face),
                };
                group(
                    device,
                    &self.layouts.between,
                    &[nearest, &solid, depth, face],
                )
            })
        });
        let sort = [&self.some, &layers[0][0].face].map(|way_in| {
            let [a, b] = &found;
            let views = [&a.depth, &a.face, &b.depth, &b.face, way_in];
            group(device, &self.layouts.sort, &views)
        });
        let begins = std::array::from_fn(|k| {
            let views = [&layers[k][0].depth, &self.some, &self.far, &self.some];
            group(
                device,
                &self.layouts.sort,
                &[views[0], views[1], views[2], views[3], &self.some],
            )
        });
        let pictures = [(); 2].map(|()| {
            let t = texture(device, size, FORMAT, wgpu::TextureUsages::COPY_DST);
            let v = t.create_view(&Default::default());
            (t, v)
        });
        let whole = view(FORMAT);
        let reads = |k: usize, behind: usize, whole: &wgpu::TextureView| {
            let [front, back] = &layers[k];
            group(
                device,
                &self.layouts.shade,
                &[
                    &front.depth,
                    &front.face,
                    &back.depth,
                    &back.face,
                    &ahead,
                    &solid,
                    &pictures[behind].1,
                    whole,
                    &veil,
                ],
            )
        };
        let over = std::array::from_fn(|k| [0, 1].map(|b| reads(k, b, &self.nothing)));
        let last = [0, 1].map(|b| reads(0, b, &whole));
        self.targets = Some(Targets {
            size,
            solid_group: group(device, &self.solid_layout, &[opaque]),
            solid,
            veil,
            found,
            between,
            sort,
            ahead,
            begins,
            over,
            last,
            layers,
            pictures,
            whole,
        });
    }

    /// Draw the clear bodies over `picture`, whose opaque surfaces have
    /// the depth `depth`, with `draw` for their faces, `layers` of them
    /// behind one another.
    pub fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        globals: &wgpu::BindGroup,
        (picture_texture, picture_view): (&wgpu::Texture, &wgpu::TextureView),
        (msaa, depth): (&wgpu::TextureView, &wgpu::TextureView),
        layers: usize,
        draw: Draw<'_>,
    ) {
        let Some(t) = &self.targets else { return };
        let layers = layers.clamp(1, LAYERS);
        {
            let mut pass = begin(encoder, None, Some((&t.solid, Some(1.0))));
            pass.set_pipeline(&self.solid);
            pass.set_bind_group(0, &t.solid_group, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            // Empty without see-through faces: then `draw` draws none.
            let mut pass = begin(encoder, None, Some((&t.veil, Some(0.0))));
            pass.set_bind_group(0, globals, &[]);
            pass.set_bind_group(2, &t.between[0][0], &[]);
            pass.set_pipeline(&self.veil);
            draw(&mut pass, Step::Veil);
        }
        for (k, (sides, between)) in t.layers.iter().zip(&t.between).take(layers).enumerate() {
            let far = usize::from(k > 0);
            for (i, (side, between)) in t.found.iter().zip(between).enumerate() {
                let (step, from) = [(Step::Near(i), 1.0), (Step::Far, 0.0)][far];
                let mut pass = begin(encoder, Some(&side.face), Some((&side.depth, Some(from))));
                pass.set_bind_group(0, globals, &[]);
                pass.set_bind_group(2, between, &[]);
                draw(&mut pass, step);
            }
            for (side, pipeline) in sides.iter().zip(&self.sort[far]) {
                let mut pass = begin(encoder, Some(&side.face), Some((&side.depth, None)));
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &t.sort[far], &[]);
                pass.draw(0..3, 0..1);
            }
        }
        encoder.copy_texture_to_texture(
            picture_texture.as_image_copy(),
            t.pictures[0].0.as_image_copy(),
            picture_texture.size(),
        );
        drop(begin(encoder, None, Some((&t.ahead, Some(1.0)))));
        // From the farthest to the nearest, the pictures in turns.
        let last = (layers - 1) % 2;
        for (i, k) in (1..layers).chain([0]).enumerate() {
            let into = if k == 0 {
                &t.whole
            } else {
                &t.pictures[(i + 1) % 2].1
            };
            let mut pass = begin(encoder, Some(into), None);
            pass.set_pipeline(&self.over);
            pass.set_bind_group(0, globals, &[]);
            pass.set_bind_group(3, &t.over[k][i % 2], &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            if k > 0 {
                let mut pass = begin(encoder, None, Some((&t.ahead, None)));
                pass.set_pipeline(&self.ahead);
                pass.set_bind_group(0, &t.begins[k], &[]);
                pass.draw(0..3, 0..1);
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("murmel-clear-nearest"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: msaa,
                depth_slice: None,
                resolve_target: Some(picture_view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, globals, &[]);
        pass.set_bind_group(3, &t.last[last], &[]);
        pass.set_pipeline(&self.under);
        pass.draw(0..3, 0..1);
        for step in [Step::Depth, Step::Light] {
            draw(&mut pass, step);
        }
    }
}
