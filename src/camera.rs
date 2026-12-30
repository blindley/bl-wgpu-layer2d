use glam::{Mat4, Vec2};

/// A rectangular, possibly rotated view into the world.
///
/// World coordinates have `y` increasing down. The view is stretched to fill
/// the viewport, so keep the aspect ratio of [`size`](Camera::size) equal to
/// that of the viewport to avoid distortion.
///
/// Both components of `size` are expected to be non-zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// World position shown at the middle of the view.
    pub center: Vec2,
    /// Width and height of the view in world units, before rotation.
    pub size: Vec2,
    /// Rotation of the view about its center, in radians. Positive turns the
    /// camera clockwise on screen, so the world appears to turn
    /// counter-clockwise.
    pub rotation: f32,
}

impl Camera {
    /// An unrotated camera centered on `center`.
    pub fn new(center: Vec2, size: Vec2) -> Self {
        Self {
            center,
            size,
            rotation: 0.0,
        }
    }

    /// An unrotated camera whose top left corner is at `top_left`.
    pub fn from_top_left(top_left: Vec2, size: Vec2) -> Self {
        Self::new(top_left + size * 0.5, size)
    }

    /// Returns this camera with the given rotation in radians.
    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = rotation;
        self
    }

    /// Returns this camera with its center and size multiplied by `factor`.
    ///
    /// This converts between units. If the application's camera is in tiles
    /// and a layer works in pixels, `camera.scaled(Vec2::splat(16.0))` gives
    /// the camera in pixels for 16 pixel tiles. A rotated camera only converts
    /// correctly when both components of `factor` are equal.
    pub fn scaled(mut self, factor: Vec2) -> Self {
        self.center *= factor;
        self.size *= factor;
        self
    }

    /// Converts a position in the view to world coordinates.
    ///
    /// `(0, 0)` is the top left of the view and `(1, 1)` the bottom right.
    pub fn view_to_world(&self, view: Vec2) -> Vec2 {
        let offset = (view - Vec2::splat(0.5)) * self.size;
        self.center + Vec2::from_angle(self.rotation).rotate(offset)
    }

    /// Converts a world position to view coordinates, the inverse of
    /// [`view_to_world`](Camera::view_to_world).
    pub fn world_to_view(&self, world: Vec2) -> Vec2 {
        let offset = Vec2::from_angle(-self.rotation).rotate(world - self.center);
        offset / self.size + Vec2::splat(0.5)
    }

    /// The world positions of the view's corners, in the order top left, top
    /// right, bottom left, bottom right. This order suits a triangle strip.
    pub fn corners(&self) -> [Vec2; 4] {
        [
            self.view_to_world(Vec2::new(0.0, 0.0)),
            self.view_to_world(Vec2::new(1.0, 0.0)),
            self.view_to_world(Vec2::new(0.0, 1.0)),
            self.view_to_world(Vec2::new(1.0, 1.0)),
        ]
    }

    /// The smallest axis aligned rectangle containing the view, for culling.
    pub fn bounds(&self) -> Rect {
        let [first, rest @ ..] = self.corners();
        let start = Rect {
            min: first,
            max: first,
        };
        rest.into_iter().fold(start, |rect, corner| Rect {
            min: rect.min.min(corner),
            max: rect.max.max(corner),
        })
    }

    /// A matrix taking world coordinates to wgpu clip space, for vertex
    /// shaders that draw geometry placed in the world.
    pub fn world_to_clip(&self) -> Mat4 {
        // Clip space has y up, hence the negative y scale.
        Mat4::from_scale((Vec2::new(2.0, -2.0) / self.size).extend(1.0))
            * Mat4::from_rotation_z(-self.rotation)
            * Mat4::from_translation((-self.center).extend(0.0))
    }

    /// The inverse of [`world_to_clip`](Camera::world_to_clip), for shaders
    /// that cover the viewport and look up the world position of each point.
    pub fn clip_to_world(&self) -> Mat4 {
        Mat4::from_translation(self.center.extend(0.0))
            * Mat4::from_rotation_z(self.rotation)
            * Mat4::from_scale((self.size * Vec2::new(0.5, -0.5)).extend(1.0))
    }
}

/// An axis aligned rectangle in world coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// The corner with the smallest `x` and `y` (top left).
    pub min: Vec2,
    /// The corner with the largest `x` and `y` (bottom right).
    pub max: Vec2,
}
