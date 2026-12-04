// Draws the sky behind everything.

struct SkyboxUniform {
    inv_view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    // x: 1 to show the sky, 0 for black
    params: vec4<f32>,
}

@group(0) @binding(0) var<uniform> skybox: SkyboxUniform;
@group(0) @binding(1) var sky: texture_cube<f32>;
@group(0) @binding(2) var sky_sampler: sampler;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) place: vec2<f32>,
}

/// One triangle that covers the screen, at the largest depth.
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    let place = vec2<f32>(f32(i32(index) / 2) * 4.0 - 1.0, f32(i32(index) % 2) * 4.0 - 1.0);
    return VertexOutput(vec4<f32>(place, 1.0, 1.0), place);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let far = skybox.inv_view_proj * vec4<f32>(in.place, 1.0, 1.0);
    let direction = far.xyz / far.w - skybox.camera_position.xyz;
    let light = textureSampleLevel(sky, sky_sampler, direction, 0.0).rgb;
    return vec4<f32>(light * skybox.params.x, 1.0);
}
