// Screen-Space Reflections - Resolve Pass Shader
//
// Replaces the sky reflection already in the scene colour with what the ray
// hit, weighted by how much the surface reflects. Where no ray hits, the scene
// keeps its sky reflection. Inside the box of a reflection probe, that reflection
// shows what the probe saw (ADR-0095); `reflection_probes.wgsl` is joined after
// this file, and `ssr_cone.wgsl` before it.
//
// The border between a reflection from the screen and the reflection of the sky is as wide
// as the cone of the surface's lobe (REQ-RND-153): what the rays brought back has a picture
// of its own with smaller sizes (`ssr_gather.wgsl`), and a rough surface reads the size
// whose pixels are as wide as its cone.

// ============================================================================
// Uniform Structures
// ============================================================================

struct ResolveParams {
    inv_projection: mat4x4<f32>,
    inv_view: mat4x4<f32>,
    screen_size: vec2<f32>,
    inv_screen_size: vec2<f32>,
    max_roughness_mip: f32,
    ssr_enabled: u32,
    debug_mode: u32,
    // Not 0 where the reflections have their picture with smaller sizes.
    cone_borders: u32,
    // Which pixel of a block was traced, when there is one ray for several.
    traced_pixel: vec2<u32>,
    // The roughness above which the search sends no ray.
    roughness_limit: f32,
    _padding: u32,
}

// ============================================================================
// Bindings
// ============================================================================

@group(0) @binding(0) var<uniform> params: ResolveParams;

// SSR results
@group(1) @binding(0) var ssr_hit_uv: texture_2d<f32>;
@group(1) @binding(1) var ssr_mask: texture_2d<f32>;
@group(1) @binding(2) var ssr_sampler: sampler;

// Scene color for reflection sampling
@group(2) @binding(0) var scene_color: texture_2d<f32>;
@group(2) @binding(1) var scene_sampler: sampler;

// GBuffer for roughness and normal
@group(3) @binding(0) var gbuffer_roughness: texture_2d<f32>;
@group(3) @binding(1) var gbuffer_normal: texture_2d<f32>;
@group(3) @binding(2) var gbuffer_sampler: sampler;

// IBL fallback
@group(4) @binding(0) var ibl_prefilter: texture_cube<f32>;
@group(4) @binding(1) var ibl_sampler: sampler;
// The reflection probes, which the surfaces mirrored where they cover the sky, and the depth
// that tells where a pixel is. Without probes, their number is 0.
@group(4) @binding(2) var<uniform> reflection_probes: ReflectionProbes;
@group(4) @binding(3) var reflection_maps: texture_cube_array<f32>;
@group(4) @binding(4) var reflection_sampler: sampler;
@group(4) @binding(5) var scene_depth: texture_depth_2d;

// What the rays brought back, with smaller sizes (`ssr_gather.wgsl`): light times
// confidence and confidence; the length of a ray on the screen times its confidence and
// where a ray was sent. And the pyramid of depth, whose sizes hold the nearest depth.
@group(5) @binding(0) var gathered_light: texture_2d<f32>;
@group(5) @binding(1) var gathered_reach: texture_2d<f32>;
@group(5) @binding(2) var gathered_sampler: sampler;
@group(5) @binding(3) var depth_pyramid: texture_2d<f32>;

// ============================================================================
// Vertex Shader (Full-screen quad)
// ============================================================================

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;

    // Full-screen triangle
    let x = f32((vertex_index << 1u) & 2u);
    let y = f32(vertex_index & 2u);

    out.position = vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, 1.0 - y);

    return out;
}

// ============================================================================
// Fragment Shader
// ============================================================================

/// The light that a ray from `origin` brought back from `hit_uv`: the scene around the hit, as
/// wide as the cone of the surface's lobe is there (#1030). Half of a GGX lobe's light has its
/// half vector within `atan(alpha)` of the normal, so the reflected direction is within twice
/// that angle; the cone's width on the screen grows with the length of the ray there. The
/// size of the copy whose pixels are that wide is read, between two sizes (cone-traced
/// reflections, Uludag 2014). A mirror reads the full size.
fn sample_reflection(hit_uv: vec2<f32>, origin: vec2<f32>, roughness: f32) -> vec3<f32> {
    let travelled = distance(hit_uv * params.screen_size, origin * params.screen_size);
    let last = f32(textureNumLevels(scene_color) - 1u);
    let level = clamp(size_as_wide_as(travelled * cone_spread(roughness)), 0.0, last);
    return textureSampleLevel(scene_color, scene_sampler, hit_uv, level).rgb;
}

