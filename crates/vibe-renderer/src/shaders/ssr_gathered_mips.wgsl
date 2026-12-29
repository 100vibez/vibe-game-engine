// The smaller sizes of the picture of what the reflections' rays brought back
// (REQ-RND-153, #1318).
//
// Each pixel of a size is the mean of the four pixels of the size before it that it covers,
// and of nothing beside them: every size is exactly half of the one before (`sizes` in
// `ssr/gathered.rs`). With the mean it keeps the farthest distance from the camera at which
// one of its rays left, and the nearest distance of anything that it covers. So the resolve
// can tell whether a pixel of any size holds rays of a body in front of the surface that it
// reads for, or of one behind it, and leave it out. A wider filter, as the copy of the
// scene has (`ssr_scene_mips.wgsl`), would carry those rays into the pixels around.

@group(0) @binding(0) var larger_light: texture_2d<f32>;
@group(0) @binding(1) var larger_reach: texture_2d<f32>;

struct Smaller {
    @location(0) light: vec4<f32>,
    @location(1) reach: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vertex_index << 1u) & 2u);
    let y = f32(vertex_index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}

/// The four pixels of `larger` that the pixel `place` of the next size covers.
fn covered(larger: texture_2d<f32>, place: vec2<i32>) -> array<vec4<f32>, 4> {
    let first = place * 2;
    return array<vec4<f32>, 4>(
        textureLoad(larger, first, 0),
        textureLoad(larger, first + vec2<i32>(1, 0), 0),
        textureLoad(larger, first + vec2<i32>(0, 1), 0),
        textureLoad(larger, first + vec2<i32>(1, 1), 0),
    );
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> Smaller {
    let place = vec2<i32>(position.xy);
    let light = covered(larger_light, place);
    let reach = covered(larger_reach, place);
    let mean = 0.25 * (reach[0] + reach[1] + reach[2] + reach[3]);
    // The farthest that sent a ray, and the nearest of all.
    let farthest = max(max(reach[0].z, reach[1].z), max(reach[2].z, reach[3].z));
    let nearest = min(min(reach[0].w, reach[1].w), min(reach[2].w, reach[3].w));
    return Smaller(
        0.25 * (light[0] + light[1] + light[2] + light[3]),
        vec4<f32>(mean.xy, farthest, nearest),
    );
}
