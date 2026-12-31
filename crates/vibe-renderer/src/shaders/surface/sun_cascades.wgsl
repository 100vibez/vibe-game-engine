// Shadows of the sun: a cascade of shadow maps. One version of the slot `sun_shadows`.
// Defines `sun_reaches`, which the shared part calls.

// Texels by which the depth of a sloped surface may be wrong in a shadow map. The comparison
// with a linear filter reads the four texels around a place, each up to one texel away on
// each axis, so one texel of slope covers them all (REQ-RND-072, criterion 5). With less, a
// flat floor shadows itself in rings where a texel is large.
const SLOPE_BIAS: f32 = 1.0;

@group(3) @binding(6) var sun_shadow_maps: texture_depth_2d_array;
@group(3) @binding(7) var csm_sampler: sampler_comparison;
@group(3) @binding(8) var<uniform> csm: CsmUniform;

/// How the depth of a flat surface changes in a shadow map, for one texel in each
/// direction.
fn shadow_depth_slope(normal: vec3<f32>, cascade_idx: u32) -> vec2<f32> {
    let projection = csm.cascades[cascade_idx].light_view_proj;
    // Two directions on the surface, and how they move in the shadow map.
    let side = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(normal.x) > 0.7);
    let a_world = normalize(cross(normal, side));
    let a = (projection * vec4<f32>(a_world, 0.0)).xyz;
    let b = (projection * vec4<f32>(cross(normal, a_world), 0.0)).xyz;
    let area = a.x * b.y - a.y * b.x;
    let slope = vec2<f32>(a.z * b.y - a.y * b.z, a.x * b.z - a.z * b.x);
    // A texel is 2 / resolution wide in clip space, where y points up.
    let texel = 2.0 * csm.cascades[cascade_idx].texel_size;
    let change = slope * texel * vec2<f32>(1.0, -1.0) / select(area, 1e-9, abs(area) < 1e-9);
    // Surfaces that the light only grazes would need an endless offset.
    let limit = csm.cascades[cascade_idx].max_slope;
    return clamp(change, vec2<f32>(-limit), vec2<f32>(limit));
}

/// Part of the light that arrives, from one shadow map, with an edge of the same width everywhere.
///
/// Each sample of the filter is compared with the depth that the surface itself has
/// at its place (receiver plane depth bias, Isidoro 2006). The surface then does not
/// shadow itself, and no large offset is needed that would make shadows shorter.
fn sample_csm_cascade(clip: vec3<f32>, normal: vec3<f32>, cascade_idx: u32) -> f32 {
    let cascade = csm.cascades[cascade_idx];
    let uv = vec2<f32>(clip.x * 0.5 + 0.5, clip.y * -0.5 + 0.5);

    // The comparison mixes the four texels around a place, whose depths differ, too.
    let slope = shadow_depth_slope(normal, cascade_idx);
    let depth = clip.z - cascade.depth_bias - SLOPE_BIAS * (abs(slope.x) + abs(slope.y));

    let radius = i32(csm.pcf_kernel_size) / 2;
    var lit = 0.0;
    for (var y = -radius; y <= radius; y++) {
        for (var x = -radius; x <= radius; x++) {
            let offset = vec2<f32>(f32(x), f32(y));
            let expected = clamp(depth + dot(slope, offset), 0.0, 1.0);
            let place = uv + offset * cascade.texel_size;
            lit += textureSampleCompareLevel(sun_shadow_maps, csm_sampler, place, cascade_idx, expected);
        }
    }
    let width = f32(2 * radius + 1);
    return lit / (width * width);
}

// The radius of the disc of the sun over its distance: half of 0.533 degrees.
const SUN_RADIUS: f32 = 0.00465;
// The narrowest edge, in texels to each side. The comparison with a linear filter adds one.
const NARROWEST_EDGE: f32 = 1.5;
// The angle between two reads of a disc, in radians, that spreads any number of them evenly.
const EDGE_TURN: f32 = 2.3999632;

/// The edge that the things in the direction of the sun make at a place.
struct SunEdge {
    /// How far the reads spread, in texels.
    radius: f32,
    /// Whether every thing that was found is too near to hide a part of the sun from where it is.
    beside: bool,
}

/// Looks for what hides a part of the sun from a place of the map, and says how wide its edge is.
///
/// Seen from a place, the sun is a disc, and what is `d` metres away in its direction can hide a
/// part of it as far as `d * SUN_RADIUS` to the side. Each thing that does so counts by the share
/// of its disc that one read stands for, so that a thing at the ground keeps its sharp edge under
/// a tree. Where no read found one, the things beside say how wide an edge would be: with few
/// reads the disc of a near thing is easily missed, and the light would jump.
fn find_sun_edge(place: vec2<f32>, depth: f32, slope: vec2<f32>, widening: f32, turn: f32, cascade_idx: u32) -> SunEdge {
    let last = 1.0 / csm.cascades[cascade_idx].texel_size - 1.0;
    let searches = max(csm.edge_taps / 2u, 1u);
    let farthest = NARROWEST_EDGE + max(depth, 0.0) * widening;
    var hiding = vec2<f32>(0.0);
    var beside = vec2<f32>(0.0);
    for (var i = 0u; i < searches; i++) {
        let away = farthest * f32(i) / f32(searches);
        let angle = turn + f32(i) * EDGE_TURN;
        let offset = away * vec2<f32>(cos(angle), sin(angle));
        let texel = vec2<i32>(clamp(place + offset, vec2<f32>(0.0), vec2<f32>(last)));
        let ahead = depth + dot(slope, offset) - textureLoad(sun_shadow_maps, texel, cascade_idx, 0);
        if ahead <= 0.0 {
            continue;
        }
        let disc = NARROWEST_EDGE + ahead * widening;
        if away <= disc {
            hiding += vec2<f32>(ahead, 1.0) / (disc * disc);
        } else {
            beside += vec2<f32>(ahead, 1.0);
        }
    }
    let is_beside = hiding.y == 0.0;
    let found = select(hiding, beside, is_beside);
    let ahead = found.x / max(found.y, 1e-9);
    return SunEdge(max(ahead * widening, NARROWEST_EDGE), is_beside);
}

