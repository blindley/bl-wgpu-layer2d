//! Rendering of 2D game map layers with wgpu.
//!
//! Everything that can be drawn as part of a map implements [`Layer`]. A layer
//! is told what part of the world is visible through a [`Camera`], then records
//! its draw calls into a render pass that the application owns.
//!
//! [`SpriteLayer`] is a ready made layer that draws textured rectangles.
//!
//! # World coordinates
//!
//! `x` increases to the right and `y` increases **down**. The library attaches
//! no unit to them: each layer decides what one world unit means. [`Sprite`]s
//! state their world size explicitly, so a [`SpriteLayer`] works with any unit.
//!
//! All layers drawn with the same camera see the same numbers, so layers that
//! should line up must agree on a unit, or convert the camera in their
//! [`Layer::set_camera`] (see [`Camera::scaled`]).
//!
//! # Example
//!
//! ```ignore
//! // Once. The pipeline and texture can be shared by many layers.
//! let pipeline = SpritePipeline::new(&device, surface_format, 1);
//! let texture = SpriteTexture::from_rgba8(
//!     &device, &queue, &pipeline, width, height, &pixels, wgpu::FilterMode::Nearest,
//! );
//! let mut sprites = SpriteLayer::new(&device, &pipeline, texture);
//! sprites.push(Sprite::new(
//!     Vec2::new(3.0, 2.0),             // world position
//!     Vec2::new(1.0, 1.0),             // world size
//!     TexelRect::new(0, 0, 16, 16),    // part of the texture, in pixels
//! ));
//!
//! // Every frame, before the render pass.
//! sprites.set_camera(&device, &queue, &camera);
//!
//! // Inside the render pass, back to front.
//! sprites.draw(&mut pass);
//! ```

mod camera;
mod layer;
mod sprite;

pub use camera::{Camera, Rect};
pub use layer::Layer;
pub use sprite::{Sprite, SpriteLayer, SpritePipeline, SpriteTexture, TexelRect};

pub use glam;
pub use wgpu;
