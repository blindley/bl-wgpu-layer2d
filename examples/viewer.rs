//! Pan, zoom and rotate around a small map made of two sprite layers.
//!
//! Run with `cargo run --example viewer`.
//!
//! - WASD or arrow keys, or left drag: pan
//! - Q / E: rotate the camera
//! - Mouse wheel: zoom about the cursor
//! - Z / X: zoom out / in about the center
//! - R: reset the view
//! - Escape: quit

use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;
use std::time::Instant;

use bl_wgpu_layer2d::{
    Camera, Layer, Sprite, SpriteLayer, SpritePipeline, SpriteTexture, TexelRect,
};
use glam::Vec2;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

/// Width and height of the map in tiles. One tile is one world unit.
const MAP_SIZE: u32 = 64;
/// Width and height of a tile in the texture.
const TILE_PIXELS: u32 = 16;

const GRASS: u32 = 0;
const WATER: u32 = 1;
const STONE: u32 = 2;
const ARROW: u32 = 3;
const TILE_COUNT: u32 = 4;

/// Screen pixels per world unit.
const START_ZOOM: f32 = 48.0;
const MIN_ZOOM: f32 = 8.0;
const MAX_ZOOM: f32 = 256.0;
/// Keyboard panning speed in screen pixels per second.
const PAN_SPEED: f32 = 600.0;
/// Keyboard rotation speed in radians per second.
const ROTATE_SPEED: f32 = 1.8;
/// Keyboard zooming, as a factor per second.
const ZOOM_SPEED: f32 = 3.0;

/// What the user controls. The [`Camera`] is derived from this and the window
/// size, so resizing shows more of the world instead of stretching it.
struct View {
    center: Vec2,
    zoom: f32,
    rotation: f32,
}

impl View {
    fn new() -> Self {
        Self {
            center: Vec2::splat(MAP_SIZE as f32 / 2.0),
            zoom: START_ZOOM,
            rotation: 0.0,
        }
    }

    fn camera(&self, window: Vec2) -> Camera {
        Camera::new(self.center, window / self.zoom).with_rotation(self.rotation)
    }

    /// Zooms by `factor`, keeping the world point under `anchor` (in window
    /// pixels) where it is.
    fn zoom_about(&mut self, factor: f32, anchor: Vec2, window: Vec2) {
        let at = anchor / window;
        let before = self.camera(window).view_to_world(at);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let after = self.camera(window).view_to_world(at);
        self.center += before - after;
    }
}

/// Makes a texture holding the four tiles side by side.
fn tile_pixels() -> Vec<u8> {
    let width = TILE_PIXELS * TILE_COUNT;
    let mut pixels = Vec::with_capacity((width * TILE_PIXELS * 4) as usize);
    for y in 0..TILE_PIXELS {
        for x in 0..width {
            let tile = x / TILE_PIXELS;
            let x = x % TILE_PIXELS;
            let speckle = (x * 7 + y * 13) % 11 == 0;
            let color: [u8; 4] = match tile {
                GRASS if speckle => [90, 170, 70, 255],
                GRASS => [70, 145, 60, 255],
                WATER if (y + x / 4) % 5 == 0 => [110, 170, 230, 255],
                WATER => [50, 110, 200, 255],
                STONE if y % 8 == 0 || (x + y / 8 * 8) % 16 == 0 => [80, 80, 90, 255],
                STONE => [140, 140, 150, 255],
                // An arrow pointing up, on a transparent background.
                _ => {
                    let from_middle = (x as i32 * 2 - 15).unsigned_abs();
                    let head = (2..8).contains(&y) && from_middle <= (y - 2) * 2 + 1;
                    let shaft = (8..14).contains(&y) && from_middle <= 3;
                    if head || shaft {
                        [250, 210, 60, 255]
                    } else {
                        [0, 0, 0, 0]
                    }
                }
            };
            pixels.extend_from_slice(&color);
        }
    }
    pixels
}

fn tile_source(tile: u32) -> TexelRect {
    TexelRect::new(tile * TILE_PIXELS, 0, TILE_PIXELS, TILE_PIXELS)
}

fn fill_ground(layer: &mut SpriteLayer) {
    for y in 0..MAP_SIZE {
        for x in 0..MAP_SIZE {
            let tile = if x % 16 == 8 || y % 16 == 8 {
                STONE
            } else if (x / 5 + y / 7) % 4 == 0 {
                WATER
            } else {
                GRASS
            };
            layer.push(Sprite::new(
                Vec2::new(x as f32, y as f32),
                Vec2::ONE,
                tile_source(tile),
            ));
        }
    }
}

fn fill_arrows(layer: &mut SpriteLayer) {
    for y in (4..MAP_SIZE).step_by(8) {
        for x in (4..MAP_SIZE).step_by(8) {
            let mut sprite = Sprite::new(
                Vec2::new(x as f32 + 0.5, y as f32 + 0.5),
                Vec2::splat(2.0),
                tile_source(ARROW),
            );
            // Rotate about the middle of the sprite.
            sprite.origin = Vec2::splat(0.5);
            layer.push(sprite);
        }
    }
}

/// Everything that needs a window.
struct Graphics {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    ground: SpriteLayer,
    arrows: SpriteLayer,
}

