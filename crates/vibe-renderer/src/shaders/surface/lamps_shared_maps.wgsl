// Shadows of lamps: maps that all point and spot lights share. One version of the slot
// `lamp_shadows`. Defines `lamp_reaches`, which the shared part calls.

// Way in metres for what rounding and the facets of a smooth surface take.
const LAMP_MAP_BIAS: f32 = 0.005;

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
    return sample_local_shadow(layer, lamp.position.w, world_pos, normal);
}

/// How far a place is moved along the normal, so that a flat surface does not shadow itself.
///
/// The filter below reads texels up to two away on each axis of the map. What lies there on the
/// surface is nearer to the lamp by as much as the normal leans that way, so the place is moved
/// by the two ways across the map, each times the normal's part along it. The matrix has both: a
/// wide cone has large texels, and a surface that faces the lamp needs no such way. The depth
/// itself is rounded, at the end of the lamp's range by up to half a texel (`local_shadows.rs`)
/// and less before it, once in the map and once here.
fn way_off_surface(layer: u32, range: f32, world_pos: vec3<f32>, normal: vec3<f32>) -> f32 {
    let map = transpose(local_shadows.matrices[layer]);
    let distance = max(dot(map[3], vec4<f32>(world_pos, 1.0)), 0.0);
    // A texel is 2 * texel_size * distance wide in clip space.
    let texel = 2.0 * local_shadows.texel_size.x * distance;
    let across = abs(dot(normal, map[0].xyz)) / dot(map[0].xyz, map[0].xyz);
    let down = abs(dot(normal, map[1].xyz)) / dot(map[1].xyz, map[1].xyz);
    let rounding = min(distance / range, 1.0) / length(map[0].xyz);
    return texel * (2.0 * (across + down) + rounding) + LAMP_MAP_BIAS;
}

/// Sample one layer of the point and spot light shadow maps.
///
/// range: Of the light
/// normal: Of the surface itself, without its normal map
/// Returns: 0.0 = shadowed, 1.0 = lit
fn sample_local_shadow(layer: u32, range: f32, world_pos: vec3<f32>, normal: vec3<f32>) -> f32 {
    let texel = local_shadows.texel_size.x;
    let position = world_pos + normal * way_off_surface(layer, range, world_pos, normal);
    let clip = local_shadows.matrices[layer] * vec4<f32>(position, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);

    // Three linear taps per axis give four texels the weights (1-f, 1, 1, f).
    // Sample each adjacent pair at its weighted centre, then combine the pairs.
    let grid = uv / texel - 0.5;
    let f = fract(grid);
    let centre = (floor(grid) + 0.5) * texel;
    let left = centre + (1.0 / (2.0 - f) - 1.0) * texel;
    let right = centre + (1.0 + f / (1.0 + f)) * texel;
    let weight = (1.0 + f) / 3.0;
    let a = textureSampleCompareLevel(local_shadow_maps, lamp_shadow_sampler, left, layer, ndc.z);
    let b = textureSampleCompareLevel(local_shadow_maps, lamp_shadow_sampler, vec2<f32>(right.x, left.y), layer, ndc.z);
    let c = textureSampleCompareLevel(local_shadow_maps, lamp_shadow_sampler, vec2<f32>(left.x, right.y), layer, ndc.z);
    let d = textureSampleCompareLevel(local_shadow_maps, lamp_shadow_sampler, right, layer, ndc.z);
    return mix(mix(a, b, weight.x), mix(c, d, weight.x), weight.y);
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
