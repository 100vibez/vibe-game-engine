// Shadows of the sun: a cascade of shadow maps. One version of the slot `sun_shadows`.
// Defines `sun_reaches`, which the shared part calls.

// Texels by which the depth of a sloped surface may be wrong in a shadow map. The comparison
// with a linear filter reads the four texels around a place, each up to one texel away on
// each axis, so one texel of slope covers them all (REQ-RND-072, criterion 5). With less, a
// flat floor shadows itself in rings where a texel is large.
const SLOPE_BIAS: f32 = 1.0;

// One shadow map of the sun (matches Rust CsmCascadeUniform, 80 bytes)
struct CsmCascade {
    light_view_proj: mat4x4<f32>,
    // Distance from the camera that the map reaches.
    reach: f32,
    // Size of a texel, as a part of the map.
    texel_size: f32,
    // Largest change of the depth per texel.
    max_slope: f32,
    // Depth that a surface is moved towards the light.
    depth_bias: f32,
}

// All of them (matches Rust CsmUniform, 336 bytes)
struct CsmUniform {
    cascades: array<CsmCascade, 4>,
    cascade_count: u32,
    pcf_kernel_size: u32,
    blend_enabled: u32,
    _padding: u32,
}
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

/// Part of the light that arrives, from one shadow map.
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

/// Part of the light of the sun that arrives at a place.
///
/// The finest map that contains the place is used. At its border, it is mixed with the
/// next one, so that there is no visible line. Beyond the last one, all light arrives.
fn sun_reaches(world_pos: vec3<f32>, normal: vec3<f32>) -> f32 {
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
        lit += part * sample_csm_cascade(clip, normal, i);
        open -= part;
        if open <= 0.001 {
            break;
        }
    }
    return lit + open;
}
