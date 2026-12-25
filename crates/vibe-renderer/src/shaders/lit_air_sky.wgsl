// The light in the air before the sky (ADR-0174). Defines `light_in_air`, which skybox.wgsl
// calls with a place of the picture, from -1 to 1, on the far plane.

@group(0) @binding(6) var air_volume: texture_3d<f32>;
@group(0) @binding(7) var air_sampler: sampler;
@group(0) @binding(8) var<uniform> lit_air: LitAir;

fn light_in_air(place: vec3<f32>) -> vec3<f32> {
    let far = skybox.inv_view_proj * vec4<f32>(place, 1.0);
    let way = far.xyz / far.w - skybox.camera_position.xyz;
    return lit_air_before(place.xy * vec2<f32>(0.5, -0.5) + 0.5, way);
}
