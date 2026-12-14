// Draws the depth of objects as a light sees them.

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
    // How the textures are placed: repeats across and down (xy), 1 for box mapping (z).
    texture_mapping: vec4<f32>,
}

const HAS_BASE_COLOR_TEXTURE: u32 = 1u;

@group(0) @binding(0) var<uniform> light_view_proj: mat4x4<f32>;
@group(1) @binding(0) var<storage, read> objects: array<ModelUniform>;
// Rows of the objects that this view sees, by instance.
@group(1) @binding(1) var<storage, read> visible_rows: array<u32>;
@group(2) @binding(0) var base_color_texture: texture_2d<f32>;
@group(2) @binding(3) var base_color_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

fn light_position(position: vec3<f32>, row: u32) -> vec4<f32> {
    return light_view_proj * objects[row].model * vec4<f32>(position, 1.0);
}

@vertex
fn vs_main(in: VertexInput, @builtin(instance_index) instance: u32) -> @builtin(position) vec4<f32> {
    return light_position(in.position, visible_rows[instance]);
}

struct MaskedVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) row: u32,
}

@vertex
fn vs_masked(in: VertexInput, @builtin(instance_index) instance: u32) -> MaskedVertex {
    var out: MaskedVertex;
    out.row = visible_rows[instance];
    out.position = light_position(in.position, out.row);
    let object = objects[out.row];
    let tangent = vec4<f32>(1.0, 0.0, 0.0, 1.0);
    out.uv = map_vertex(in.position, in.normal, in.uv, tangent, object.model, object.texture_mapping).uv;
    return out;
}

@fragment
fn fs_masked(in: MaskedVertex) {
    let params = objects[in.row].texture_params;
    var alpha = objects[in.row].base_color.a;
    // Sampled always, as the GPU needs neighbouring pixels to do the same.
    let sampled = textureSample(base_color_texture, base_color_sampler, in.uv).a;
    if (u32(params.x) & HAS_BASE_COLOR_TEXTURE) != 0u {
        alpha *= sampled;
    }
    if alpha < params.z {
        discard;
    }
}
