// No light in the air before level water: the air of the sky has a texture of its own.
@group(0) @binding(8) var air_volume: texture_3d<f32>;
@group(0) @binding(9) var air_sampler: sampler;
fn air_volume_size() -> vec3f {
    return vec3f(textureDimensions(air_volume));
}
fn light_in_air(p: vec3f) -> vec3f {
    return vec3f(0.);
}