/// Returns how much of the reflected light reaches the camera.
///
/// Analytic fit of the BRDF lookup table the opaque pass uses, by Karis.
fn environment_brdf(f0: vec3<f32>, roughness: f32, n_dot_v: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a = min(r.x * r.x, exp2(-9.28 * n_dot_v)) * r.x + r.y;
    let scale_bias = vec2<f32>(-1.04, 1.04) * a + r.zw;
    return f0 * scale_bias.x + scale_bias.y;
}

/// Folds a place on a square back to a direction (octahedral map).
fn oct_decode(place: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(place, 1.0 - abs(place.x) - abs(place.y));
    if v.z < 0.0 {
        let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), v.xy >= vec2<f32>(0.0));
        v = vec3<f32>((1.0 - abs(v.yx)) * signs, v.z);
    }
    return normalize(v);
}

/// The place of a pixel in the world.
fn world_place(uv: vec2<f32>, pixel: vec2<i32>) -> vec3<f32> {
    let depth = textureLoad(scene_depth, pixel, 0);
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let view = params.inv_projection * ndc;
    return (params.inv_view * vec4<f32>(view.xyz / view.w, 1.0)).xyz;
}

/// A place in view space, from where it is in the picture and its depth. The fourth number
/// is the one that the place was divided by.
fn view_place(uv: vec2<f32>, depth: f32) -> vec4<f32> {
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let view = params.inv_projection * ndc;
    return vec4<f32>(view.xyz / view.w, view.w);
}

/// Returns the view-space direction from the camera through a pixel.
fn view_ray(uv: vec2<f32>) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = params.inv_projection * vec4<f32>(ndc, 0.0, 1.0);
    let far = params.inv_projection * vec4<f32>(ndc, 1.0, 1.0);
    return normalize(far.xyz / far.w - near.xyz / near.w);
}

struct Reflection {
    // Light from what the rays hit, times the confidence.
    light: vec3<f32>,
    confidence: f32,
}

/// The rays around a pixel.
struct Rays {
    // The first of the two in each direction between which the pixel is.
    first: vec2<i32>,
    // Pixels for one ray, in each direction.
    block: vec2<i32>,
    confidences: vec4<f32>,
}

fn find_rays(pixel: vec2<i32>) -> Rays {
    let traced_size = vec2<i32>(textureDimensions(ssr_mask));
    var rays: Rays;
    rays.block = vec2<i32>(textureDimensions(gbuffer_normal)) / traced_size;
    if all(rays.block == vec2<i32>(1)) {
        rays.first = pixel;
        rays.confidences = vec4<f32>(textureLoad(ssr_mask, pixel, 0).r, 0.0, 0.0, 0.0);
        return rays;
    }
    // The size of a block is added so that nothing is below zero, where a division rounds
    // towards zero.
    rays.first = (pixel - vec2<i32>(params.traced_pixel) + rays.block) / rays.block - 1;
    let corner = vec2<f32>(rays.first + 1) / vec2<f32>(traced_size);
    let found = textureGather(0, ssr_mask, ssr_sampler, corner);
    // From the order of the function, which begins at the bottom left, to rows from the top.
    rays.confidences = found.wzxy;
    return rays;
}

/// Mixes what the closest rays have hit.
///
/// With one ray for four pixels, a pixel takes the rays around it that left from a surface
/// like its own. The places that they hit are never mixed, only the light from there, since
/// between two objects there is something else.
fn mix_hits(rays: Rays, pixel: vec2<i32>, normal: vec3<f32>, roughness: f32) -> Reflection {
    let last_ray = vec2<i32>(textureDimensions(ssr_mask)) - 1;
    let last_pixel = vec2<i32>(textureDimensions(gbuffer_normal)) - 1;
    let count = select(4, 1, all(rays.block == vec2<i32>(1)));
    var confidences = rays.confidences;
    var result = Reflection(vec3<f32>(0.0), 0.0);
    var weights = 0.0;
    for (var i = 0; i < count; i = i + 1) {
        let ray = clamp(rays.first + vec2<i32>(i & 1, i >> 1u), vec2<i32>(0), last_ray);
        let place = min(ray * rays.block + vec2<i32>(params.traced_pixel), last_pixel);
        let away = abs(vec2<f32>(place - pixel)) / vec2<f32>(rays.block);
        let near = max(1.0 - away, vec2<f32>(0.0));
        let other_normal = oct_decode(textureLoad(gbuffer_normal, place, 0).xy);
        let other_roughness = textureLoad(gbuffer_roughness, place, 0).r;
        let alike = pow(saturate(dot(normal, other_normal)), 32.0)
            * saturate(1.0 - 10.0 * abs(roughness - other_roughness));
        // Never nothing, for a pixel that no ray around it is like.
        let weight = near.x * near.y * alike + 1e-5;
        weights += weight;
        let confidence = confidences[i] * weight;
        if confidence > 0.0 {
            let hit_uv = textureLoad(ssr_hit_uv, ray, 0).xy;
            let origin = (vec2<f32>(place) + 0.5) * params.inv_screen_size;
            result.light += sample_reflection(hit_uv, origin, roughness) * confidence;
            result.confidence += confidence;
        }
    }
    result.light /= weights;
    result.confidence /= weights;
    return result;
}

