//! The object in front of a ride along a streamline
//! ([`murmel_engine::rider`]): its triangles stay on the GPU as they are
//! and a matrix in the frame's uniform places them, so a frame of the
//! ride builds nothing again. mesh.wgsl draws it as instance 3 of the
//! faces, lit by its own material in slot 16; nothing cuts it, and it is
//! left out of the shadows' maps, which stay as they are while it moves.

use murmel_engine::rider::RiderDraw;

use crate::{FACE_STRIDE, f32x3, smooth, vertex_buffer};

/// The object's triangles on the GPU.
pub(crate) struct RiderGpu {
    /// The model and the crease angle they were made for.
    key: (u64, Option<u32>),
    vertices: wgpu::Buffer,
    count: u32,
}

impl RiderGpu {
    /// Upload the model of `draw` unless `kept` holds it.
    pub fn prepare(
        kept: &mut Option<RiderGpu>,
        device: &wgpu::Device,
        draw: Option<&RiderDraw>,
        crease: Option<f32>,
        piece: u64,
    ) {
        let Some(m) = draw.map(|d| &d.model) else {
            *kept = None;
            return;
        };
        let key = (m.id, crease.map(f32::to_bits));
        if kept.as_ref().is_some_and(|k| k.key == key) {
            return;
        }
        let count = m.positions.len() as u32;
        let smoothed = crease.map(|deg| {
            let all: Vec<u32> = (0..count).collect();
            smooth::smooth_normals(&m.positions, &m.normals, &all, deg)
        });
        let normals = smoothed.as_ref().unwrap_or(&m.normals);
        let mut data: Vec<f32> = Vec::with_capacity(m.positions.len() * FACE_STRIDE as usize / 4);
        for (p, n) in m.positions.iter().zip(normals) {
            data.extend(p);
            data.extend(n);
            // Colour, value and slot come from the uniform; no inside.
            data.resize(data.len() + FACE_STRIDE as usize / 4 - 6, 0.0);
        }
        *kept = vertex_buffer(
            device,
            "murmel-rider",
            bytemuck::cast_slice(&data),
            wgpu::BufferUsages::VERTEX,
            piece,
        )
        .map(|vertices| RiderGpu {
            key,
            vertices,
            count,
        });
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(0..self.count, 3..4);
    }
}

/// Where the object goes, for a surface whose vertices are relative to
/// `origin`: the columns of its matrix, scaled, and its place.
pub(crate) fn placed(draw: Option<&RiderDraw>, origin: [f64; 3]) -> [[f32; 4]; 4] {
    draw.map_or([[0.0; 4]; 4], |d| {
        let axis = |k: usize| f32x3(d.axes[k].map(|x| (x * d.scale) as f32));
        let at: [f32; 3] = std::array::from_fn(|k| (d.at[k] - origin[k]) as f32);
        [axis(0), axis(1), axis(2), [at[0], at[1], at[2], 1.0]]
    })
}
