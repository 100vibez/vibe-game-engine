// Draws how objects that move by themselves have moved on the screen since the last frame,
// over what follows from the motion of the camera.

struct Views {
    // The lens with the samples of this frame, the view and the place (xyz) of the camera, as the
    // picture is drawn
    projection: mat4x4<f32>,
    view: mat4x4<f32>,
    camera_position: vec4<f32>,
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
    // How the textures are placed: repeats across and down (xy), 1 for box mapping (z).
    texture_mapping: vec4<f32>,
}

@group(0) @binding(0) var<uniform> views: Views;
@group(1) @binding(0) var<storage, read> objects: array<ModelUniform>;
// Rows of the objects that this view sees, by instance.
@group(1) @binding(1) var<storage, read> visible_rows: array<u32>;

const HAS_BASE_COLOR_TEXTURE: u32 = 1u;

@group(2) @binding(0) var base_color_texture: texture_2d<f32>;
@group(2) @binding(3) var base_color_sampler: sampler;

struct VertexOutput {
    @builtin(position) @invariant position: vec4<f32>,
    @location(0) now: vec3<f32>,
    @location(1) before: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) row: u32,
}

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @builtin(instance_index) instance: u32,
) -> VertexOutput {
    let row = visible_rows[instance];
    let world = objects[row].model * vec4<f32>(position, 1.0);
    let old_world = objects[row].previous_model * vec4<f32>(position, 1.0);
    var out: VertexOutput;
    out.position = clip_of_place(views.projection, views.view, views.camera_position.xyz, world.xyz);
    out.now = (views.now * world).xyw;
    out.before = (views.before * old_world).xyw;
    // Where the holes of the material are (REQ-RND-046).
    let tangent = vec4<f32>(1.0, 0.0, 0.0, 1.0);
    let mapping = objects[row].texture_mapping;
    out.uv = map_vertex(position, normal, uv, tangent, objects[row].model, mapping).uv;
    out.row = row;
    return out;
}

/// How far the object has moved at a pixel, as a part of the picture.
fn motion_of(in: VertexOutput) -> vec2<f32> {
    let motion = in.before.xy / in.before.z - in.now.xy / in.now.z;
    return motion * vec2<f32>(0.5, -0.5);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec2<f32> {
    return motion_of(in);
}

/// For materials with holes, and for what comes or goes as a level of detail. What is seen
/// through them does not move with the object.
@fragment
fn fs_masked(in: VertexOutput) -> @location(0) vec2<f32> {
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
    if is_left_to_other_level(objects[in.row].texture_mapping.w, in.position.xy) {
        discard;
    }
    return motion_of(in);
}
