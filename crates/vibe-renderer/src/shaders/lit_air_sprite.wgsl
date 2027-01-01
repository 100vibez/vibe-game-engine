// The light in the air for sprites (ADR-0174). Defines `light_in_air`, which sprite.wgsl calls.

@group(0) @binding(5) var air_volume: texture_3d<f32>;
@group(0) @binding(6) var air_sampler: sampler;
@group(0) @binding(7) var<uniform> lit_air: LitAir;

/// The light in the air between the camera and a place of the world.
fn light_in_air(position: vec3<f32>) -> vec3<f32> {
    let clip = clip_of_place(views.projection, views.view, views.camera_position.xyz, position);
    let ndc = clip.xy / max(clip.w, 1e-6);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    return lit_air_before(uv, position - eye_of(position));
}
