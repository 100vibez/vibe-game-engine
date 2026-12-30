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

struct DebugDepthParams {
    // From a place on the screen and its depth back to the world
    screen_to_world: mat4x4<f32>,
};

@group(0) @binding(0) var depth_texture: texture_depth_2d;
@group(0) @binding(1) var depth_sampler: sampler;
@group(0) @binding(2) var<uniform> csm: CsmUniform;
@group(0) @binding(3) var<uniform> params: DebugDepthParams;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );

    var out: VertexOut;
    let pos = positions[vertex_index];
    out.position = vec4<f32>(pos, 0.0, 1.0);
    out.uv = vec2<f32>(pos.x * 0.5 + 0.5, 0.5 - pos.y * 0.5);
    return out;
}

fn cascade_color(index: u32) -> vec3<f32> {
    if index == 0u {
        return vec3<f32>(1.0, 0.2, 0.2);
    }
    if index == 1u {
        return vec3<f32>(0.2, 1.0, 0.2);
    }
    if index == 2u {
        return vec3<f32>(0.2, 0.4, 1.0);
    }
    if index == 3u {
        return vec3<f32>(1.0, 1.0, 0.2);
    }
    return vec3<f32>(0.6, 0.6, 0.6);
}

/// The finest map of the sun that contains a place, as `sun_reaches` in
/// `surface/sun_cascades.wgsl` chooses it, for every kind of camera. 4 when none does.
fn cascade_index(world_pos: vec3<f32>) -> u32 {
    for (var i = 0u; i < csm.cascade_count; i = i + 1u) {
        let clip = (csm.cascades[i].light_view_proj * vec4<f32>(world_pos, 1.0)).xyz;
        let end = 1.0 - 2.0 * csm.cascades[i].texel_size * f32(csm.pcf_kernel_size);
        if max(abs(clip.x), abs(clip.y)) < end && clip.z < 1.0 {
            return i;
        }
    }
    return 4u;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let dims = textureDimensions(depth_texture);
    let max_coord = vec2<i32>(i32(dims.x) - 1, i32(dims.y) - 1);
    let coord = vec2<i32>(
        i32(in.uv.x * f32(dims.x)),
        i32(in.uv.y * f32(dims.y))
    );
    let depth = textureLoad(depth_texture, clamp(coord, vec2<i32>(0), max_coord), 0);
    let ndc = vec4<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0, depth, 1.0);
    let place = params.screen_to_world * ndc;
    let idx = cascade_index(place.xyz / place.w);
    let color = cascade_color(idx);
    return vec4<f32>(color, 1.0);
}
