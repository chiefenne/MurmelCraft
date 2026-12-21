//! Shadows and ambient occlusion (the maintainer's card of 2026-12-21,
//! "also real shadows": shadows between the parts from a sun that can be
//! moved, a ground shadow, ambient occlusion; [`murmel_engine::look::Shadows`]).
//!
//! - The sun: a shadow map (Williams 1978, "Casting curved shadows on
//!   curved surfaces"), the faces' depth seen from the sun by an
//!   orthographic camera round the scene's sphere. look.wgsl filters it
//!   with percentage-closer soft shadows (Fernando 2005): a search for
//!   the blockers, then a filter as wide as the penumbra a light of the
//!   environment's size throws, with a normal offset against acne.
//! - Ambient occlusion: the same depth maps from [`AO_DIRS`] directions
//!   spread evenly over the sphere (a Fibonacci lattice), each point lit
//!   by the share of the directions it sees, weighted by the cosine:
//!   the depth-map form of ambient occlusion of Pharr and Green (GPU
//!   Gems, chapter 17, 2004). The maps stay with the model, so they are
//!   made again only when what is drawn changes, not as the view turns.
//!
//! The textures are 1 × 1 until a picture needs them.

use glam::{Mat4, Vec3, Vec4};

/// How many directions the ambient occlusion looks from.
pub(crate) const AO_DIRS: usize = 24;
/// The sides of the sun's map and of each occlusion map, in texels.
pub(crate) const SUN_SIDE: u32 = 2048;
pub(crate) const AO_SIDE: u32 = 512;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The directions of the occlusion maps: a Fibonacci lattice on the
/// sphere (each towards where the light comes from).
pub(crate) fn ao_dirs() -> [Vec3; AO_DIRS] {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    std::array::from_fn(|i| {
        let z = 1.0 - (i as f32 + 0.5) * 2.0 / AO_DIRS as f32;
        let r = (1.0 - z * z).max(0.0).sqrt();
        let a = golden * i as f32;
        Vec3::new(r * a.cos(), r * a.sin(), z)
    })
}

/// The orthographic view and projection that looks at the sphere of
/// `radius` round the origin from direction `towards` (a unit vector
/// from the scene to the light): depth 0 nearest the light.
pub(crate) fn light_matrix(towards: Vec3, radius: f32) -> Mat4 {
    let r = radius.max(1e-6);
    let d = towards.normalize_or(Vec3::Z);
    let up = if d.z.abs() < 0.99 { Vec3::Z } else { Vec3::Y };
    // a right-handed view looking from the light at the origin
    let eye = d * 2.0 * r;
    let f = -d;
    let s = f.cross(up).normalize_or(Vec3::X);
    let u = s.cross(f);
    let view = Mat4::from_cols(
        Vec4::new(s.x, u.x, -f.x, 0.0),
        Vec4::new(s.y, u.y, -f.y, 0.0),
        Vec4::new(s.z, u.z, -f.z, 0.0),
        Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    );
    // orthographic over [-r, r]², depth 0 to 1 from 0.5 r to 3.5 r
    let (near, far) = (0.5 * r, 3.5 * r);
    let proj = Mat4::from_cols(
        Vec4::new(1.0 / r, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 1.0 / r, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 1.0 / (near - far), 0.0),
        Vec4::new(0.0, 0.0, near / (near - far), 1.0),
    );
    proj * view
}

/// The depth maps and what draws into them.
pub(crate) struct ShadowMaps {
    pub sun_view: wgpu::TextureView,
    sun_target: wgpu::TextureView,
    pub ao_view: wgpu::TextureView,
    ao_targets: Vec<wgpu::TextureView>,
    /// Whether the maps are their full size (not the 1 × 1 start).
    pub made: bool,
    pipeline: wgpu::RenderPipeline,
    globals_group: wgpu::BindGroup,
    /// One bind group per pass: the sun, then each direction.
    passes: Vec<wgpu::BindGroup>,
    /// What the maps hold now (see [`crate::MeshRenderer::render`]).
    pub sun_key: Option<u64>,
    pub ao_key: Option<u64>,
}

fn maps(
    device: &wgpu::Device,
    sun: u32,
    ao: u32,
) -> [(wgpu::TextureView, Vec<wgpu::TextureView>); 2] {
    let make = |label: &str, side: u32, layers: u32| {
        let t = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let all = t.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(if layers > 1 || label.ends_with("ao") {
                wgpu::TextureViewDimension::D2Array
            } else {
                wgpu::TextureViewDimension::D2
            }),
            ..Default::default()
        });
        let each = (0..layers)
            .map(|k| {
                t.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: k,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        (all, each)
    };
    [
        make("murmel-shadow-sun", sun, 1),
        make("murmel-shadow-ao", ao, AO_DIRS as u32),
    ]
}

