// Shadow mapping depth-only shader
//
// This shader renders geometry from the light's perspective into a depth buffer.
// It only computes depth values - no color output is produced.

/// Light uniform containing the view-projection matrix from the light's perspective.
struct LightUniform {
    light_view_proj: mat4x4<f32>,
}

/// Model uniform containing the model transformation matrix.
struct ModelUniform {
    model: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> light: LightUniform;
@group(1) @binding(0) var<uniform> model: ModelUniform;

/// Vertex input from the mesh.
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

/// Vertex output - only clip position is needed for depth rendering.
struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
}

/// Vertex shader: transforms vertices by light_view_proj * model.
@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;

    // Transform vertex position to light clip space
    let world_position = model.model * vec4<f32>(in.position, 1.0);
    out.clip_position = light.light_view_proj * world_position;

    return out;
}

/// Fragment shader: empty for depth-only pass.
/// The depth is automatically written by the GPU based on clip_position.z.
@fragment
fn fs_main(in: VertexOutput) {
    // No output - this is a depth-only pass
    // The fragment's depth is automatically written to the depth buffer
}
