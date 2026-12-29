// The ground in a map of shadows (REQ-RND-161). Joined after `terrain.wgsl`.

@group(0) @binding(0) var<uniform> light_view_proj: mat4x4<f32>;

@vertex
fn vs_main(piece: Piece, @builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    return light_view_proj * vec4<f32>(terrain_corner(piece, vertex).world, 1.0);
}

struct CutVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) post: vec2<f32>,
}

// For a view that shows what the picture shows: without the ground under a road.
@vertex
fn vs_cut(piece: Piece, @builtin(vertex_index) vertex: u32) -> CutVertex {
    let corner = terrain_corner(piece, vertex);
    var out: CutVertex;
    out.position = light_view_proj * vec4<f32>(corner.world, 1.0);
    out.post = corner.post;
    return out;
}

@fragment
fn fs_cut(in: CutVertex) {
    if terrain_is_under_road(in.post) {
        discard;
    }
}
