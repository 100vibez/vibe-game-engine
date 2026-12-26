// What glows just beside the picture, for bloom (REQ-RND-106, ADR-0187): the light above white
// of glowing bodies in a small picture that is wider than the one of the camera, and the depth of
// the bodies that hide them. It follows texture_mapping.wgsl, curvature.wgsl and fog.wgsl.

// NOTE: This struct must match CameraUniformPbr in uniforms.rs exactly!
struct CameraUniform {
    view: mat4x4<f32>,
    projection: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    camera_position: vec4<f32>,
    inverse_view_proj: mat4x4<f32>,
    // The factor of the exposure of the camera (x)
    exposure: vec4<f32>,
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

const HAS_BASE_COLOR_TEXTURE: u32 = 1u;
const HAS_EMISSIVE_TEXTURE: u32 = 8u;

// From the world to the picture with what is beside it, without the jitter of the smoothing.
@group(0) @binding(0) var<uniform> wide_view_proj: mat4x4<f32>;
@group(0) @binding(1) var<uniform> camera: CameraUniform;
// By the row of a glowing body: its middle (xyz), and how many times larger it is drawn (w).
@group(0) @binding(2) var<storage, read> enlarged: array<vec4<f32>>;
@group(0) @binding(3) var<uniform> fog: FogParams;
// Factor for the light from the automatic exposure (x)
@group(0) @binding(4) var<uniform> exposure: vec4<f32>;
@group(1) @binding(0) var<storage, read> objects: array<ModelUniform>;
@group(1) @binding(1) var<storage, read> visible_rows: array<u32>;
@group(2) @binding(0) var base_color_texture: texture_2d<f32>;
@group(2) @binding(3) var base_color_sampler: sampler;
@group(2) @binding(4) var emissive_texture: texture_2d<f32>;
@group(2) @binding(8) var emissive_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // The light that the body sends out, as the camera receives it through the fog.
    @location(1) @interpolate(flat) light: vec3<f32>,
    // The part of its light that a point of the enlarged body has.
    @location(2) @interpolate(flat) spread: f32,
    @location(3) @interpolate(flat) row: u32,
}

// Only the part of the fog that hides a light counts here, not the light of the fog itself.
fn fog_sky_light() -> vec3<f32> {
    return vec3<f32>(0.0);
}

fn mapped_uv(in: VertexInput, row: u32) -> vec2<f32> {
    let model = objects[row].model;
    let mapping = objects[row].texture_mapping;
    return map_vertex(in.position, in.normal, in.uv, in.tangent, model, mapping).uv;
}

// The direction in which the camera looks at a point.
fn line_of_sight(point: vec3<f32>) -> vec3<f32> {
    if camera.projection[3].w == 0.0 {
        return normalize(point - camera.camera_position.xyz);
    }
    return -vec3<f32>(camera.view[0].z, camera.view[1].z, camera.view[2].z);
}

@vertex
fn vs_glow(in: VertexInput, @builtin(instance_index) instance: u32) -> VertexOutput {
    let row = visible_rows[instance];
    let middle = enlarged[row].xyz;
    let larger = enlarged[row].w;
    let world = (objects[row].model * vec4<f32>(in.position, 1.0)).xyz;
    let sent = objects[row].emissive_color.xyz * objects[row].metallic_roughness.z;
    let seen = fog_between(middle, camera.camera_position.xyz).through;

    // Only across the line of sight, so that a body stays behind the wall that it is behind.
    let ahead = line_of_sight(middle);
    let off = world - middle;
    let across = off - ahead * dot(off, ahead);

    var out: VertexOutput;
    out.clip_position = wide_view_proj * vec4<f32>(world + across * (larger - 1.0), 1.0);
    out.uv = mapped_uv(in, row);
    out.light = sent * camera.exposure.x * seen;
    out.spread = 1.0 / (larger * larger);
    out.row = row;
    return out;
}

@vertex
fn vs_hide(in: VertexInput, @builtin(instance_index) instance: u32) -> VertexOutput {
    let row = visible_rows[instance];
    var out: VertexOutput;
    out.clip_position = wide_view_proj * objects[row].model * vec4<f32>(in.position, 1.0);
    out.uv = mapped_uv(in, row);
    out.row = row;
    return out;
}

// Whether a place is a hole of a masked material.
fn is_hole(row: u32, sampled: f32) -> bool {
    var alpha = objects[row].base_color.a;
    if (u32(objects[row].texture_params.x) & HAS_BASE_COLOR_TEXTURE) != 0u {
        alpha *= sampled;
    }
    let cutoff = objects[row].texture_params.z;
    return cutoff > 0.0 && alpha < cutoff;
}

@fragment
fn fs_glow(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sampled unconditionally, as derivatives need uniform control flow.
    let sampled = textureSample(base_color_texture, base_color_sampler, in.uv).a;
    let picture = textureSample(emissive_texture, emissive_sampler, in.uv).rgb;
    if is_hole(in.row, sampled) {
        discard;
    }
    var light = in.light;
    if (u32(objects[in.row].texture_params.x) & HAS_EMISSIVE_TEXTURE) != 0u {
        light *= picture;
    }
    let most = max(light.r, max(light.g, light.b));
    let above_white = max(most - 1.0 / exposure.x, 0.0);
    return vec4<f32>(light * (above_white / max(most, 0.000001)) * in.spread, above_white);
}

@fragment
fn fs_hide() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

@fragment
fn fs_hide_masked(in: VertexOutput) -> @location(0) vec4<f32> {
    let sampled = textureSample(base_color_texture, base_color_sampler, in.uv).a;
    if is_hole(in.row, sampled) {
        discard;
    }
    return vec4<f32>(0.0);
}
