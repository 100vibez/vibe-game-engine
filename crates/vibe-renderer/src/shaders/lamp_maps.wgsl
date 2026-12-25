// The shadow maps of lamps, as the shaders of surfaces and the pass of the lit air read them.

// Shadow maps of point and spot lights (matches Rust LocalShadowUniform)
struct LocalShadows {
    matrices: array<mat4x4<f32>, 24>,
    texel_size: vec4<f32>,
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