/// The surface that a pixel lies in: a place of it and its normal, in view space. The
/// normal is that of the shape, without the detail of a normal map.
struct Surface {
    place: vec3<f32>,
    normal: vec3<f32>,
}

/// How much a pixel of one size of the depth pyramid lies in a surface, from 0 to 1. The
/// pyramid holds the nearest depth of what a pixel covers, so one that a body in front of
/// the surface reaches into is out. A pixel that covers the surface alone is at most half
/// of its own width away from it.
///
/// A pixel of size `level` covers `2^level` pixels of the picture each way, counted from
/// the top left. The depth pyramid of a picture whose size is not a power of two has rows
/// and columns at its far edges that no pixel of its smaller sizes covers: there the last
/// pixel of the size is asked, which is the surface a little farther up.
fn in_surface(surface: Surface, texel: vec2<i32>, level: i32) -> f32 {
    let size_level = min(level, i32(textureNumLevels(depth_pyramid)) - 1);
    let last = vec2<i32>(textureDimensions(depth_pyramid, size_level)) - 1;
    let depth = textureLoad(depth_pyramid, min(texel, last), size_level).r;
    let wide = exp2(f32(level));
    let place = view_place((vec2<f32>(texel) + 0.5) * wide * params.inv_screen_size, depth);
    let away = abs(dot(surface.normal, place.xyz - surface.place));
    // What a pixel of the picture covers at that distance, for either kind of camera.
    let covered = length(params.inv_projection[1].xyz) * 2.0 * params.inv_screen_size.y
        / abs(place.w);
    let half = 0.5 * wide * covered;
    return 1.0 - smoothstep(1.5 * half, 3.0 * half, away);
}

/// What was read of the gathered picture around a place, of its pixels that lie in a
/// surface: light times confidence and the confidence, how much of the weight sent a ray,
/// and how much of the weight lies in the surface at all.
struct Read {
    light: vec4<f32>,
    sent: f32,
    lies: f32,
}

/// Reads one size of the gathered picture between its four pixels nearest to `place`, which
/// is in pixels of the picture. `block_level` is the size of the depth pyramid that has as
/// many pixels as the first size of the gathered picture.
fn read_size(place: vec2<f32>, level: i32, surface: Surface, block_level: i32) -> Read {
    let last = vec2<i32>(textureDimensions(gathered_light, level)) - 1;
    let at = place / exp2(f32(level + block_level)) - 0.5;
    let first = vec2<i32>(floor(at));
    let part = fract(at);
    var read = Read(vec4<f32>(0.0), 0.0, 0.0);
    for (var i = 0; i < 4; i = i + 1) {
        let offset = vec2<i32>(i & 1, i >> 1u);
        let texel = clamp(first + offset, vec2<i32>(0), last);
        let near = mix(1.0 - part, part, vec2<f32>(offset));
        let weight = near.x * near.y * in_surface(surface, texel, level + block_level);
        read.light += textureLoad(gathered_light, texel, level) * weight;
        read.sent += textureLoad(gathered_reach, texel, level).g * weight;
        read.lies += weight;
    }
    return read;
}

/// The part of a pixel below which it counts as answered.
const ANSWERED: f32 = 0.02;

