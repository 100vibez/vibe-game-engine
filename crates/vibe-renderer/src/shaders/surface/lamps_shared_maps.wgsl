// Shadows of lamps: maps that all point and spot lights share. One version of the slot
// `lamp_shadows`. Defines `lamp_reaches`, which the shared part calls.

// Shadow maps of point and spot lights (matches Rust LocalShadowUniform)
struct LocalShadows {
    matrices: array<mat4x4<f32>, 24>,
    texel_size: vec4<f32>,
}
@group(6) @binding(2) var local_shadow_maps: texture_depth_2d_array;
@group(6) @binding(3) var<uniform> local_shadows: LocalShadows;
@group(6) @binding(9) var lamp_shadow_sampler: sampler_comparison;

/// Part of the light of a lamp that arrives at a place. Lamps without a layer of the maps
/// cast no shadow.
///
/// light_vec: Vector from the surface to the lamp
fn lamp_map_reaches(lamp: Lamp, world_pos: vec3<f32>, normal: vec3<f32>, light_vec: vec3<f32>) -> f32 {
    if lamp.color.w <= 0.5 {
        return 1.0;
    }
    var layer = u32(lamp.color.w) - 1u;
    if lamp.cone.z > 0.5 {
        layer += point_shadow_face(-light_vec);
    }
    return sample_local_shadow(layer, world_pos, normal, light_vec);
}

/// Sample one layer of the point and spot light shadow maps.
///
/// light_vec: Vector from the surface to the light
/// Returns: 0.0 = shadowed, 1.0 = lit
fn sample_local_shadow(layer: u32, world_pos: vec3<f32>, normal: vec3<f32>, light_vec: vec3<f32>) -> f32 {
    // A texel covers more of the surface further from the light. Moving the
    // point by that much keeps a surface from shadowing itself.
    let texel = local_shadows.texel_size.x;
    let offset = length(light_vec) * texel * 3.0 + 0.005;
    let position = world_pos + (normal + normalize(light_vec)) * offset;

    let clip = local_shadows.matrices[layer] * vec4<f32>(position, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);

    var lit = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let sample_uv = uv + vec2<f32>(f32(x), f32(y)) * texel;
            lit += textureSampleCompareLevel(local_shadow_maps, lamp_shadow_sampler, sample_uv, layer, ndc.z);
        }
    }
    return lit / 9.0;
}

/// Returns which of a point light's six layers covers a direction from it.
fn point_shadow_face(direction: vec3<f32>) -> u32 {
    let size = abs(direction);
    if size.x >= size.y && size.x >= size.z {
        return select(1u, 0u, direction.x > 0.0);
    }
    if size.y >= size.z {
        return select(3u, 2u, direction.y > 0.0);
    }
    return select(5u, 4u, direction.z > 0.0);
}
