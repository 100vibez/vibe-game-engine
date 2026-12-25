// The shadow maps of lamps, for lit_air.wgsl.

@group(0) @binding(10) var local_shadow_maps: texture_depth_2d_array;
@group(0) @binding(11) var<uniform> local_shadows: LocalShadows;

/// Part of the light of a lamp that reaches a place in the air, from its shadow maps.
fn lamp_reaches_air(lamp: Lamp, place: vec3<f32>) -> f32 {
    if lamp.color.w < 0.5 {
        return 1.0;
    }
    var layer = u32(lamp.color.w) - 1u;
    if lamp.cone.z > 0.5 {
        layer += point_shadow_face(place - lamp.position.xyz);
    }
    let clip = local_shadows.matrices[layer] * vec4<f32>(place, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    return textureSampleCompareLevel(local_shadow_maps, shadow_sampler, uv, layer, ndc.z);
}
