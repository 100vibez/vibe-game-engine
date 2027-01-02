// Ground from a grid of heights (REQ-RND-161, ADR-0230): what every pass that draws it has
// in common. A pass joins this file to its own, which has the entry points and the camera.
//
// The ground is drawn as square pieces of one grid of triangles. A corner of a piece is a
// post of the terrain: its place on the plan is whole posts of the finest level from the
// origin, so two pieces that meet compute the same place to the last bit. The height of a
// post is read from the tile of the piece without a filter, which every device can do with
// 16-bit numbers. `terrain::corner` in the renderer does the same arithmetic on the CPU.

struct Terrain {
    // Where post (0, 0) is: x and z in the world.
    origin: vec2<f32>,
    // The eye that the pieces were chosen for: x and z in the world.
    eye: vec2<f32>,
    // The distance between two posts of the finest level, in metres.
    spacing: f32,
    // How far the finest posts reach from the eye, in metres. Zero: no post is moved.
    reach: f32,
    // The part of a ring, at its far side, in which every second post moves.
    morph_part: f32,
    // The height of the code 0 in metres, and of one step of the code.
    height_low: f32,
    height_step: f32,
    // Cells along a side of a tile, and posts of its neighbours that a tile holds around
    // its own.
    tile_cells: i32,
    apron: i32,
    // In a map of the sun: how far from `eye` the picture draws the ground with its finest
    // posts, all of them in place. Zero in every other view.
    picture_finest: f32,
    // The first tile of the finest level in the table of the road maps, and the size of
    // that table.
    road_first: vec2<i32>,
    road_size: vec2<i32>,
    // Where the road is nearer than this in millimetres, inside its paved part, the ground
    // is not drawn. Below zero.
    road_cut: f32,
    // In a map of the sun: how far the eye of the picture may have gone from `eye`.
    picture_drift: f32,
}

@group(1) @binding(0) var<uniform> terrain: Terrain;
// The heights of every tile with its apron, as codes.
@group(1) @binding(1) var terrain_heights: texture_2d_array<u32>;
// The colour of the ground as seen from far, for every tile.
@group(1) @binding(2) var terrain_colour: texture_2d_array<f32>;
@group(1) @binding(3) var terrain_colour_sampler: sampler;
// For each tile of the finest level its layer in the road maps, or -1.
@group(1) @binding(4) var terrain_road_table: texture_2d<i32>;
// The distance to the edge of the road in millimetres for each post, below zero inside.
@group(1) @binding(5) var terrain_road: texture_2d_array<i32>;

struct Piece {
    // The corner of lowest x and z, in posts of the finest level.
    @location(0) post: vec2<i32>,
    // The ring (x); the cells along a side in the lowest 8 bits and over them, in 4 bits
    // each for the sides of lowest x, highest x, lowest z and highest z, by how many levels
    // the piece beyond the side is wider, or 0, and in the highest 8 bits, for a map of the sun,
    // the finest ring that the picture can have there (y); the level of the tile (z); its
    // layer (w).
    @location(1) what: vec4<u32>,
    // The tile, by column and row in its level.
    @location(2) tile: vec2<i32>,
}

struct GroundCorner {
    world: vec3<f32>,
    normal: vec3<f32>,
    // The place in posts of the finest level, as a fraction.
    post: vec2<f32>,
}

/// The height of a post of a tile, in metres. `inside` counts the posts of the tile's own
/// level from its corner and may reach into the apron.
fn terrain_height(inside: vec2<i32>, layer: u32) -> f32 {
    let texel = clamp(inside, vec2<i32>(-terrain.apron), vec2<i32>(terrain.tile_cells + terrain.apron));
    let code = textureLoad(terrain_heights, texel + vec2<i32>(terrain.apron), layer, 0).r;
    return terrain.height_low + f32(code) * terrain.height_step;
}

/// How the ground rises along x and z at a post of a tile, from the posts `gap` away on
/// both sides, in metres a metre. `stride` is the spacing of the tile's level in posts of the
/// finest level.
fn terrain_slope(inside: vec2<i32>, gap: i32, stride: i32, layer: u32) -> vec2<f32> {
    let least = vec2<i32>(-terrain.apron);
    let most = vec2<i32>(terrain.tile_cells + terrain.apron);
    let low = clamp(inside - vec2<i32>(gap), least, most);
    let high = clamp(inside + vec2<i32>(gap), least, most);
    let along_x = terrain_height(vec2<i32>(high.x, inside.y), layer)
        - terrain_height(vec2<i32>(low.x, inside.y), layer);
    let along_z = terrain_height(vec2<i32>(inside.x, high.y), layer)
        - terrain_height(vec2<i32>(inside.x, low.y), layer);
    let metres = vec2<f32>(high - low) * f32(stride) * terrain.spacing;
    return vec2<f32>(along_x, along_z) / metres;
}

/// How far a post of a ring is moved onto the post before it, from 0 to 1, at a distance on
/// the plan from the eye.
fn terrain_morph(ring: u32, distance: f32) -> f32 {
    if terrain.reach <= 0.0 {
        return 0.0;
    }
    let far = terrain.reach * f32(1u << ring);
    return clamp((distance - far * (1.0 - terrain.morph_part)) / (far * terrain.morph_part), 0.0, 1.0);
}

