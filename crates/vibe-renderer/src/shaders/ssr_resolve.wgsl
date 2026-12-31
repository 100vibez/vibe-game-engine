// Screen-Space Reflections - Resolve Pass Shader
//
// Replaces the sky reflection already in the scene colour with what the ray
// hit, weighted by how much the surface reflects. Where no ray hits, the scene
// keeps its sky reflection. Inside the box of a reflection probe, that reflection
// shows what the probe saw (ADR-0095); `reflection_probes.wgsl` is joined after
// this file, after the files that say what a pixel mirrors (`ssr_mirror_f0.wgsl`,
// `ssr_resolve_f0.wgsl`, or those of a frame with a clear coat); `ssr_cone.wgsl` is joined
// before it.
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
    // Not 0 in a frame with the marks of level water. Without, `water_marks` is something else.
    has_marks: u32,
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
@group(3) @binding(3) var water_marks: texture_2d<f32>;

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
// confidence and confidence; the length of a ray on the screen times its confidence, where
// a ray was sent, how far from the camera the farthest ray of a pixel left, and how far the
// nearest of what the pixel covers is.
@group(5) @binding(0) var gathered_light: texture_2d<f32>;
@group(5) @binding(1) var gathered_reach: texture_2d<f32>;
@group(5) @binding(2) var gathered_sampler: sampler;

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
        let other = mirror_of(
            textureLoad(gbuffer_normal, place, 0),
            textureLoad(gbuffer_roughness, place, 0),
        );
        let other_normal = oct_decode(other.xy);
        let other_roughness = other.z;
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

/// The depth of the picture that the plane of a surface has across it: `x` and `y` times
/// where a place is in the picture, from -1 to 1 each way, plus `z`. A plane of the world
/// is a plane in that depth too, for either kind of camera.
fn depth_of_plane(surface: Surface) -> vec3<f32> {
    let plane = vec4<f32>(surface.normal, -dot(surface.normal, surface.place));
    let line = plane * params.inv_projection;
    // A plane that the camera looks along has every depth.
    let by_depth = select(-1.0, 1.0, line.z >= 0.0) * max(abs(line.z), 1e-9);
    return -line.xyw / by_depth;
}

/// How far from the camera a depth of the picture is, as `ssr_gather.wgsl` wrote it.
fn distance_at(depth: f32) -> f32 {
    let inverse = params.inv_projection;
    return abs((inverse[2].z * depth + inverse[3].z) / (inverse[2].w * depth + inverse[3].w));
}

/// A distance of 16 bits is right to one part in 2,048: that much is nothing.
const ROUNDED: f32 = 1.0 + 1.0 / 2048.0;

