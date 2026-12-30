use crate::Camera;

/// One layer of a 2D map.
///
/// Anything else a layer needs, such as the target texture format, sample
/// count, textures or map data, is supplied through its own constructor and
/// methods.
///
/// The trait is object safe, so different kinds of layer can be kept together
/// in a `Vec<Box<dyn Layer>>`.
pub trait Layer {
    /// Sets the view used by following calls to [`draw`](Layer::draw).
    ///
    /// Call this outside of a render pass. It is the place to upload uniforms,
    /// work out what is visible and create or grow GPU buffers. Call it every
    /// frame, even if the camera did not move, so that layers can also upload
    /// changes to their own contents here.
    ///
    /// Note that `queue.write_buffer` takes effect at the next submit, before
    /// any of that submit's commands. To draw one layer with two cameras (for
    /// split screen), submit between them or use a separate layer instance or
    /// buffer for each view.
    fn set_camera(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, camera: &Camera);

    /// Records the layer's draw calls.
    ///
    /// The camera's view fills the pass's current viewport. A layer should set
    /// its own pipeline and bind groups and assume nothing left by earlier
    /// layers. It should not change the viewport. If it changes the scissor
    /// rectangle, it must restore it.
    ///
    /// Layers are drawn back to front, so a layer that has transparent parts
    /// needs blending enabled in its pipeline.
    ///
    /// Before the first [`set_camera`](Layer::set_camera), a layer should draw
    /// nothing.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>);
}
