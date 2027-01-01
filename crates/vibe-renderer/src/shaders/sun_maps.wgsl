// The shadow maps of the sun, as the shaders of surfaces and the pass of the lit air read them.

// One shadow map of the sun (matches Rust CsmCascadeUniform, 80 bytes)
struct CsmCascade {
    light_view_proj: mat4x4<f32>,
    // How far from its middle the map is used, as a part of half its width.
    end: f32,
    // Size of a texel, as a part of the map.
    texel_size: f32,
    // Largest change of the depth per texel.
    max_slope: f32,
    // Depth that a surface is moved towards the light.
    depth_bias: f32,
}

// All of them (matches Rust CsmUniform, 352 bytes)
struct CsmUniform {
    cascades: array<CsmCascade, 4>,
    cascade_count: u32,
    pcf_kernel_size: u32,
    blend_enabled: u32,
    edge_taps: u32,
    edge_turn: f32,
    _padding_a: u32,
    _padding_b: u32,
    _padding_c: u32,
}
