// One line of constant width around the silhouette of the selection (REQ-EDITOR-240,
// ADR-0096). What the passes over the tiles (`tiles.wgsl`) and the line (`line.wgsl`)
// share; each of them is this file followed by its own.
//
// The selected meshes' depth is the mask: a pixel whose depth is below 1 shows the selection.
// The mask is closed with a disc (Serra 1982, "Image Analysis and Mathematical Morphology"):
// widened by the radius and narrowed by it again, so that the gaps between the bars of a gate
// count as inside. The distances of the closing are found along the rows, then along the
// columns, which gives the exact Euclidean distance up to a radius (Rosenfeld and Pfaltz 1966,
// "Sequential operations in digital picture processing"; Meijster, Roerdink and Hesselink
// 2000, "A general algorithm for computing distance transforms in linear time").
//
// The closing is worked out on cells of about a point, `factor` by `factor` pixels; a cell is
// in the mask when one of its pixels is. Its last distance, from each cell to the nearest
// cell far from the mask, is read at each pixel between the four nearest cells' centres, as
// a distance field keeps the edges of text smooth at any size (Green 2007, "Improved
// alpha-tested magnification for vector textures and special effects"). The line itself is
// drawn from the exact distance to the mask at the pixels.
//
// Only the tiles of 8 by 8 cells near the mask, and not wholly in it, are worked out. What
// the others would hold is known from their flags: far from the mask nothing is near, and in
// the mask the distance is 0.

struct Outline {
    // The colour of the line in linear light, and the opacity of its hidden parts.
    colour: vec4<f32>,
    // The width of the line in pixels, the radius of the closing in cells (a whole number),
    // and the number of tiles across and down.
    sizes: vec4<f32>,
    // The side of a cell in pixels, and how far in pixels the line looks for the mask.
    grid: vec4<f32>,
}

@group(0) @binding(0) var<uniform> outline: Outline;
// The depth of the selected meshes: the mask.
@group(0) @binding(1) var shape: texture_depth_2d;
// The depth of the whole scene, to tell the hidden parts of the selection.
@group(0) @binding(2) var scene: texture_depth_2d;
// For each cell worked out, the offset along its row to the nearest cell of the mask.
@group(0) @binding(3) var rows: texture_2d<i32>;
// For each cell worked out, the offset to the nearest cell of the mask.
@group(0) @binding(4) var nearest: texture_2d<i32>;
// For each cell worked out, the distance along its row to the nearest cell far from the
// mask.
@group(0) @binding(5) var away: texture_2d<i32>;
// For each cell worked out, the distance to the nearest cell far from the mask.
@group(0) @binding(16) var closing: texture_2d<f32>;

// What an offset is when nothing is within the radius.
const NONE: i32 = -32768;
// The side of a tile in cells.
const TILE: i32 = 8;
// The flags of a tile, as four words that four passes write in turn, each its own word of
// its own tile: x, whether it has a cell of the mask (ANY), and whether all its cells are
// (ALL); y, whether the mask is within the radius of it (NEAR), and whether it has cells far
// from the mask because it is far or at the picture's edge (AWAY); z, AWAY when one of its
// cells worked out is far from the mask; w, whether a cell far from the mask is within the
// radius of it (NEAR_AWAY).
const ANY: u32 = 1u;
const ALL: u32 = 2u;
const NEAR: u32 = 4u;
const AWAY: u32 = 8u;
const NEAR_AWAY: u32 = 16u;
// The largest radius in cells, which sets the size of the strips that a tile's workgroup
// keeps in its shared memory, as `MOST_CELLS` in `mod.rs`.
const MOST: i32 = 40;
// The length of a strip: a tile and the radius on each side.
const STRIP: i32 = 8 + 2 * MOST;

fn radius() -> i32 {
    return i32(outline.sizes.y);
}

fn tiles_across() -> vec2<i32> {
    return vec2<i32>(outline.sizes.zw);
}

fn tile_index(tile: vec2<i32>) -> u32 {
    return u32(tile.y * tiles_across().x + tile.x);
}

fn factor() -> i32 {
    return i32(outline.grid.x);
}

fn inside(at: vec2<i32>, size: vec2<i32>) -> bool {
    return all(at >= vec2<i32>(0)) && all(at < size);
}

fn picture() -> vec2<i32> {
    return vec2<i32>(textureDimensions(shape));
}

// The size of the picture in cells.
fn cells() -> vec2<i32> {
    return (picture() + factor() - 1) / factor();
}

fn in_mask(at: vec2<i32>) -> bool {
    return inside(at, picture()) && textureLoad(shape, at, 0) < 1.0;
}

// Whether a cell has a pixel of the mask.
fn cell_in_mask(cell: vec2<i32>) -> bool {
    let f = factor();
    for (var y = 0; y < f; y++) {
        for (var x = 0; x < f; x++) {
            if in_mask(cell * f + vec2<i32>(x, y)) {
                return true;
            }
        }
    }
    return false;
}

// The square of the distance to the nearest cell of the mask; more than the radius's square
// when none is within the radius.
fn distance_squared(offset: vec2<i32>) -> i32 {
    if offset.x == NONE {
        return 0x7fffffff;
    }
    return dot(offset, offset);
}

// The cells of the tiles of the lists are worked out also where they are in the mask, so that
// what a pass reads of a cell is its tile's flags and one value. The flags are read one word
// at a time: a pass may write another word of the same tile.

// The offset along the row of the cell `at` to the nearest cell of the mask.
fn row_offset(at: vec2<i32>) -> i32 {
    if !inside(at, cells()) {
        return NONE;
    }
    let index = tile_index(at / TILE);
    if (flags[index].y & NEAR) == 0u {
        return NONE;
    }
    if (flags[index].x & ALL) != 0u {
        return 0;
    }
    return textureLoad(rows, at, 0).x;
}

// The offset from the cell `at`, in the picture, to the nearest cell of the mask.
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

// Whether a cell is further than the radius from the mask. Beyond the picture's edge is.
fn is_away(at: vec2<i32>) -> bool {
    if !inside(at, cells()) {
        return true;
    }
    let r = radius();
    return distance_squared(nearest_offset(at)) > r * r;
}

// The distance along the row of the cell `at` to the nearest cell far from the mask.
fn away_offset(at: vec2<i32>) -> i32 {
    if !inside(at, cells()) {
        return 0;
    }
    let index = tile_index(at / TILE);
    if (flags[index].y & NEAR) == 0u {
        return 0;
    }
    // In the mask, every cell far from it is further than the radius.
    if (flags[index].x & ALL) != 0u || flags[index].w == 0u {
        return NONE;
    }
    return textureLoad(away, at, 0).x;
}

// The distance of the cell `at` to the nearest cell far from the mask, up to the radius and
// 1: more than the radius in the closed shape.
fn closing_distance(at: vec2<i32>) -> f32 {
    let r = radius();
    let clamped = clamp(at, vec2<i32>(0), cells() - 1);
    let index = tile_index(clamped / TILE);
    if (flags[index].y & NEAR) == 0u {
        return 0.0;
    }
    if (flags[index].x & ALL) != 0u || flags[index].w == 0u {
        return f32(r + 1);
    }
    return textureLoad(closing, clamped, 0).x;
}
