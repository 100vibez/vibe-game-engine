// One line of constant width around the silhouette of the selection (REQ-EDITOR-240,
// ADR-0096). What the passes over the tiles (`tiles.wgsl`) and the line (`line.wgsl`)
// share; each of them is this file followed by its own.
//
// The selected meshes' depth is the mask: a pixel whose depth is below 1 shows the selection.
// The distance of a pixel to the mask is found along its row, then along its column, which
// gives the exact Euclidean distance up to a radius (Rosenfeld and Pfaltz 1966, "Sequential
// operations in digital picture processing"; Meijster, Roerdink and Hesselink 2000, "A
// general algorithm for computing distance transforms in linear time"). The mask is closed
// with a disc (Serra 1982, "Image Analysis and Mathematical Morphology"): widened by the
// radius and narrowed by it again, so that the gaps between the bars of a gate count as
// inside. The line is drawn outside the closed shape, and never over the mask itself.
//
// Only the tiles of 8 by 8 pixels near the mask, and not wholly in it, are worked out. What
// the others would hold is known from their flags: far from the mask nothing is near, and in
// the mask the distance is 0.

struct Outline {
    // The colour of the line in linear light, and the opacity of its hidden parts.
    colour: vec4<f32>,
    // The width of the line in pixels, the radius of the closing in pixels (a whole
    // number), and the number of tiles across and down.
    sizes: vec4<f32>,
}

@group(0) @binding(0) var<uniform> outline: Outline;
// The depth of the selected meshes: the mask.
@group(0) @binding(1) var shape: texture_depth_2d;
// The depth of the whole scene, to tell the hidden parts of the selection.
@group(0) @binding(2) var scene: texture_depth_2d;
// For each pixel worked out, the offset along its row to the nearest pixel of the mask.
@group(0) @binding(3) var rows: texture_2d<i32>;
// For each pixel worked out, the offset to the nearest pixel of the mask.
@group(0) @binding(4) var nearest: texture_2d<i32>;
// For each pixel worked out, the distance along its row to the nearest pixel far from the
// mask.
@group(0) @binding(5) var away: texture_2d<i32>;

// What an offset is when nothing is within the radius.
const NONE: i32 = -32768;
// The side of a tile in pixels.
const TILE: i32 = 8;
// The flags of a tile, as four words that four passes write in turn, each its own word of
// its own tile: x, whether it has a pixel of the mask (ANY), and whether all its pixels are
// (ALL); y, whether the mask is within the radius of it (NEAR), and whether it has pixels
// far from the mask because it is far or at the picture's edge (AWAY); z, AWAY when one of
// its pixels worked out is far from the mask; w, whether a pixel far from the mask is within
// the radius of it (NEAR_AWAY).
const ANY: u32 = 1u;
const ALL: u32 = 2u;
const NEAR: u32 = 4u;
const AWAY: u32 = 8u;
const NEAR_AWAY: u32 = 16u;

fn radius() -> i32 {
    return i32(outline.sizes.y);
}

fn tiles_across() -> vec2<i32> {
    return vec2<i32>(outline.sizes.zw);
}

fn tile_index(tile: vec2<i32>) -> u32 {
    return u32(tile.y * tiles_across().x + tile.x);
}

fn inside(at: vec2<i32>, size: vec2<i32>) -> bool {
    return all(at >= vec2<i32>(0)) && all(at < size);
}

fn picture() -> vec2<i32> {
    return vec2<i32>(textureDimensions(shape));
}

fn in_mask(at: vec2<i32>) -> bool {
    return inside(at, picture()) && textureLoad(shape, at, 0) < 1.0;
}

// The square of the distance to the nearest pixel of the mask; more than the radius's
// square when none is within the radius.
fn distance_squared(offset: vec2<i32>) -> i32 {
    if offset.x == NONE {
        return 0x7fffffff;
    }
    return dot(offset, offset);
}

// The largest radius in pixels, which sets the size of the strips that a tile's workgroup
// keeps in its shared memory, as `MOST_PIXELS` in `mod.rs`.
const MOST: i32 = 40;
// The length of a strip: a tile and the radius on each side.
const STRIP: i32 = 8 + 2 * MOST;

// The pixels of the tiles of the lists are worked out also where they are in the mask, so
// that what a pass reads of a pixel is its flags and one value: a tile far from the mask
// gives NONE, and one wholly in it 0.

// The offset along the row of `at` to the nearest pixel of the mask.
fn row_offset(at: vec2<i32>) -> i32 {
    if !inside(at, picture()) {
        return NONE;
    }
    let index = tile_index(at / TILE);
    // One word at a time: a pass may write another word of the same tile.
    if (flags[index].y & NEAR) == 0u {
        return NONE;
    }
    if (flags[index].x & ALL) != 0u {
        return 0;
    }
    return textureLoad(rows, at, 0).x;
}

// The offset from `at`, in the picture, to the nearest pixel of the mask.
fn nearest_offset(at: vec2<i32>) -> vec2<i32> {
    let index = tile_index(at / TILE);
    if (flags[index].y & NEAR) == 0u {
        return vec2<i32>(NONE);
    }
    if (flags[index].x & ALL) != 0u {
        return vec2<i32>(0);
    }
    return textureLoad(nearest, at, 0).xy;
}

// Whether a pixel is further than the radius from the mask. Beyond the picture's edge is.
fn is_away(at: vec2<i32>) -> bool {
    if !inside(at, picture()) {
        return true;
    }
    let r = radius();
    return distance_squared(nearest_offset(at)) > r * r;
}

// The distance along the row of `at` to the nearest pixel far from the mask.
fn away_offset(at: vec2<i32>) -> i32 {
    if !inside(at, picture()) {
        return 0;
    }
    let index = tile_index(at / TILE);
    if (flags[index].y & NEAR) == 0u {
        return 0;
    }
    // In the mask, every pixel far from it is further than the radius.
    if (flags[index].x & ALL) != 0u || flags[index].w == 0u {
        return NONE;
    }
    return textureLoad(away, at, 0).x;
}
