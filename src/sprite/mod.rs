//! Drawing textured rectangles with instanced quads.

mod layer;
mod pipeline;
mod texture;

pub use layer::SpriteLayer;
pub use pipeline::SpritePipeline;
pub use texture::SpriteTexture;

use glam::Vec2;

/// A rectangle of pixels in a texture, measured from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TexelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl TexelRect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// One textured rectangle in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// World position of the sprite's [`origin`](Sprite::origin).
    pub position: Vec2,
    /// Width and height in world units.
    pub size: Vec2,
    /// The part of the layer's texture to show. It should not be empty.
    pub source: TexelRect,
    /// The point of the sprite placed at `position`, and about which it
    /// rotates, as a fraction of its size. `(0, 0)` is the top left and
    /// `(0.5, 0.5)` the center.
    pub origin: Vec2,
    /// Rotation in radians, positive clockwise on screen.
    pub rotation: f32,
    /// Mirror the image left to right.
    pub flip_x: bool,
    /// Mirror the image top to bottom.
    pub flip_y: bool,
    /// Multiplied with the texture color, in linear space. Alpha is not
    /// premultiplied.
    pub color: [f32; 4],
}

impl Sprite {
    /// An unrotated, untinted sprite with its top left corner at `position`.
    pub fn new(position: Vec2, size: Vec2, source: TexelRect) -> Self {
        Self {
            position,
            size,
            source,
            origin: Vec2::ZERO,
            rotation: 0.0,
            flip_x: false,
            flip_y: false,
            color: [1.0; 4],
        }
    }
}