/// Reads the gathered picture at a size between two: the mean of what the rays around the
/// pixel brought back, of those that left from the pixel's own surface and not from a body
/// that stands on it.
///
/// Where a body reaches into the pixels of that size, they are left out, and the part of
/// the answer that they leave open is asked of the next smaller pixels, down to those of
/// the second size: beside a body the mean is over a smaller area, and not gone. `lies` of
/// the answer is the part that was answered.
fn read_cone(place: vec2<f32>, size: f32, surface: Surface) -> Read {
    // One ray for each pixel, or for four.
    let block = textureDimensions(gbuffer_normal).x / textureDimensions(ssr_mask).x;
    let block_level = i32(block) - 1;
    let top = min(i32(ceil(size)), i32(textureNumLevels(gathered_light)) - 1);
    var sum = Read(vec4<f32>(0.0), 0.0, 0.0);
    for (var level = top; level >= 1 && sum.lies < 1.0 - ANSWERED; level -= 1) {
        let read = read_size(place, level, surface, block_level);
        var share = 1.0 - sum.lies;
        if level == top {
            share = saturate(size - f32(top - 1));
        }
        sum.light += read.light * share;
        sum.sent += read.sent * share;
        sum.lies += read.lies * share;
    }
    return sum;
}

/// The mean length on the screen of the rays around a place that hit something, in pixels,
/// and their mean confidence, at one size of the gathered picture. `place` is in rays: in
/// pixels of the first size.
fn rays_around(place: vec2<f32>, level: f32) -> vec2<f32> {
    // The gathered picture is as large as the rays or larger.
    let uv = place / vec2<f32>(textureDimensions(gathered_light));
    let confidence = textureSampleLevel(gathered_light, gathered_sampler, uv, level).a;
    let reach = textureSampleLevel(gathered_reach, gathered_sampler, uv, level).r;
    return vec2<f32>(reach / max(confidence, 1e-6), confidence);
}

/// The size at which the rays around a pixel are looked for first: 32 rays wide.
const FIRST_LOOK: f32 = 5.0;
/// The answer of `cone_size` where no ray that the pixel could read hit anything.
const NO_RAYS: f32 = -1e6;
/// The mean confidence from which the rays around a pixel say how long they are. Below it
/// their length is mixed with that of the rays farther around.
const ENOUGH_RAYS: f32 = 0.02;

/// The size of the gathered picture whose pixels are as wide as the border of a reflection
/// on a surface of `roughness`: the rays' part of the cone's width, since the light at the
/// hit was spread by the other part. Below zero where the border is narrower than a ray's
/// pixel.
///
/// The width follows from the mean length of the rays around the pixel: of the whole
/// picture, then 32 rays wide, then at the size that this gives. A pixel that no ray near
/// it hit anything for is still inside the border of a reflection whose rays are long.
fn cone_size(pixel: vec2<f32>, roughness: f32) -> f32 {
    let block = f32(textureDimensions(gbuffer_normal).x / textureDimensions(ssr_mask).x);
    let place = pixel / block;
    let spread = cone_spread(roughness) * IN_THE_RAYS / block;
    let last = f32(textureNumLevels(gathered_light) - 1u);
    let all = rays_around(place, last);
    if all.y <= 1e-6 {
        return NO_RAYS;
    }
    let far = min(FIRST_LOOK, last);
    let around = rays_around(place, far);
    let long = mix(all.x, around.x, saturate(around.y / ENOUGH_RAYS));
    let first = min(size_as_wide_as(spread * long), last);
    // What is read at a size two below that of the first look lies within what was looked
    // at.
    if around.y <= 1e-6 && first <= far - 2.0 {
        return NO_RAYS;
    }
    let nearer = rays_around(place, max(first, 0.0));
    let near = mix(long, nearer.x, saturate(nearer.y / ENOUGH_RAYS));
    return min(size_as_wide_as(spread * near), last);
}

/// What the rays found for a surface of `roughness`, before the fade towards the limit of
/// roughness. A cone that is narrower than a ray's pixel takes the rays nearest to the
/// pixel, as sharp as the search found them; a wider one reads the gathered picture as wide
/// as it is, and takes the nearest rays for the part that the gathered picture leaves open.
fn found_by_the_rays(
    rays: Rays,
    pixel: vec2<i32>,
    surface: Surface,
    normal: vec3<f32>,
    roughness: f32,
) -> Reflection {
    if params.cone_borders == 0u {
        return mix_hits(rays, pixel, normal, roughness);
    }
    let size = cone_size(vec2<f32>(pixel) + 0.5, roughness);
    if size <= 0.5 * NO_RAYS {
        return Reflection(vec3<f32>(0.0), 0.0);
    }
    var read = Read(vec4<f32>(0.0), 0.0, 0.0);
    if size > 0.0 {
        read = read_cone(vec2<f32>(pixel) + 0.5, size, surface);
    }
    if read.lies < 1.0 - ANSWERED {
        let sharp = mix_hits(rays, pixel, normal, roughness);
        let open = 1.0 - read.lies;
        read.light += vec4<f32>(sharp.light, sharp.confidence) * open;
        read.sent += open;
    }
    // The mean is over the pixels that sent a ray: the sky and what is too rough for the
    // search are no part of the surface's reflection.
    let scale = 1.0 / max(read.sent, 1e-4);
    return Reflection(read.light.rgb * scale, saturate(read.light.a * scale));
}

