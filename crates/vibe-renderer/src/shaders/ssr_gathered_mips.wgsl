// The smaller sizes of the picture of what the reflections' rays brought back
// (REQ-RND-153, #1318).
//
// Each pixel of a size is the mean of the four pixels of the size before it that it covers,
// and of nothing beside them: the same four that a pixel of the depth pyramid has the
// nearest depth of. Every size is exactly half of the one before (`sizes` in
// `ssr/gathered.rs`). So the resolve can tell from that depth whether a pixel of any size
// holds rays of a body that stands in front of the surface it reads for, and leave it out.
// A wider filter, as the copy of the scene has (`ssr_scene_mips.wgsl`), would carry those
// rays into the pixels around.

@group(0) @binding(0) var larger_light: texture_2d<f32>;
@group(0) @binding(1) var larger_reach: texture_2d<f32>;

struct Smaller {
    @location(0) light: vec4<f32>,
    @location(1) reach: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vertex_index << 1u) & 2u);
    let y = f32(vertex_index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}

/// The mean of the four pixels of `larger` that the pixel `place` of the next size covers.
fn smaller(larger: texture_2d<f32>, place: vec2<i32>) -> vec4<f32> {
    let first = place * 2;
    return 0.25 * (textureLoad(larger, first, 0)
        + textureLoad(larger, first + vec2<i32>(1, 0), 0)
        + textureLoad(larger, first + vec2<i32>(0, 1), 0)
        + textureLoad(larger, first + vec2<i32>(1, 1), 0));
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> Smaller {
    let place = vec2<i32>(position.xy);
    return Smaller(smaller(larger_light, place), smaller(larger_reach, place).xy);
}
