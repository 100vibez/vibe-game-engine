// No light in the air: the version "none" of the slot `lit_air`. The volume of the air of the
// sky, when there is one, has a texture of its own.

@group(6) @binding(10) var air_volume: texture_3d<f32>;
@group(6) @binding(11) var air_sampler: sampler;

fn air_volume_size() -> vec3<f32> {
    return vec3<f32>(textureDimensions(air_volume));
}
