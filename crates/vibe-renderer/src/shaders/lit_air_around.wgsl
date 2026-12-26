// The light around the air as `lit_air_probes.wgsl` found it. For lit_air.wgsl.

@group(0) @binding(12) var air_around: texture_3d<f32>;

/// What the light around the air has more than that of the open sky, in a cell of the volume.
fn around_air(cell: vec3<u32>) -> vec3<f32> {
    return textureLoad(air_around, cell, 0).rgb;
}
