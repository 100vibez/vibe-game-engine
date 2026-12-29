// The ground in the G-buffer pass (REQ-RND-161). Joined after `terrain.wgsl`, before the
// file that gives `reflectance_of` and `viewer_of` for the frame.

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

@group(0) @binding(0) var<uniform> camera: CameraUniform;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) post: vec2<f32>,
    // The level of the tile (x), its layer (y).
    @location(3) @interpolate(flat) source: vec2<u32>,
    @location(4) @interpolate(flat) tile: vec2<i32>,
}

struct GBufferOutput {
    @location(0) normals: vec4<f32>,
    @location(1) reflectance: vec4<f32>,
    @location(2) base_color: vec4<f32>,
    @location(3) emissive: vec4<f32>,
}

/// The roughness of ground without a material of its own.
const GROUND_ROUGHNESS: f32 = 0.9;

fn to_view(direction: vec3<f32>) -> vec3<f32> {
    return (camera.view * vec4<f32>(direction, 0.0)).xyz;
}

@vertex
fn vs_main(piece: Piece, @builtin(vertex_index) vertex: u32) -> VertexOutput {
    let corner = terrain_corner(piece, vertex);
    var out: VertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(corner.world, 1.0);
    out.world_normal = corner.normal;
    out.world_position = corner.world;
    out.post = corner.post;
    out.source = piece.what.zw;
    out.tile = piece.tile;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> GBufferOutput {
    // Read before the cut, as derivatives need uniform control flow.
    let colour = terrain_colour_at(in.post, in.source.x, in.tile, in.source.y);
    if terrain_is_under_road(in.post) {
        discard;
    }
    // The ground is drawn from both sides with the one normal of its upper side. A
    // triangle that is almost gone at the far side of its ring can lie turned over on its
    // neighbours; with a normal of its own side it would be a dark speck.
    let normal = normalize(in.world_normal);
    let viewer = viewer_of(in);
    let cosine = saturate(dot(normal, viewer));
    var out: GBufferOutput;
    let unfolded = oct_encode(to_view(normal));
    out.normals = vec4<f32>(unfolded, unfolded);
    out.reflectance = reflectance_of(GROUND_ROUGHNESS, colour, 0.0, vec2<f32>(0.0), vec2<f32>(cosine));
    out.base_color = vec4<f32>(colour, 0.0);
    // No light of its own, and no occlusion of a material.
    out.emissive = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    return out;
}
