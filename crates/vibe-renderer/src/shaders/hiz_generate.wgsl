// Hierarchical-Z (HiZ) pyramid generation compute shader.
//
// This shader generates a single mip level of the HiZ pyramid by taking
// the minimum depth of each 2x2 block from the source mip level.
//
// For mip 0, the source is the depth buffer.
// For mip N (N > 0), the source is mip N-1.

struct HizParams {
    src_mip_level: u32,
    dst_width: u32,
    dst_height: u32,
    _padding: u32,
}

@group(0) @binding(0) var src_texture: texture_2d<f32>;
@group(1) @binding(0) var dst_texture: texture_storage_2d<rgba16float, write>;
@group(2) @binding(0) var<uniform> params: HizParams;

// Sample depth, returning max value for out-of-bounds coordinates
fn sample_depth(coord: vec2<i32>, src_size: vec2<i32>) -> f32 {
    if (coord.x < 0 || coord.y < 0 || coord.x >= src_size.x || coord.y >= src_size.y) {
        // Return max depth for out-of-bounds (conservative for min reduction)
        return 1.0;
    }
    return textureLoad(src_texture, coord, i32(params.src_mip_level)).r;
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let dst_coord = vec2<i32>(global_id.xy);

    // Early out if outside destination dimensions
    if (u32(dst_coord.x) >= params.dst_width || u32(dst_coord.y) >= params.dst_height) {
        return;
    }

    // Calculate source dimensions (2x destination, clamped to actual texture size)
    let src_dims = textureDimensions(src_texture, i32(params.src_mip_level));
    let src_size = vec2<i32>(i32(src_dims.x), i32(src_dims.y));

    // Sample 2x2 block from source
    let base_coord = dst_coord * 2;

    let d00 = sample_depth(base_coord + vec2(0, 0), src_size);
    let d10 = sample_depth(base_coord + vec2(1, 0), src_size);
    let d01 = sample_depth(base_coord + vec2(0, 1), src_size);
    let d11 = sample_depth(base_coord + vec2(1, 1), src_size);

    // Take minimum depth (closest to camera in typical reversed-Z)
    // For standard depth buffer (0=near, 1=far), min gives closest geometry
    let min_depth = min(min(d00, d10), min(d01, d11));

    // Write to destination mip
    textureStore(dst_texture, dst_coord, vec4(min_depth, 0.0, 0.0, 1.0));
}
