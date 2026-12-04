// Draws how objects that move by themselves have moved on the screen since the last frame,
// over what follows from the motion of the camera.

struct Views {
    // As the picture is drawn, with the samples of this frame
    drawn: mat4x4<f32>,
    // Without the movement of the samples
    now: mat4x4<f32>,
    before: mat4x4<f32>,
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

@group(0) @binding(0) var<uniform> views: Views;
@group(1) @binding(0) var<storage, read> objects: array<ModelUniform>;
// Rows of the objects that this view sees, by instance.
@group(1) @binding(1) var<storage, read> visible_rows: array<u32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) now: vec3<f32>,
    @location(1) before: vec3<f32>,
}

@vertex
fn vs_main(@location(0) position: vec3<f32>, @builtin(instance_index) instance: u32) -> VertexOutput {
    let row = visible_rows[instance];
    let world = objects[row].model * vec4<f32>(position, 1.0);
    let old_world = objects[row].previous_model * vec4<f32>(position, 1.0);
    var out: VertexOutput;
    out.position = views.drawn * world;
    out.now = (views.now * world).xyw;
    out.before = (views.before * old_world).xyw;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec2<f32> {
    let motion = in.before.xy / in.before.z - in.now.xy / in.now.z;
    return motion * vec2<f32>(0.5, -0.5);
}
