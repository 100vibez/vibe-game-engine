// Finds how far each column of the light in the air can be seen (ADR-0190): to the farthest
// surface in its part of the picture. Joined with lit_air_ray.wgsl.

// NOTE: must match CameraUniformPbr in uniforms.rs.
struct CameraUniform {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    inverse_view_proj: mat4x4<f32>,
    exposure: vec4<f32>,
}

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(0) @binding(1) var depth_map: texture_depth_2d;
@group(0) @binding(2) var seen_out: texture_storage_2d<r32float, write>;
@group(0) @binding(3) var depth_sampler: sampler;

// Where only the sky is seen, all of the air is.
const NO_END: f32 = 1e30;

/// The farthest depth in the pixels `first` to `end`, four at a time.
fn farthest_depth(first: vec2<u32>, end: vec2<u32>, size: vec2<f32>) -> f32 {
    var farthest = vec4<f32>(0.0);
    for (var y = first.y; y < end.y; y += 2u) {
        for (var x = first.x; x < end.x; x += 2u) {
            // The corner between the four pixels
            let corner = (vec2<f32>(vec2<u32>(x, y)) + 1.0) / size;
            farthest = max(farthest, textureGather(depth_map, depth_sampler, corner));
        }
    }
    let two = max(farthest.xy, farthest.zw);
    return max(two.x, two.y);
}

/// Metres along the ray through a place of the picture to a depth.
fn way_to(uv: vec2<f32>, depth: f32) -> f32 {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let place = camera.inverse_view_proj * vec4<f32>(ndc, depth, 1.0);
    return length(place.xyz / place.w - air_ray(uv).start);
}

@compute @workgroup_size(8, 8, 1)
fn find_seen(@builtin(global_invocation_id) id: vec3<u32>) {
    let cells = textureDimensions(seen_out);
    if any(id.xy >= cells) {
        return;
    }
    let size = vec2<f32>(textureDimensions(depth_map));
    let low = vec2<f32>(id.xy) / vec2<f32>(cells);
    let high = vec2<f32>(id.xy + 1u) / vec2<f32>(cells);
    let first = vec2<u32>(floor(low * size));
    let end = vec2<u32>(min(ceil(high * size), size));
    let depth = farthest_depth(first, end, size);
    var seen = NO_END;
    if depth < 1.0 {
        // A plane of one depth is farthest at a corner.
        let sides = max(way_to(low, depth), way_to(high, depth));
        seen = max(sides, max(way_to(vec2<f32>(low.x, high.y), depth), way_to(vec2<f32>(high.x, low.y), depth)));
    }
    textureStore(seen_out, id.xy, vec4<f32>(seen, 0.0, 0.0, 0.0));
}