impl ShadowMaps {
    /// The maps (1 × 1 until [`ShadowMaps::ensure`]) and the pipeline
    /// drawing the faces of `face_layout` into them, from `shader`
    /// (mesh.wgsl, look.wgsl and shadow.wgsl) with `globals`.
    pub fn new(
        device: &wgpu::Device,
        globals: &wgpu::Buffer,
        face_layout: wgpu::VertexBufferLayout<'_>,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("murmel-shadow"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "{}\n{}",
                    crate::shader_source(),
                    include_str!("shadow.wgsl")
                )
                .into(),
            ),
        });
        let uniform = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("murmel-shadow-globals"),
            entries: &[uniform(0)],
        });
        let pass_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("murmel-shadow-pass"),
            entries: &[uniform(0)],
        });
        let globals_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("murmel-shadow-globals"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let passes = (0..=AO_DIRS as u32)
            .map(|k| {
                use wgpu::util::DeviceExt;
                let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("murmel-shadow-pass"),
                    contents: bytemuck::cast_slice(&[k, 0, 0, 0]),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("murmel-shadow-pass"),
                    layout: &pass_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buf.as_entire_binding(),
                    }],
                })
            })
            .collect();
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("murmel-shadow"),
            bind_group_layouts: &[Some(&globals_layout), Some(&pass_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("murmel-shadow"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &[Some(face_layout)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                // Slope-scaled bias against self-shadowing; look.wgsl adds
                // a normal offset.
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_shadow"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            multiview_mask: None,
            cache: None,
        });
        let [(sun_view, mut sun_each), (ao_view, ao_targets)] = maps(device, 1, 1);
        ShadowMaps {
            sun_view,
            sun_target: sun_each.remove(0),
            ao_view,
            ao_targets,
            made: false,
            pipeline,
            globals_group,
            passes,
            sun_key: None,
            ao_key: None,
        }
    }

    /// Make the maps their full size, once; true when they were made now
    /// (the caller binds the new views).
    pub fn ensure(&mut self, device: &wgpu::Device) -> bool {
        if self.made {
            return false;
        }
        let [(sun_view, mut sun_each), (ao_view, ao_targets)] = maps(device, SUN_SIDE, AO_SIDE);
        self.sun_view = sun_view;
        self.sun_target = sun_each.remove(0);
        self.ao_view = ao_view;
        self.ao_targets = ao_targets;
        self.made = true;
        self.sun_key = None;
        self.ao_key = None;
        true
    }

    /// Draw pass `k` (0 the sun, then each direction) into its map with
    /// `draw`, which draws the faces with the pipeline given.
    pub fn pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        k: usize,
        draw: &dyn Fn(&mut wgpu::RenderPass<'_>, &wgpu::RenderPipeline),
    ) {
        let target = if k == 0 {
            &self.sun_target
        } else {
            &self.ao_targets[k - 1]
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("murmel-shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: target,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.globals_group, &[]);
        pass.set_bind_group(1, &self.passes[k], &[]);
        draw(&mut pass, &self.pipeline);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: the occlusion directions are unit vectors spread over
    /// the whole sphere (as many up as down), and a light matrix puts
    /// the scene's sphere inside its depth range with the point nearest
    /// the light in front. Breaks when the lattice bunches at a pole or
    /// the near and far planes cut the scene; the render tests only see
    /// the pictures.
    #[test]
    fn directions_cover_the_sphere_and_the_light_sees_the_scene() {
        let d = ao_dirs();
        assert!(d.iter().all(|v| (v.length() - 1.0).abs() < 1e-5));
        let up = d.iter().filter(|v| v.z > 0.0).count();
        assert_eq!(up, AO_DIRS / 2);
        let mean: Vec3 = d.iter().copied().sum::<Vec3>() / AO_DIRS as f32;
        assert!(mean.length() < 0.05, "{mean}");
        let m = light_matrix(Vec3::new(0.3, -0.5, 0.8), 2.0);
        let near = m.project_point3(Vec3::new(0.3, -0.5, 0.8).normalize() * 2.0);
        let far = m.project_point3(-Vec3::new(0.3, -0.5, 0.8).normalize() * 2.0);
        assert!(
            near.z > 0.0 && near.z < far.z && far.z < 1.0,
            "{near} {far}"
        );
    }
}
