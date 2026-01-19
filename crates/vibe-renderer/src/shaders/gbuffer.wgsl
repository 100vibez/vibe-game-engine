// GBuffer pass shader
//
// Outputs view-space normals and roughness for deferred effects (SSAO, SSR).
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
}

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(1) @binding(0) var<uniform> model: ModelUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) view_normal: vec3<f32>,
}

struct GBufferOutput {
    @location(0) normals: vec4<f32>,    // View-space normals (xyz), unused (w)
    @location(1) roughness: f32,         // Material roughness
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    // Transform position to clip space
    let world_position = model.model * vec4<f32>(in.position, 1.0);
    out.clip_position = camera.view_proj * world_position;

    // Transform normal to view space
    // 1. Apply normal_matrix to get world-space normal
    let world_normal = normalize((model.normal_matrix * vec4<f32>(in.normal, 0.0)).xyz);
    // 2. Transform world normal to view space using view matrix
    let view_normal = (camera.view * vec4<f32>(world_normal, 0.0)).xyz;
    out.view_normal = normalize(view_normal);

    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> GBufferOutput {
    var out: GBufferOutput;

    // Normalize the interpolated view-space normal
    let normal = normalize(in.view_normal);

    // Pack normal as-is (view-space, normalized, range [-1, 1])
    // Consumers should be aware this is in view space
    out.normals = vec4<f32>(normal, 1.0);

    // Output roughness from material uniform
    // metallic_roughness.y contains the roughness value
    out.roughness = model.metallic_roughness.y;

    return out;
}
