use std::mem::size_of;

use super::Sprite;

/// Per sprite vertex data. Must match the inputs of `sprite.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Instance {
    position: [f32; 2],
    size: [f32; 2],
    origin: [f32; 2],
    /// Cosine and sine of the rotation.
    rotation: [f32; 2],
    /// Texel position shown at the quad's top left.
    uv_start: [f32; 2],
    /// Texel position shown at the quad's bottom right.
    uv_end: [f32; 2],
    color: [f32; 4],
}

impl From<&Sprite> for Instance {
    fn from(sprite: &Sprite) -> Self {
        let source = sprite.source;
        let (mut left, mut top) = (source.x as f32, source.y as f32);
        let mut right = left + source.width as f32;
        let mut bottom = top + source.height as f32;
        if sprite.flip_x {
            std::mem::swap(&mut left, &mut right);
        }
        if sprite.flip_y {
            std::mem::swap(&mut top, &mut bottom);
        }
        let (sin, cos) = sprite.rotation.sin_cos();

        Self {
            position: sprite.position.to_array(),
            size: sprite.size.to_array(),
            origin: sprite.origin.to_array(),
            rotation: [cos, sin],
            uv_start: [left, top],
            uv_end: [right, bottom],
            color: sprite.color,
        }
    }
}

/// The GPU state shared by sprite layers and their textures.
///
/// Create one per combination of target format and sample count. Cloning is
/// cheap and refers to the same GPU objects.
#[derive(Clone)]
pub struct SpritePipeline {
    pub(super) pipeline: wgpu::RenderPipeline,
    pub(super) camera_layout: wgpu::BindGroupLayout,
    pub(super) texture_layout: wgpu::BindGroupLayout,
}

impl SpritePipeline {
    /// Builds a pipeline for drawing into a color target of `format` with
    /// `sample_count` samples. The render pass must have that single color
    /// attachment and no depth or stencil attachment.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, sample_count: u32) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("sprite.wgsl"));

        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprite camera layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprite texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite pipeline layout"),
            bind_group_layouts: &[Some(&camera_layout), Some(&texture_layout)],
            immediate_size: 0,
        });

        let attributes = wgpu::vertex_attr_array![
            0 => Float32x2,
            1 => Float32x2,
            2 => Float32x2,
            3 => Float32x2,
            4 => Float32x2,
            5 => Float32x2,
            6 => Float32x4,
        ];

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprite pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Instance>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: sample_count,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            camera_layout,
            texture_layout,
        }
    }
}
