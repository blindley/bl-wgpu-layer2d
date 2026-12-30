use std::mem::size_of;

use super::pipeline::Instance;
use super::{Sprite, SpritePipeline, SpriteTexture};
use crate::{Camera, Layer};

/// A [`Layer`] of sprites that share one texture, drawn in a single draw call.
///
/// Sprites are drawn in list order, so later ones appear on top. Changes to the
/// sprites reach the GPU at the next [`set_camera`](Layer::set_camera).
///
/// Every sprite is submitted, on screen or not. A layer built on this one, such
/// as a tile map, can cull by refilling the list with what lies inside
/// [`Camera::bounds`].
pub struct SpriteLayer {
    pipeline: SpritePipeline,
    texture: SpriteTexture,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    camera_set: bool,
    sprites: Vec<Sprite>,
    /// Whether `sprites` changed since the last upload.
    dirty: bool,
    instances: Vec<Instance>,
    instance_buffer: Option<wgpu::Buffer>,
    /// Number of instances in `instance_buffer` to draw.
    instance_count: u32,
}

impl SpriteLayer {
    /// An empty layer.
    pub fn new(device: &wgpu::Device, pipeline: &SpritePipeline, texture: SpriteTexture) -> Self {
        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprite camera"),
            size: size_of::<[f32; 16]>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprite camera"),
            layout: &pipeline.camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        Self {
            pipeline: pipeline.clone(),
            texture,
            camera_buffer,
            camera_bind_group,
            camera_set: false,
            sprites: Vec::new(),
            dirty: false,
            instances: Vec::new(),
            instance_buffer: None,
            instance_count: 0,
        }
    }

    /// The sprites, back to front.
    pub fn sprites(&self) -> &[Sprite] {
        &self.sprites
    }

    /// The sprites, for editing, reordering, adding or removing. Calling this
    /// causes all of them to be uploaded again.
    pub fn sprites_mut(&mut self) -> &mut Vec<Sprite> {
        self.dirty = true;
        &mut self.sprites
    }

    /// Adds a sprite in front of the others.
    pub fn push(&mut self, sprite: Sprite) {
        self.sprites_mut().push(sprite);
    }

    /// Removes all sprites, keeping allocated memory.
    pub fn clear(&mut self) {
        self.sprites_mut().clear();
    }

    /// Replaces the texture used by all sprites of this layer.
    pub fn set_texture(&mut self, texture: SpriteTexture) {
        self.texture = texture;
    }

    fn upload_sprites(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.instances.clear();
        self.instances.extend(self.sprites.iter().map(Instance::from));
        self.instance_count = self.instances.len() as u32;
        self.dirty = false;

        if self.instances.is_empty() {
            return;
        }

        let bytes: &[u8] = bytemuck::cast_slice(&self.instances);
        let needed = bytes.len() as wgpu::BufferAddress;
        if self
            .instance_buffer
            .as_ref()
            .is_none_or(|buffer| buffer.size() < needed)
        {
            // Grow in powers of two to avoid reallocating for every new sprite.
            let capacity = self.instances.len().next_power_of_two();
            self.instance_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sprite instances"),
                size: (capacity * size_of::<Instance>()) as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.instance_buffer {
            queue.write_buffer(buffer, 0, bytes);
        }
    }
}

impl Layer for SpriteLayer {
    fn set_camera(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, camera: &Camera) {
        let matrix = camera.world_to_clip().to_cols_array();
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::cast_slice(&matrix));
        self.camera_set = true;

        if self.dirty {
            self.upload_sprites(device, queue);
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.camera_set || self.instance_count == 0 {
            return;
        }
        let Some(instances) = &self.instance_buffer else {
            return;
        };
        pass.set_pipeline(&self.pipeline.pipeline);
        pass.set_bind_group(0, &self.camera_bind_group, &[]);
        pass.set_bind_group(1, &self.texture.bind_group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.draw(0..4, 0..self.instance_count);
    }
}
