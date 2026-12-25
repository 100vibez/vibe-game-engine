// The shadows of the sun in the air, from its cascades (sun_maps.wgsl). For lit_air.wgsl.

@group(0) @binding(8) var sun_shadow_maps: texture_depth_2d_array;
@group(0) @binding(9) var<uniform> csm: CsmUniform;

/// Part of the light of the sun that reaches a place in the air: one lookup in the finest
/// cascade that contains it. All of it does beyond the last one, as on surfaces.
fn sun_reaches_air(place: vec3<f32>) -> f32 {
    for (var i = 0u; i < csm.cascade_count; i++) {
        let clip = (csm.cascades[i].light_view_proj * vec4<f32>(place, 1.0)).xyz;
        let end = 1.0 - 2.0 * csm.cascades[i].texel_size;
        if max(abs(clip.x), abs(clip.y)) >= end || clip.z >= 1.0 {
            continue;
        }
        let uv = vec2<f32>(clip.x * 0.5 + 0.5, clip.y * -0.5 + 0.5);
        return textureSampleCompareLevel(sun_shadow_maps, shadow_sampler, uv, i, clip.z);
    }
    return 1.0;
}