impl Graphics {
    async fn new(window: Arc<Window>) -> Result<Self, Box<dyn Error>> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await?;

        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the adapter cannot draw to this window")?;
        // The texture is sRGB, so prefer an sRGB surface to keep its colors.
        if let Some(format) = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|format| format.is_srgb())
        {
            config.format = format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);

        let pipeline = SpritePipeline::new(&device, config.format, 1);
        let texture = SpriteTexture::from_rgba8(
            &device,
            &queue,
            &pipeline,
            TILE_PIXELS * TILE_COUNT,
            TILE_PIXELS,
            &tile_pixels(),
            wgpu::FilterMode::Nearest,
        );
        let mut ground = SpriteLayer::new(&device, &pipeline, texture.clone());
        fill_ground(&mut ground);
        let mut arrows = SpriteLayer::new(&device, &pipeline, texture);
        fill_arrows(&mut arrows);

        Ok(Self {
            window,
            surface,
            config,
            device,
            queue,
            ground,
            arrows,
        })
    }

    fn window_size(&self) -> Vec2 {
        Vec2::new(self.config.width as f32, self.config.height as f32)
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Draws a frame. Returns false if the window is hidden, in which case
    /// there is no point in asking for another frame right away.
    fn render(&mut self, camera: &Camera) -> bool {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return true;
            }
            wgpu::CurrentSurfaceTexture::Occluded => return false,
            _ => return true,
        };
        let target = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut layers: [&mut dyn Layer; 2] = [&mut self.ground, &mut self.arrows];
        for layer in &mut layers {
            layer.set_camera(&self.device, &self.queue, camera);
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            for layer in &layers {
                layer.draw(&mut pass);
            }
        }
        self.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        self.queue.present(frame);
        true
    }
}

struct App {
    graphics: Option<Graphics>,
    view: View,
    keys: HashSet<KeyCode>,
    cursor: Vec2,
    dragging: bool,
    last_frame: Instant,
}

impl App {
    /// Applies the held keys for `seconds` of time.
    fn update(&mut self, seconds: f32) {
        let held = |a: KeyCode, b: KeyCode| self.keys.contains(&a) || self.keys.contains(&b);
        let axis = |positive: bool, negative: bool| positive as i32 as f32 - negative as i32 as f32;

        let pan = Vec2::new(
            axis(
                held(KeyCode::KeyD, KeyCode::ArrowRight),
                held(KeyCode::KeyA, KeyCode::ArrowLeft),
            ),
            axis(
                held(KeyCode::KeyS, KeyCode::ArrowDown),
                held(KeyCode::KeyW, KeyCode::ArrowUp),
            ),
        )
        .normalize_or_zero();
        let turn = axis(
            self.keys.contains(&KeyCode::KeyE),
            self.keys.contains(&KeyCode::KeyQ),
        );
        let zoom = axis(
            self.keys.contains(&KeyCode::KeyX),
            self.keys.contains(&KeyCode::KeyZ),
        );

        self.view.rotation += turn * ROTATE_SPEED * seconds;
        self.view.zoom =
            (self.view.zoom * ZOOM_SPEED.powf(zoom * seconds)).clamp(MIN_ZOOM, MAX_ZOOM);
        // Pan relative to the screen, not to the world's axes.
        let step = pan * PAN_SPEED * seconds / self.view.zoom;
        self.view.center += Vec2::from_angle(self.view.rotation).rotate(step);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.graphics.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("WASD/drag: pan | Q/E: rotate | wheel/Z/X: zoom | R: reset")
            .with_inner_size(LogicalSize::new(1024.0, 768.0));
        let graphics = event_loop
            .create_window(attributes)
            .map_err(Box::<dyn Error>::from)
            .and_then(|window| pollster::block_on(Graphics::new(Arc::new(window))));
        match graphics {
            Ok(graphics) => {
                graphics.window.request_redraw();
                self.graphics = Some(graphics);
                self.last_frame = Instant::now();
            }
            Err(error) => {
                eprintln!("could not start: {error}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(graphics) = &mut self.graphics else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                graphics.resize(size.width, size.height);
                graphics.window.request_redraw();
            }
            WindowEvent::Occluded(false) => graphics.window.request_redraw(),
            WindowEvent::Focused(focused) => {
                // Key and button releases are not seen while unfocused.
                if !focused {
                    self.keys.clear();
                    self.dragging = false;
                }
                graphics.window.request_redraw();
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        ..
                    },
                ..
            } => match (code, state) {
                (KeyCode::Escape, ElementState::Pressed) => event_loop.exit(),
                (KeyCode::KeyR, ElementState::Pressed) => self.view = View::new(),
                (_, ElementState::Pressed) => {
                    self.keys.insert(code);
                }
                (_, ElementState::Released) => {
                    self.keys.remove(&code);
                }
            },
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => self.dragging = state == ElementState::Pressed,
            WindowEvent::CursorMoved { position, .. } => {
                let cursor = Vec2::new(position.x as f32, position.y as f32);
                if self.dragging {
                    let window = graphics.window_size();
                    let camera = self.view.camera(window);
                    // Keep the grabbed world point under the cursor.
                    self.view.center += camera.view_to_world(self.cursor / window)
                        - camera.view_to_world(cursor / window);
                }
                self.cursor = cursor;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(position) => position.y as f32 / 50.0,
                };
                self.view
                    .zoom_about(1.15_f32.powf(notches), self.cursor, graphics.window_size());
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                // Limit the step so that a stall does not cause a jump.
                let seconds = (now - self.last_frame).as_secs_f32().min(0.1);
                self.last_frame = now;
                self.update(seconds);

                let Some(graphics) = &mut self.graphics else {
                    return;
                };
                // Spin the arrows, to show sprite rotation.
                for sprite in graphics.arrows.sprites_mut() {
                    sprite.rotation += seconds;
                }
                let camera = self.view.camera(graphics.window_size());
                if graphics.render(&camera) {
                    graphics.window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = App {
        graphics: None,
        view: View::new(),
        keys: HashSet::new(),
        cursor: Vec2::ZERO,
        dragging: false,
        last_frame: Instant::now(),
    };
    EventLoop::new()?.run_app(&mut app)?;
    Ok(())
}