/// How much a pixel of the gathered picture lies in a surface, from 0 to 1. The pixel is
/// `wide` pixels of the picture wide and has the number `texel` in its size, counted from
/// the top left. `plane` is the depth of the surface's plane (`depth_of_plane`). `between`
/// is what the gathered picture holds of the pixel: how far from the camera the farthest of
/// its rays left, 0 where it has none, and how far the nearest of what it covers is.
///
/// Across the pixel the plane lies between two distances, which it has at two corners. A
/// pixel that a body in front of the surface reaches into has something nearer and is out.
/// One that holds a ray that left behind the surface is out too: its mean is not that of
/// the surface alone. What sent no ray behind the surface, the sky or a wall too rough for
/// the search, is no part of a mean and puts no pixel out. A surface that bends may leave
/// its plane by an eighth of the pixel's width.
fn in_surface(
    surface: Surface,
    plane: vec3<f32>,
    texel: vec2<i32>,
    wide: f32,
    between: vec2<f32>,
) -> f32 {
    let uv = (vec2<f32>(texel) + 0.5) * wide * params.inv_screen_size;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let middle = dot(plane.xy, ndc) + plane.z;
    let to_a_corner = dot(abs(plane.xy), wide * params.inv_screen_size);
    let one = distance_at(saturate(middle - to_a_corner));
    let other = distance_at(saturate(middle + to_a_corner));
    var beyond = max(min(one, other) - between.y * ROUNDED, 0.0);
    if between.x > 0.0 {
        beyond = max(beyond, between.x - max(one, other) * ROUNDED);
    }
    if beyond <= 0.0 {
        return 1.0;
    }
    // That much along the camera's ray through the middle of the pixel is this far from
    // the plane.
    let near = params.inv_projection * vec4<f32>(ndc, 0.0, 1.0);
    let far = params.inv_projection * vec4<f32>(ndc, 1.0, 1.0);
    let ray = far.xyz / far.w - near.xyz / near.w;
    let away = beyond * abs(dot(surface.normal, ray)) / max(abs(ray.z), 1e-6);
    // Half of what the pixel covers where the plane is, for either kind of camera.
    let inverse = params.inv_projection;
    let divisor = inverse[2].w * saturate(middle) + inverse[3].w;
    let half = wide * length(inverse[1].xyz) * params.inv_screen_size.y / abs(divisor);
    return 1.0 - smoothstep(0.125 * half, 0.25 * half, away);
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
/// is in pixels of the picture. A ray stands for `2^block_level` pixels of the picture each
/// way.
fn read_size(place: vec2<f32>, level: i32, surface: Surface, block_level: i32) -> Read {
    let plane = depth_of_plane(surface);
    let last = vec2<i32>(textureDimensions(gathered_light, level)) - 1;
    let at = place / exp2(f32(level + block_level)) - 0.5;
    let first = vec2<i32>(floor(at));
    let part = fract(at);
    var read = Read(vec4<f32>(0.0), 0.0, 0.0);
    for (var i = 0; i < 4; i = i + 1) {
        let offset = vec2<i32>(i & 1, i >> 1u);
        let texel = clamp(first + offset, vec2<i32>(0), last);
        let near = mix(1.0 - part, part, vec2<f32>(offset));
        let reach = textureLoad(gathered_reach, texel, level);
        let wide = exp2(f32(level + block_level));
        let weight = near.x * near.y * in_surface(surface, plane, texel, wide, reach.zw);
        read.light += textureLoad(gathered_light, texel, level) * weight;
        read.sent += reach.g * weight;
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
/// The answer of `cone_size` where the smaller sizes hold no ray that the pixel could read:
/// narrower than a ray's pixel, so the pixel takes the rays nearest to it.
const NO_RAYS: f32 = -1.0;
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
    // Where the smaller sizes hold no ray around the pixel, its own rays still count: a few
    // rays in a large picture are less than a mean over all of it can hold.
    let size = cone_size(vec2<f32>(pixel) + 0.5, roughness);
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
/// The roughness and the normal are those of what mirrors at the pixel (`mirror_of`): the
/// surface, or its clear coat in a frame that has one (ADR-0223). The rays were sent for
/// that same layer.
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
            case 4u: {
                let ray = vec2<i32>(uv * vec2<f32>(textureDimensions(ssr_hit_uv)));
                let grey = dot(scene.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
                switch u32(textureLoad(ssr_hit_uv, ray, 0).w + 0.5) {
                    case 1u: { return vec4<f32>(0.0, grey, 0.0, 1.0); }
                    case 2u: { return vec4<f32>(0.0, 0.0, 3.0 * grey, 1.0); }
                    case 3u: { return vec4<f32>(2.0 * grey, 0.0, 0.0, 1.0); }
                    case 4u: { return vec4<f32>(grey, grey, 0.0, 1.0); }
                    default: { return vec4<f32>(vec3<f32>(grey), 1.0); }
                }
            }
            default: {}
        }
    }

    // Level water has its mirror already.
    if params.has_marks != 0u && textureLoad(water_marks, pixel, 0).r > 0.0 {
        return vec4<f32>(scene.rgb, 1.0);
    }
    // Most pixels of most pictures reflect nothing that is on the screen. Without the
    // gathered picture a pixel has the rays nearest to it and no others.
    let rays = find_rays(pixel);
    let is_wide = params.cone_borders != 0u;
    if params.ssr_enabled == 0u || (!is_wide && all(rays.confidences == vec4<f32>(0.0))) {
        return vec4<f32>(scene.rgb, 1.0);
    }

    let reflectance = textureLoad(gbuffer_roughness, pixel, 0);
    let mirror = mirror_of(textureLoad(gbuffer_normal, pixel, 0), reflectance);
    let roughness = mirror.z;
    // The sky and what is rougher than the search's limit sent no ray and take none.
    if is_wide && (depth >= 1.0 || roughness > params.roughness_limit) {
        return vec4<f32>(scene.rgb, 1.0);
    }
    let normal = oct_decode(mirror.xy);
    let reflection = reflection_of(rays, pixel, surface, normal, roughness);
    if params.debug_mode == 5u {
        return vec4<f32>(scene.rgb * reflection.confidence, 1.0);
    }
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

    let brdf = reflected_share(reflectance, pixel, saturate(dot(normal, -ray)), -ray);
    // Only as much of the sky is taken away as was added. Indoors that is little. Its
    // brightness is in the alpha of the scene.
    let brightness = vec3<f32>(0.2126, 0.7152, 0.0722);
    let sky = sky_color * brdf;
    let added = sky * min(scene.a / max(dot(sky, brightness), 1e-5), 1.0);
    let change = reflection.light * brdf - added * reflection.confidence;
    // Not more than the HDR picture can hold.
    return vec4<f32>(clamp(scene.rgb + change, vec3<f32>(0.0), vec3<f32>(65504.0)), 1.0);
}