/// Part of the light that arrives, from one shadow map, with an edge as wide as the sun makes it
/// (REQ-RND-173).
fn sample_wide_edge(clip: vec3<f32>, normal: vec3<f32>, turn: f32, cascade_idx: u32) -> f32 {
    let cascade = csm.cascades[cascade_idx];
    let size = 1.0 / cascade.texel_size;
    let place = vec2<f32>(clip.x * 0.5 + 0.5, clip.y * -0.5 + 0.5) * size;
    let slope = shadow_depth_slope(normal, cascade_idx);
    let depth = clip.z - cascade.depth_bias - SLOPE_BIAS * (abs(slope.x) + abs(slope.y));

    // Texels to the side for each step of depth.
    let matrix = cascade.light_view_proj;
    let depth_per_metre = length(vec3<f32>(matrix[0].z, matrix[1].z, matrix[2].z));
    let widening = SUN_RADIUS * 0.5 * size / (cascade.reach * depth_per_metre);

    let edge = find_sun_edge(place, depth, slope, widening, turn, cascade_idx);
    var lit = 0.0;
    for (var i = 0u; i < csm.edge_taps; i++) {
        let away = edge.radius * sqrt((f32(i) + sun_edge_inner) / f32(csm.edge_taps));
        let angle = turn + f32(i) * EDGE_TURN;
        let offset = away * vec2<f32>(cos(angle), sin(angle));
        // Beside things count only from the distance at which they hide the sun this far aside.
        let least = select(0.0, max(away - NARROWEST_EDGE, 0.0) / widening, edge.beside);
        let expected = clamp(depth + dot(slope, offset) - least, 0.0, 1.0);
        let uv = (place + offset) * cascade.texel_size;
        lit += textureSampleCompareLevel(sun_shadow_maps, csm_sampler, uv, cascade_idx, expected);
    }
    return lit / f32(csm.edge_taps);
}

/// Part of the light that arrives, from one shadow map.
fn sample_sun_map(clip: vec3<f32>, normal: vec3<f32>, turn: f32, cascade_idx: u32) -> f32 {
    if csm.edge_taps == 0u {
        return sample_csm_cascade(clip, normal, cascade_idx);
    }
    return sample_wide_edge(clip, normal, turn, cascade_idx);
}

/// How far the reads for an edge are turned at a pixel, in radians. A gap between leaves is often
/// one texel of a map, and reads that lie the same for all pixels show it once for each of them,
/// side by side. Turned by another angle in each pixel and frame, smoothing over time makes one
/// soft spot of them.
var<private> sun_edge_inner: f32 = 0.5;
fn sun_edge_turn(pixel: vec2<i32>) -> f32 {
    if csm.edge_turn < 0.0 {
        return 0.0;
    }
    let way = u32(csm.edge_turn) / 100u;
    let frame = u32(csm.edge_turn) % 100u;
    let turned = fract(csm.edge_turn) / 0.99;
    var at = vec2<f32>(pixel);
    if way == 2u {
        at += 5.588238 * f32(frame);
    }
    var noise = fract(52.9829189 * fract(dot(at, vec2<f32>(0.06711056, 0.00583715))));
    if way == 1u || way == 3u {
        var n = u32(pixel.x) * 1664525u + u32(pixel.y) * 1013904223u;
        n = ((n >> ((n >> 28u) + 4u)) ^ n) * 277803737u;
        n = (n >> 22u) ^ n;
        noise = f32(n & 0xffffu) / 65536.0;
        if way == 3u {
            sun_edge_inner = fract(f32(n >> 16u) / 65536.0 + turned * 1.3247);
        }
    }
    if way == 2u {
        return 6.2831853 * noise;
    }
    return 6.2831853 * fract(noise + turned);
}

/// Part of the light of the sun that arrives at a place.
///
/// The finest map that contains the place is used. At its border, it is mixed with the
/// next one, so that there is no visible line. Beyond the last one, all light arrives.
fn sun_reaches(world_pos: vec3<f32>, normal: vec3<f32>, pixel: vec2<i32>) -> f32 {
    let turn = sun_edge_turn(pixel);
    var lit = 0.0;
    var open = 1.0;
    for (var i = 0u; i < csm.cascade_count; i = i + 1u) {
        let clip = (csm.cascades[i].light_view_proj * vec4<f32>(world_pos, 1.0)).xyz;
        // The filter reads a few texels around the place.
        let end = 1.0 - 2.0 * csm.cascades[i].texel_size * f32(csm.pcf_kernel_size);
        let edge = max(abs(clip.x), abs(clip.y));
        if edge >= end || clip.z >= 1.0 {
            continue;
        }
        let begin = select(end, 0.9 * end, csm.blend_enabled != 0u);
        let part = open * (1.0 - smoothstep(begin, end, edge));
        lit += part * sample_sun_map(clip, normal, turn, i);
        open -= part;
        if open <= 0.001 {
            break;
        }
    }
    return lit + open;
}