/// Where a corner of a piece is drawn.
fn terrain_corner(piece: Piece, vertex: u32) -> GroundCorner {
    let cells = piece.what.y & 0xffu;
    let ends = (piece.what.y >> 8u) & 0xffffu;
    let side = cells + 1u;
    let index = vec2<i32>(vec2<u32>(vertex % side, vertex / side));
    let ring = piece.what.x;
    let gap = i32(1u << ring);
    let own = piece.post + index * gap;
    // Every second post of the ring, counted from the origin of the terrain, moves onto the
    // post before it. A post is never before the origin of its tile, so the shift is exact.
    var onto = own - ((own >> vec2<u32>(ring)) & vec2<i32>(1)) * gap;
    let level = piece.what.z;
    let stride = i32(1u << (2u * level));
    // On a side of the piece where the posts of its level end and a wider level goes on,
    // a corner lies on the post before it of the level of the piece beyond the side, which
    // can be more than one level wider: those are the corners of that piece. Heights in
    // whole codes do not lie on the line between two wider posts to the last bit, and the
    // border would have a gap.
    let at_low = index == vec2<i32>(0);
    let at_high = index == vec2<i32>(i32(cells));
    let low = vec2<u32>(ends & 15u, (ends >> 8u) & 15u);
    let high = vec2<u32>((ends >> 4u) & 15u, (ends >> 12u) & 15u);
    // By how many levels the piece beyond is wider, at the side across x (x) and across z
    // (y) that this corner is on.
    let wider = select(select(vec2<u32>(0u), high, at_high), low, at_low);
    let is_end = any(wider != vec2<u32>(0u));
    if is_end {
        // A side across x has its x on a line of tiles; the corner moves along the side.
        let beyond = vec2<i32>(stride) << (2u * wider.yx);
        onto = own - (own & (beyond - vec2<i32>(1)));
    }
    let tile_first = piece.tile * terrain.tile_cells * stride;
    let own_inside = (own - tile_first) / stride;
    let onto_inside = (onto - tile_first) / stride;
    let own_place = terrain.origin + vec2<f32>(own) * terrain.spacing;
    let onto_place = terrain.origin + vec2<f32>(onto) * terrain.spacing;
    let part = select(terrain_morph(ring, distance(own_place, terrain.eye)), 1.0, is_end);
    let layer = piece.what.w;
    let own_up = terrain_height(own_inside, layer);
    let onto_up = terrain_height(onto_inside, layer);
    // At both ends the place is that of a post to the last bit, which a mix need not
    // give: there the piece meets one of another ring, whose corner is that post.
    var on_plan = mix(own_place, onto_place, part);
    var up = mix(own_up, onto_up, part);
    if part <= 0.0 {
        on_plan = own_place;
        up = own_up;
    } else if part >= 1.0 {
        on_plan = onto_place;
        up = onto_up;
    }
    // The slope from the posts of the ring, and at the post that it moves onto from the
    // posts of the next ring, or of the level beyond a side where the level ends, as far
    // as the tile has them around it: where two rings meet both have the second.
    let near = terrain_slope(own_inside, gap / stride, stride, layer);
    let wide_gap = select(2 * gap / stride, i32(1u << (2u * max(wider.x, wider.y))), is_end);
    let wide = terrain_slope(onto_inside, wide_gap, stride, layer);
    let slope = mix(near, wide, part);
    var corner: GroundCorner;
    corner.world = vec3<f32>(on_plan.x, up, on_plan.y);
    corner.normal = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    corner.post = mix(vec2<f32>(own), vec2<f32>(onto), part);
    return corner;
}

/// The colour of the ground at a place, given in posts of the finest level.
fn terrain_colour_at(post: vec2<f32>, level: u32, tile: vec2<i32>, layer: u32) -> vec3<f32> {
    let stride = f32(1u << (2u * level));
    let inside = post / stride - vec2<f32>(tile * terrain.tile_cells);
    let coordinate = (inside + 0.5) / f32(terrain.tile_cells + 1);
    return textureSample(terrain_colour, terrain_colour_sampler, coordinate, layer).rgb;
}

/// Whether the ground at a place lies under the paved part of a road, further inside than
/// the cut: there the road is drawn and the ground is not.
fn terrain_is_under_road(post: vec2<f32>) -> bool {
    let cells = f32(terrain.tile_cells);
    let tile = vec2<i32>(floor(post / cells));
    let entry = tile - terrain.road_first;
    if any(entry < vec2<i32>(0)) || any(entry >= terrain.road_size) {
        return false;
    }
    let layer = textureLoad(terrain_road_table, entry, 0).r;
    if layer < 0 {
        return false;
    }
    let inside = post - vec2<f32>(tile) * cells;
    let first = clamp(vec2<i32>(floor(inside)), vec2<i32>(0), vec2<i32>(terrain.tile_cells - 1));
    let part = inside - vec2<f32>(first);
    let a = f32(textureLoad(terrain_road, first, layer, 0).r);
    let b = f32(textureLoad(terrain_road, first + vec2<i32>(1, 0), layer, 0).r);
    let c = f32(textureLoad(terrain_road, first + vec2<i32>(0, 1), layer, 0).r);
    let d = f32(textureLoad(terrain_road, first + vec2<i32>(1, 1), layer, 0).r);
    let millimetres = mix(mix(a, b, part.x), mix(c, d, part.x), part.y);
    return millimetres < terrain.road_cut;
}
