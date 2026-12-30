use super::SpritePipeline;

/// A texture ready to be used by sprite layers.
///
/// Cloning is cheap, so one texture can be given to many layers. It can be used
/// with the [`SpritePipeline`] it was created with and clones of it.
#[derive(Clone)]
pub struct SpriteTexture {
    pub(super) bind_group: wgpu::BindGroup,
}

impl SpriteTexture {
    /// Wraps an existing texture. It must be 2D, single sampled, of a
    /// filterable float format and have `TEXTURE_BINDING` usage. Only the
    /// first mip level is drawn.
    pub fn new(
        device: &wgpu::Device,
        pipeline: &SpritePipeline,
        texture: &wgpu::Texture,
        filter: wgpu::FilterMode,
    ) -> Self {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprite sampler"),
            mag_filter: filter,
            min_filter: filter,
            ..Default::default()
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprite texture"),
            layout: &pipeline.texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Self { bind_group }
    }

    /// Uploads an sRGB image with straight alpha, stored as rows of RGBA bytes
    /// from top to bottom.
    ///
    /// # Panics
    ///
    /// If `pixels` is not exactly `width * height * 4` bytes long.
    pub fn from_rgba8(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &SpritePipeline,
        width: u32,
        height: u32,
        pixels: &[u8],
        filter: wgpu::FilterMode,
    ) -> Self {
        assert_eq!(
            pixels.len() as u64,
            u64::from(width) * u64::from(height) * 4,
            "pixel data does not match a {width}x{height} RGBA image"
        );
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sprite texture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            texture.as_image_copy(),
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: None,
            },
            size,
        );
        Self::new(device, pipeline, &texture, filter)
    }
}
