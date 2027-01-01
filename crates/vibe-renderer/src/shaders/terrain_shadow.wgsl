// The ground in a map of shadows (REQ-RND-161). Joined after `terrain.wgsl`.

@group(0) @binding(0) var<uniform> light_view_proj: mat4x4<f32>;

/// The ring of the picture at a distance on the plan from its eye: the one that its posts are
/// on, or that they begin to move to.
fn picture_ring(distance: f32) -> i32 {
    return i32(ceil(log2(max(distance / terrain.picture_finest, 1.0))));
}

/// How much deeper than it lies a place of the ground is put into a map of the sun, in metres.
/// A map has posts of one spacing, and the picture has wider ones far from the eye. There a
/// brow of the map can stand before the wall that the picture shows, and would shade it. The
/// ground lies deeper there by two cells of the wider of both spacings. What is nearer behind
/// a brow than that is not shaded by the ground.
///
/// `finest` is the finest ring that the terrain has posts for there. The picture has no finer
/// one, however near its eye is.
fn terrain_sunk(place: vec2<f32>, ring: u32, finest: u32) -> f32 {
    if terrain.picture_finest <= 0.0 {
        return 0.0;
    }
    let away = distance(place, terrain.eye);
    let widest = picture_ring(away + terrain.picture_drift);
    let narrowest = max(picture_ring(away - terrain.picture_drift), i32(finest));
    if widest <= i32(ring) && narrowest == i32(ring) {
        return 0.0;
    }
    return 2.0 * terrain.spacing * f32(1u << u32(max(widest, i32(ring))));
}

@vertex
fn vs_main(piece: Piece, @builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    let world = terrain_corner(piece, vertex).world;
    var place = light_view_proj * vec4<f32>(world, 1.0);
    // The maps of the sun have no perspective: a metre along the light is as much depth
    // everywhere.
    let metre = length(vec3<f32>(light_view_proj[0].z, light_view_proj[1].z, light_view_proj[2].z));
    place.z += metre * terrain_sunk(world.xz, piece.what.x, piece.what.y >> 24u);
    return place;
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
