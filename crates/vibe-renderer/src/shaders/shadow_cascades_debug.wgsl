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

struct DebugDepthParams {
    near: f32,
    far: f32,
    _padding: vec2<f32>,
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

fn linearize_depth(depth: f32, near: f32, far: f32) -> f32 {
    // WebGPU depth range is [0, 1].
    return (near * far) / (far - depth * (far - near));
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

fn cascade_index(view_depth: f32) -> u32 {
    let count = max(csm.cascade_count, 1u);
    for (var i = 0u; i < count; i = i + 1u) {
        if view_depth <= csm.cascades[i].reach {
            return i;
        }
    }
    return count - 1u;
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
    let view_depth = linearize_depth(depth, params.near, params.far);
    let idx = cascade_index(view_depth);
    let color = cascade_color(idx);
    return vec4<f32>(color, 1.0);
}
