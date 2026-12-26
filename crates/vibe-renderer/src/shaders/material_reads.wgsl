// How the maps of a material are read: once, at the coordinates of the pixel. The other version
// is `material_reads_varied.wgsl`. Both need the camera, whose fourth component is the bias of
// the mipmaps.

// Called once for a pixel, before anything is read.
fn place_reads(uv: vec2<f32>) {}

fn read_map(map: texture_2d<f32>, map_sampler: sampler, uv: vec2<f32>) -> vec4<f32> {
    return textureSampleBias(map, map_sampler, uv, camera.camera_position.w);
}

// Across and up of the normal in a normal map, from -1 to 1. Its Z is not stored, because the
// length is always 1.
fn read_normal(map: texture_2d<f32>, map_sampler: sampler, uv: vec2<f32>) -> vec2<f32> {
    return textureSampleBias(map, map_sampler, uv, camera.camera_position.w).xy * 2.0 - 1.0;
}
