struct Camera {
    world_to_clip: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var atlas: texture_2d<f32>;
@group(1) @binding(1) var atlas_sampler: sampler;

struct Instance {
    @location(0) position: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) origin: vec2<f32>,
    @location(3) rotation: vec2<f32>,
    @location(4) uv_start: vec2<f32>,
    @location(5) uv_end: vec2<f32>,
    @location(6) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    // Texture positions are in texels.
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) uv_min: vec2<f32>,
    @location(2) @interpolate(flat) uv_max: vec2<f32>,
    @location(3) color: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, instance: Instance) -> VertexOutput {
    // Triangle strip: top left, top right, bottom left, bottom right.
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let local = (corner - instance.origin) * instance.size;
    let c = instance.rotation.x;
    let s = instance.rotation.y;
    let world = instance.position
        + vec2<f32>(c * local.x - s * local.y, s * local.x + c * local.y);

    // Keep samples half a texel inside the source rectangle, so that
    // neighboring images in the atlas never bleed in.
    let low = min(instance.uv_start, instance.uv_end) + 0.5;
    let high = max(instance.uv_start, instance.uv_end) - 0.5;

    var out: VertexOutput;
    out.clip = camera.world_to_clip * vec4<f32>(world, 0.0, 1.0);
    out.uv = mix(instance.uv_start, instance.uv_end, corner);
    out.uv_min = low;
    out.uv_max = max(low, high);
    out.color = instance.color;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = clamp(in.uv, in.uv_min, in.uv_max);
    let uv = texel / vec2<f32>(textureDimensions(atlas));
    return textureSampleLevel(atlas, atlas_sampler, uv, 0.0) * in.color;
}