/// The reflection from the screen for a layer of `roughness` on the surface of a pixel. It
/// fades out towards the limit of roughness of the search instead of stopping there.
///
/// This is the place where a second layer asks: a clear coat calls it again with its own
/// roughness and adds what it gets by its own share of the light. The rays are those of the
/// surface's one normal, whichever layer asks.
fn reflection_of(
    rays: Rays,
    pixel: vec2<i32>,
    surface: Surface,
    normal: vec3<f32>,
    roughness: f32,
) -> Reflection {
    let limit = params.roughness_limit;
    let fade = 1.0 - smoothstep(limit * 0.7, limit, roughness);
    if fade <= 0.0 {
        return Reflection(vec3<f32>(0.0), 0.0);
    }
    let found = found_by_the_rays(rays, pixel, surface, normal, roughness);
    return Reflection(found.light * fade, found.confidence * fade);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let pixel = vec2<i32>(in.position.xy);
    let scene = textureLoad(scene_color, pixel, 0);
    // The surface of the pixel, from how its place changes to the next pixels: before
    // anything leaves this function, as a difference between pixels has to be.
    let depth = textureLoad(scene_depth, pixel, 0);
    let seen = view_place(uv, depth).xyz;
    let across = cross(dpdx(seen), dpdy(seen));
    let surface = Surface(seen, across / max(length(across), 1e-20));

    if params.debug_mode != 0u {
        let hit = textureSampleLevel(ssr_hit_uv, ssr_sampler, uv, 0.0);
        switch params.debug_mode {
            case 1u: {
                return vec4<f32>(textureSampleLevel(ssr_mask, ssr_sampler, uv, 0.0).rrr, 1.0);
            }
            case 2u: { return vec4<f32>(hit.xy, 0.0, 1.0); }
            case 3u: { return vec4<f32>(hit.zzz, 1.0); }
            default: {}
        }
    }

    // Most pixels of most pictures reflect nothing that is on the screen. Without the
    // gathered picture a pixel has the rays nearest to it and no others.
    let rays = find_rays(pixel);
    let is_wide = params.cone_borders != 0u;
    if params.ssr_enabled == 0u || (!is_wide && all(rays.confidences == vec4<f32>(0.0))) {
        return vec4<f32>(scene.rgb, 1.0);
    }

    let reflectance = textureLoad(gbuffer_roughness, pixel, 0);
    let roughness = reflectance.r;
    // The sky and what is rougher than the search's limit sent no ray and take none. With
    // a second layer this is the lowest roughness of the layers, as in the search.
    if is_wide && (depth >= 1.0 || roughness > params.roughness_limit) {
        return vec4<f32>(scene.rgb, 1.0);
    }
    let f0 = reflectance.gba;
    let normal = oct_decode(textureLoad(gbuffer_normal, pixel, 0).xy);
    let reflection = reflection_of(rays, pixel, surface, normal, roughness);
    if reflection.confidence <= 0.001 {
        return vec4<f32>(scene.rgb, 1.0);
    }

    let ray = view_ray(uv);
    let reflected = (params.inv_view * vec4<f32>(reflect(ray, normal), 0.0)).xyz;
    let mip = roughness * params.max_roughness_mip;
    let distant = textureSampleLevel(ibl_prefilter, ibl_sampler, reflected, mip).rgb;
    // What the surface mirrored: the probes around it, and the sky where they leave it open.
    let local = light_from_reflection_probes(world_place(uv, pixel), reflected, roughness);
    let sky_color = local.rgb + distant * (1.0 - local.a);

    let brdf = environment_brdf(f0, roughness, saturate(dot(normal, -ray)));
    // Only as much of the sky is taken away as was added. Indoors that is little. Its
    // brightness is in the alpha of the scene.
    let brightness = vec3<f32>(0.2126, 0.7152, 0.0722);
    let sky = sky_color * brdf;
    let added = sky * min(scene.a / max(dot(sky, brightness), 1e-5), 1.0);
    let change = reflection.light * brdf - added * reflection.confidence;
    // Not more than the HDR picture can hold.
    return vec4<f32>(clamp(scene.rgb + change, vec3<f32>(0.0), vec3<f32>(65504.0)), 1.0);
}
