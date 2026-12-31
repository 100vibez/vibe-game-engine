// What the rays of the reflections on the screen brought back, as a picture of its own
// (REQ-RND-153, #1318).
//
// One pixel for each ray. The search answers hit or no hit along the mirror direction of
// one normal, so the border between a reflection from the screen and the reflection of the
// sky was one or two pixels wide on every surface, while the lobe of a rough surface is tens
// of pixels wide there. This picture gets smaller sizes (`ssr_gathered_mips.wgsl`); the
// resolve reads the size whose pixels are as wide as the cone, and so the mean of the rays
// across the cone: on a flat surface the ray of a neighbour is the pixel's own ray turned by
// a small angle.
//
// Everything is multiplied by the confidence of the ray, so that a smaller size holds how
// much of its area was hit and what the hits brought. `ssr_cone.wgsl` is joined before this
// file.
//
// A pixel of a smaller size is the mean of the rays that it covers, whatever they left from.
// So the picture also holds between which distances from the camera they left: the resolve
// reads a pixel only for a surface that both lie in.

struct GatherParams {
    screen_size: vec2<f32>,
    // Which pixel of a block was traced, when there is one ray for several.
    traced_pixel: vec2<u32>,
    // The depth of a pixel `d` is `(x * d + y) / (z * d + w)` in view space: those four
    // numbers of the inverse of the projection.
    to_view: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: GatherParams;
@group(0) @binding(1) var ssr_hit_uv: texture_2d<f32>;
@group(0) @binding(2) var ssr_mask: texture_2d<f32>;
@group(0) @binding(3) var gbuffer_roughness: texture_2d<f32>;
@group(0) @binding(4) var scene_color: texture_2d<f32>;
@group(0) @binding(5) var scene_sampler: sampler;
@group(0) @binding(6) var scene_depth: texture_depth_2d;

struct Gathered {
    // The light that the ray brought back times its confidence, and the confidence.
    @location(0) light: vec4<f32>,
    // The length of the ray on the screen in pixels times its confidence, and 1 where a
    // ray was sent and has an answer: the sky and surfaces over the limit of roughness send
    // none, and a ray that a near body hides to its end has no answer. Then how
    // far from the camera the ray left, 0 where none was sent, and how far the nearest of
    // what the pixel covers is.
    @location(1) reach: vec4<f32>,
}

// How far from the camera is written for where there is nothing: more than any scene is
// deep, and still a number of 16 bits.
const NOTHING: f32 = 60000.0;

/// How far from the camera a depth of the picture is, in metres.
fn distance_of(depth: f32) -> f32 {
    let view = (params.to_view.x * depth + params.to_view.y)
        / (params.to_view.z * depth + params.to_view.w);
    return min(abs(view), NOTHING);
}

/// The nearest depth of the pixels that a ray stands for: `block` of them each way, from
/// `first`.
fn nearest_depth(first: vec2<i32>, block: vec2<i32>, full_size: vec2<i32>) -> f32 {
    var nearest = 1.0;
    for (var y = 0; y < block.y; y = y + 1) {
        for (var x = 0; x < block.x; x = x + 1) {
            let pixel = min(first + vec2<i32>(x, y), full_size - 1);
            nearest = min(nearest, textureLoad(scene_depth, pixel, 0));
        }
    }
    return nearest;
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vertex_index << 1u) & 2u);
    let y = f32(vertex_index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> Gathered {
    let ray = vec2<i32>(position.xy);
    // The picture is larger than the rays: see `sizes` in `ssr/gathered.rs`.
    if any(ray >= vec2<i32>(textureDimensions(ssr_mask))) {
        return Gathered(vec4<f32>(0.0), vec4<f32>(0.0, 0.0, 0.0, NOTHING));
    }
    let full_size = vec2<i32>(textureDimensions(gbuffer_roughness));
    let block = full_size / vec2<i32>(textureDimensions(ssr_mask));
    let place = min(ray * block + vec2<i32>(params.traced_pixel), full_size - 1);
    let mask = textureLoad(ssr_mask, ray, 0);
    // The search writes an alpha of one for every ray that has an answer.
    let nearest = distance_of(nearest_depth(ray * block, block, full_size));
    var gathered = Gathered(vec4<f32>(0.0), vec4<f32>(0.0, mask.a, 0.0, nearest));
    if mask.a > 0.0 {
        gathered.reach.z = distance_of(textureLoad(scene_depth, place, 0));
    }
    let confidence = mask.r;
    if confidence <= 0.0 {
        return gathered;
    }
    // The roughness of what mirrors there: the surface, or its clear coat. The normal is
    // not needed here.
    let roughness = mirror_of(vec4<f32>(0.0), textureLoad(gbuffer_roughness, place, 0)).z;
    let hit_uv = textureLoad(ssr_hit_uv, ray, 0).xy;
    let travelled = distance(hit_uv * params.screen_size, vec2<f32>(place) + 0.5);
    // The light at the hit, a part of the cone wide: the smaller sizes of this picture
    // give the rest.
    let width = width_at(hit_uv, travelled * cone_spread(roughness) * IN_THE_SCENE);
    let last = f32(textureNumLevels(scene_color) - 1u);
    let level = clamp(size_as_wide_as(width), 0.0, last);
    let light = textureSampleLevel(scene_color, scene_sampler, hit_uv, level).rgb;
    gathered.light = vec4<f32>(light * confidence, confidence);
    gathered.reach.x = travelled * confidence;
    return gathered;
}
