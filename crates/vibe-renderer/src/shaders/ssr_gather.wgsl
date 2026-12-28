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

struct GatherParams {
    screen_size: vec2<f32>,
    // Which pixel of a block was traced, when there is one ray for several.
    traced_pixel: vec2<u32>,
}

@group(0) @binding(0) var<uniform> params: GatherParams;
@group(0) @binding(1) var ssr_hit_uv: texture_2d<f32>;
@group(0) @binding(2) var ssr_mask: texture_2d<f32>;
@group(0) @binding(3) var gbuffer_roughness: texture_2d<f32>;
@group(0) @binding(4) var scene_color: texture_2d<f32>;
@group(0) @binding(5) var scene_sampler: sampler;

struct Gathered {
    // The light that the ray brought back times its confidence, and the confidence.
    @location(0) light: vec4<f32>,
    // The length of the ray on the screen in pixels times its confidence, and 1 where a
    // ray was sent: the sky and surfaces over the limit of roughness send none.
    @location(1) reach: vec2<f32>,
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
        return Gathered(vec4<f32>(0.0), vec2<f32>(0.0));
    }
    let mask = textureLoad(ssr_mask, ray, 0);
    // The search writes an alpha of one for every ray that it sent.
    var gathered = Gathered(vec4<f32>(0.0), vec2<f32>(0.0, mask.a));
    let confidence = mask.r;
    if confidence <= 0.0 {
        return gathered;
    }
    let full_size = vec2<i32>(textureDimensions(gbuffer_roughness));
    let block = full_size / vec2<i32>(textureDimensions(ssr_mask));
    let place = min(ray * block + vec2<i32>(params.traced_pixel), full_size - 1);
    // The roughness of what mirrors there: the surface, or its clear coat. The normal is
    // not needed here.
    let roughness = mirror_of(vec4<f32>(0.0), textureLoad(gbuffer_roughness, place, 0)).z;
    let hit_uv = textureLoad(ssr_hit_uv, ray, 0).xy;
    let travelled = distance(hit_uv * params.screen_size, vec2<f32>(place) + 0.5);
    // The light at the hit, a part of the cone wide: the smaller sizes of this picture
    // give the rest.
    let width = travelled * cone_spread(roughness) * IN_THE_SCENE;
    let last = f32(textureNumLevels(scene_color) - 1u);
    let level = clamp(size_as_wide_as(width), 0.0, last);
    let light = textureSampleLevel(scene_color, scene_sampler, hit_uv, level).rgb;
    gathered.light = vec4<f32>(light * confidence, confidence);
    gathered.reach.x = travelled * confidence;
    return gathered;
}
