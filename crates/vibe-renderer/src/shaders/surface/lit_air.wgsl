// The light in the air (ADR-0174), in one texture with the air of the sky. One version of the
// slot `lit_air`. Defines `light_in_air`, which the shared part calls.

@group(6) @binding(10) var air_volume: texture_3d<f32>;
@group(6) @binding(11) var air_sampler: sampler;
@group(6) @binding(18) var<uniform> lit_air: LitAir;

fn air_volume_size() -> vec3<f32> {
    return lit_air.sky_air.xyz;
}

/// The light in the air between the camera and a place of the world.
fn light_in_air(position: vec3<f32>) -> vec3<f32> {
    let clip = camera.view_proj * vec4<f32>(position, 1.0);
    let ndc = clip.xy / max(clip.w, 1e-6);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    return lit_air_before(uv, length(position - eye_of(position)));
}
