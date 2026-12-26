// How the maps of a material that hides their repeats are read (REQ-RND-085, ADR-0192): a grid
// of triangles lies over the surface, each corner has its own offset into the maps, and a pixel
// mixes what the three corners around it show. All maps share the offsets and the weights. The
// other version is `material_reads.wgsl`.

// Triangles along one repeat of the maps: 2 * sqrt(3).
const CORNERS_PER_REPEAT: f32 = 3.4641016;
// A corner that would give less than this is not read.
const LEAST_WEIGHT: f32 = 0.015625;
// A normal lies at least this much above the surface, so that its slope is finite.
const LEAST_HEIGHT: f32 = 0.001;

struct Reads {
    // The offsets of the three corners, and how much each gives. A weight of 0 is not read.
    offsets: array<vec2<f32>, 3>,
    weights: vec3<f32>,
    // How the coordinates grow from pixel to pixel. They are taken before the offsets, which jump
    // from triangle to triangle, and hold the bias of the mipmaps.
    across: vec2<f32>,
    down: vec2<f32>,
}
var<private> reads: Reads;

// An offset into the maps for a corner of the grid, from 0 to 1.
fn corner_offset(corner: vec2<i32>) -> vec2<f32> {
    var v = bitcast<vec2<u32>>(corner) * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    // 16 bits are exact in a float, and more than the texels of a map.
    return vec2<f32>(v >> vec2<u32>(16u)) / 65536.0;
}

// Called once for a pixel, before anything is read.
fn place_reads(uv: vec2<f32>) {
    let bias = exp2(camera.camera_position.w);
    reads.across = dpdx(uv) * bias;
    reads.down = dpdy(uv) * bias;

    // The grid is made of squares that are cut along a diagonal and leaned over.
    let at = uv * CORNERS_PER_REPEAT;
    let leaned = vec2<f32>(at.x - 0.57735027 * at.y, 1.1547005 * at.y);
    let square = vec2<i32>(floor(leaned));
    let within = fract(leaned);
    let far = within.x + within.y > 1.0;
    let near_weights = vec3<f32>(1.0 - within.x - within.y, within.x, within.y);
    let far_weights = vec3<f32>(within.x + within.y - 1.0, 1.0 - within.y, 1.0 - within.x);
    let first = square + select(vec2<i32>(0), vec2<i32>(1), far);
    // Both triangles of a square share the two corners on its diagonal.
    let second = square + vec2<i32>(1, 0);
    let third = square + vec2<i32>(0, 1);
    reads.offsets = array<vec2<f32>, 3>(
        corner_offset(first),
        corner_offset(second),
        corner_offset(third),
    );

    // The eighth power keeps the zones narrow where the copies overlap, and with them the contrast.
    var weights = max(select(near_weights, far_weights, far), vec3<f32>(0.0));
    weights *= weights;
    weights *= weights;
    weights *= weights;
    weights /= weights.x + weights.y + weights.z;
    // Taken off and not cut, so that a copy ends with a weight of 0 and leaves no line.
    weights = max(weights - vec3<f32>(LEAST_WEIGHT), vec3<f32>(0.0));
    reads.weights = weights / (weights.x + weights.y + weights.z);
}

fn read_map(map: texture_2d<f32>, map_sampler: sampler, uv: vec2<f32>) -> vec4<f32> {
    var mixed = vec4<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        if reads.weights[i] > 0.0 {
            let at = uv + reads.offsets[i];
            mixed += textureSampleGrad(map, map_sampler, at, reads.across, reads.down) * reads.weights[i];
        }
    }
    return mixed;
}

// Across and up of the normal, from -1 to 1. Normals are mixed as slopes: a bump keeps its
// height where a flat copy lies over it. `flags` are the texture flags of the object, which
// say what the map holds (`normal_xy` in `texture_mapping.wgsl`).
fn read_normal(map: texture_2d<f32>, map_sampler: sampler, uv: vec2<f32>, flags: u32) -> vec2<f32> {
    var slope = vec2<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        if reads.weights[i] > 0.0 {
            let at = uv + reads.offsets[i];
            let stored = textureSampleGrad(map, map_sampler, at, reads.across, reads.down).xy;
            let normal = normal_xy(stored, flags);
            let height = sqrt(max(1.0 - dot(normal, normal), 0.0));
            slope += normal / max(height, LEAST_HEIGHT) * reads.weights[i];
        }
    }
    return slope / sqrt(1.0 + dot(slope, slope));
}
