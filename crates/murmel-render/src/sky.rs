//! A sky of your own on the graphics card ([`murmel_engine::sky`];
//! sky.wgsl): the picture itself for mirrors and the background, and
//! its blurred copies as the levels of a second texture.

use murmel_engine::sky::{LEVELS, SOFT, Sky};

pub(crate) struct SkyMaps {
    /// Which sky is up, 0 for none.
    id: u64,
    pub sharp: wgpu::TextureView,
    pub soft: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

fn texture(
    device: &wgpu::Device,
    [w, h]: [usize; 2],
    levels: usize,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("murmel-sky"),
        size: wgpu::Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn fill(queue: &wgpu::Queue, t: &wgpu::Texture, level: usize, size: [usize; 2], bytes: &[u8]) {
    let [w, h] = size.map(|x| x as u32);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: t,
            mip_level: level as u32,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(bytes.len() as u32 / h.max(1)),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
}

impl SkyMaps {
    /// A texel each, until a sky shows.
    pub fn new(device: &wgpu::Device) -> SkyMaps {
        let none = |f| texture(device, [1, 1], 1, f).create_view(&Default::default());
        SkyMaps {
            id: 0,
            sharp: none(wgpu::TextureFormat::Rgb9e5Ufloat),
            soft: none(wgpu::TextureFormat::Rgba16Float),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("murmel-sky"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    /// Put `sky` up; true when it was not (the caller binds the new
    /// views).
    pub fn ensure(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, sky: &Sky) -> bool {
        if self.id == sky.id {
            return false;
        }
        self.id = sky.id;
        let sharp = texture(device, sky.sharp_size, 1, wgpu::TextureFormat::Rgb9e5Ufloat);
        fill(
            queue,
            &sharp,
            0,
            sky.sharp_size,
            bytemuck::cast_slice(&sky.sharp),
        );
        let soft = texture(
            device,
            [SOFT, SOFT / 2],
            LEVELS,
            wgpu::TextureFormat::Rgba16Float,
        );
        for (k, l) in sky.soft.iter().enumerate() {
            let texels: Vec<[u16; 4]> = l
                .texels
                .iter()
                .map(|c| {
                    let [r, g, b] = c.map(|x| crate::trace::half(x) as u16);
                    [r, g, b, 0x3c00]
                })
                .collect();
            fill(queue, &soft, k, l.size, bytemuck::cast_slice(&texels));
        }
        self.sharp = sharp.create_view(&Default::default());
        self.soft = soft.create_view(&Default::default());
        true
    }
}

/// The texels rays are sent to in a traced picture ([`Sky::cells`]); one
/// empty one without a sky.
pub(crate) fn cells(device: &wgpu::Device, sky: Option<(&wgpu::Queue, &Sky)>) -> wgpu::TextureView {
    let size = sky.map_or([1, 1], |(_, s)| s.cells_size);
    let t = texture(device, size, 1, wgpu::TextureFormat::Rgba32Float);
    if let Some((queue, s)) = sky {
        fill(queue, &t, 0, size, bytemuck::cast_slice(&s.cells));
    }
    t.create_view(&Default::default())
}
