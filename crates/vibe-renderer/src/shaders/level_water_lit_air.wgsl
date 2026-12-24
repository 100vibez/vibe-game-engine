// The light in the air before level water (ADR-0174), in one texture with the air of the sky.
// Defines `light_in_air`, which level_water.wgsl calls.
@group(0) @binding(8) var air_volume: texture_3d<f32>;
@group(0) @binding(9) var air_sampler: sampler;
@group(0) @binding(10) var<uniform> lit_air: LitAir;
fn air_volume_size() -> vec3f {
    return lit_air.sky_air.xyz;
}
fn light_in_air(p: vec3f) -> vec3f {
    let clip = camera.main * vec4f(p, 1.);
    let uv = clip.xy / max(clip.w, 1e-6) * vec2f(0.5, -0.5) + 0.5;
    return lit_air_before(uv, length(p - eye_of(p)));
}
