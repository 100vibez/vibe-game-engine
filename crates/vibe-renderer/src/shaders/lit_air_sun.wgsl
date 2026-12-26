// The shadows of the sun in the air, from its cascades (sun_maps.wgsl). For lit_air.wgsl.

@group(0) @binding(8) var sun_shadow_maps: texture_depth_2d_array;
@group(0) @binding(9) var<uniform> csm: CsmUniform;

/// A straight way through the air as a cascade of the sun sees it: places in its shadow map and
/// their depths. The way is straight there too, so a look at it takes no matrix.
struct SunWay {
    start: vec3<f32>,
    along: vec3<f32>,
    cascade: u32,
}

/// The way from `begin` to `end` in the finest cascade that holds both.
fn sun_way(begin: vec3<f32>, end: vec3<f32>) -> SunWay {
    for (var i = 0u; i < csm.cascade_count; i++) {
        let first = (csm.cascades[i].light_view_proj * vec4<f32>(begin, 1.0)).xyz;
        let last = (csm.cascades[i].light_view_proj * vec4<f32>(end, 1.0)).xyz;
        let border = 1.0 - 2.0 * csm.cascades[i].texel_size;
        let farthest = max(abs(first), abs(last));
        if max(farthest.x, farthest.y) >= border || max(first.z, last.z) >= 1.0 {
            continue;
        }
        let to_uv = vec3<f32>(0.5, -0.5, 1.0);
        return SunWay(first * to_uv + vec3<f32>(0.5, 0.5, 0.0), (last - first) * to_uv, i);
    }
    return SunWay(vec3<f32>(0.0), vec3<f32>(0.0), csm.cascade_count);
}

/// Whether the light of the sun gets to a part of the way, from 0 for its begin to 1 for its end.
fn sun_reaches(way: SunWay, part: f32) -> f32 {
    if way.cascade >= csm.cascade_count {
        return 1.0;
    }
    let place = way.start + way.along * part;
    return textureSampleCompareLevel(sun_shadow_maps, shadow_sampler, place.xy, way.cascade, place.z);
}
