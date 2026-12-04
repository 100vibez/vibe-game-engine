// GBuffer pass shader
//
// Outputs view-space normals, roughness and reflectance for screen-space
// effects (SSAO, SSR), using the same material textures as the opaque pass.
// Runs as part of the depth prepass with MRT (Multiple Render Targets).

// NOTE: This struct must match CameraUniformPbr in uniforms.rs exactly!
struct CameraUniform {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
}

// NOTE: This struct must match ModelUniformPbr in uniforms.rs exactly!
struct ModelUniform {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,
    base_color: vec4<f32>,
    metallic_roughness: vec4<f32>,
    emissive_color: vec4<f32>,
    texture_params: vec4<f32>,
    // Model matrix of the frame before.
    previous_model: mat4x4<f32>,
}

const HAS_BASE_COLOR_TEXTURE: u32 = 1u;
const HAS_METALLIC_ROUGHNESS_TEXTURE: u32 = 2u;
const HAS_NORMAL_TEXTURE: u32 = 4u;

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(1) @binding(0) var<storage, read> objects: array<ModelUniform>;
// Rows of the objects that this view sees, by instance.
@group(1) @binding(1) var<storage, read> visible_rows: array<u32>;
@group(2) @binding(0) var base_color_texture: texture_2d<f32>;
@group(2) @binding(1) var metallic_roughness_texture: texture_2d<f32>;
@group(2) @binding(2) var normal_texture: texture_2d<f32>;
@group(2) @binding(3) var material_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_tangent: vec3<f32>,
    @location(2) bitangent_sign: f32,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) row: u32,
}

struct GBufferOutput {
    @location(0) normals: vec4<f32>,      // View-space normals (xyz), unused (w)
    @location(1) reflectance: vec4<f32>,  // Roughness (x), F0 colour (yzw)
}

@vertex
fn vs_main(in: VertexInput, @builtin(instance_index) instance: u32) -> VertexOutput {
    var out: VertexOutput;
    let row = visible_rows[instance];
    let world_position = objects[row].model * vec4<f32>(in.position, 1.0);
    out.clip_position = camera.view_proj * world_position;
    out.world_normal = normalize((objects[row].normal_matrix * vec4<f32>(in.normal, 0.0)).xyz);
    out.world_tangent = normalize((objects[row].model * vec4<f32>(in.tangent.xyz, 0.0)).xyz);
    out.bitangent_sign = in.tangent.w;
    out.uv = in.uv;
    out.row = row;
    return out;
}

@fragment
fn fs_main(in: VertexOutput, @builtin(front_facing) is_front: bool) -> GBufferOutput {
    let model = objects[in.row];
    let flags = u32(model.texture_params.x);

    // Sampled unconditionally, as derivatives need uniform control flow.
    // Unset textures are 1x1 fallbacks.
    let color_sample = textureSample(base_color_texture, material_sampler, in.uv);
    let surface_sample = textureSample(metallic_roughness_texture, material_sampler, in.uv);
    let normal_sample = textureSample(normal_texture, material_sampler, in.uv).xyz;

    var base_color = model.base_color;
    if (flags & HAS_BASE_COLOR_TEXTURE) != 0u {
        base_color = base_color * color_sample;
    }
    let alpha_cutoff = model.texture_params.z;
    if alpha_cutoff > 0.0 && base_color.a < alpha_cutoff {
        discard;
    }

    var metallic = model.metallic_roughness.x;
    var roughness = model.metallic_roughness.y;
    if (flags & HAS_METALLIC_ROUGHNESS_TEXTURE) != 0u {
        roughness = roughness * surface_sample.g;
        metallic = metallic * surface_sample.b;
    }

    var normal = normalize(in.world_normal);
    if (flags & HAS_NORMAL_TEXTURE) != 0u {
        let tangent = normalize(in.world_tangent);
        let bitangent = cross(normal, tangent) * in.bitangent_sign;
        let mapped = normal_sample * 2.0 - 1.0;
        let scaled = vec3<f32>(mapped.xy * model.metallic_roughness.w, mapped.z);
        normal = normalize(mat3x3<f32>(tangent, bitangent, normal) * scaled);
    }

    // The back of a double-sided surface has the normal turned around.
    normal *= select(-1.0, 1.0, is_front);

    var out: GBufferOutput;
    out.normals = vec4<f32>((camera.view * vec4<f32>(normal, 0.0)).xyz, 1.0);
    out.reflectance = vec4<f32>(roughness, mix(vec3<f32>(0.04), base_color.rgb, metallic));
    return out;
}
