// One line of constant width around the silhouette of the selection (REQ-EDITOR-240).
//
// The selected meshes' depth is the mask: a pixel whose depth is below 1 shows the selection.
// The distance of every pixel to the mask is found in two passes, along the rows and then
// along the columns, which gives the exact Euclidean distance up to a radius (Rosenfeld and
// Pfaltz 1966, "Sequential operations in digital picture processing"; Meijster, Roerdink and
// Hesselink 2000, "A general algorithm for computing distance transforms in linear time").
// The mask is then closed with a disc (Serra 1982, "Image Analysis and Mathematical
// Morphology"): the mask widened by the radius, then narrowed by it again, so that the gaps
// between the bars of a gate count as inside. The line is drawn outside the closed shape,
// `width` pixels wide, and never over the mask itself. Where the selected pixel nearest to
// the line is hidden behind something else, the line is fainter.

struct Outline {
    // The colour of the line in linear light, and the opacity of its hidden parts.
    colour: vec4<f32>,
    // The width of the line in pixels, and the radius of the closing in pixels (a whole
    // number).
    sizes: vec4<f32>,
}

@group(0) @binding(0) var<uniform> outline: Outline;
// The depth of the selected meshes: the mask.
@group(0) @binding(1) var shape: texture_depth_2d;
// The depth of the whole scene, to tell the hidden parts of the selection.
@group(0) @binding(2) var scene: texture_depth_2d;
// For each pixel, the offset along its row to the nearest pixel of the mask.
@group(0) @binding(3) var rows: texture_2d<i32>;
// For each pixel, the offset to the nearest pixel of the mask.
@group(0) @binding(4) var nearest: texture_2d<i32>;
// For each pixel, the distance along its row to the nearest pixel far from the mask.
@group(0) @binding(5) var away: texture_2d<i32>;
// For each tile of 8 by 8 pixels, whether the mask has a pixel in it.
@group(0) @binding(6) var tiles: texture_2d<u32>;
// For each tile, whether the mask has a pixel within the radius of it.
@group(0) @binding(7) var near_tiles: texture_2d<u32>;
// For each tile, whether a pixel far from the mask is within the radius of it.
@group(0) @binding(8) var near_away_tiles: texture_2d<u32>;

// The side of a tile in pixels. Most of the picture is far from the selection: the passes
// over its pixels stop at once where their tile says so.
const TILE: i32 = 8;

// What an offset is when nothing is within the radius.
const NONE: i32 = -128;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // One triangle that covers the picture.
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u)) * 4.0 - 1.0;
    return vec4<f32>(corner, 0.0, 1.0);
}

fn radius() -> i32 {
    return i32(outline.sizes.y);
}

fn inside(at: vec2<i32>, size: vec2<i32>) -> bool {
    return all(at >= vec2<i32>(0)) && all(at < size);
}

fn in_mask(at: vec2<i32>, size: vec2<i32>) -> bool {
    return inside(at, size) && textureLoad(shape, at, 0) < 1.0;
}

// The square of the distance to the nearest pixel of the mask; more than the radius's
// square when none is within the radius.
fn distance_squared(offset: vec2<i32>) -> i32 {
    if offset.x == NONE {
        return 0x7fffffff;
    }
    return dot(offset, offset);
}

// Pass 0: whether the mask has a pixel in a tile.
@fragment
fn fs_tiles(@builtin(position) position: vec4<f32>) -> @location(0) u32 {
    let corner = vec2<i32>(position.xy) * TILE;
    let size = vec2<i32>(textureDimensions(shape));
    for (var y = 0; y < TILE; y++) {
        for (var x = 0; x < TILE; x++) {
            if in_mask(corner + vec2<i32>(x, y), size) {
                return 1u;
            }
        }
    }
    return 0u;
}

// Pass 0', and pass 2'': whether a tile within the radius of a tile is flagged in `tiles`.
@fragment
fn fs_near_tiles(@builtin(position) position: vec4<f32>) -> @location(0) u32 {
    let here = vec2<i32>(position.xy);
    let size = vec2<i32>(textureDimensions(tiles));
    let reach = radius() / TILE + 1;
    for (var y = -reach; y <= reach; y++) {
        for (var x = -reach; x <= reach; x++) {
            let at = here + vec2<i32>(x, y);
            if inside(at, size) && textureLoad(tiles, at, 0).x != 0u {
                return 1u;
            }
        }
    }
    return 0u;
}

// Whether the mask may have a pixel within the radius of a pixel.
fn is_near(here: vec2<i32>) -> bool {
    return textureLoad(near_tiles, here / TILE, 0).x != 0u;
}

// Pass 1: along the row, the offset to the nearest pixel of the mask.
@fragment
fn fs_rows(@builtin(position) position: vec4<f32>) -> @location(0) i32 {
    let here = vec2<i32>(position.xy);
    if !is_near(here) {
        return NONE;
    }
    let size = vec2<i32>(textureDimensions(shape));
    for (var step = 0; step <= radius(); step++) {
        if in_mask(here + vec2<i32>(step, 0), size) {
            return step;
        }
        if in_mask(here - vec2<i32>(step, 0), size) {
            return -step;
        }
    }
    return NONE;
}

// The offset along the row of `at`, or NONE beyond the picture.
fn row_offset(at: vec2<i32>, size: vec2<i32>) -> i32 {
    if !inside(at, size) {
        return NONE;
    }
    return textureLoad(rows, at, 0).x;
}

// Pass 2: along the column, the offset to the nearest pixel of the mask of all rows. The
// rows are taken outward from the pixel's own, until they are further than the nearest
// found.
@fragment
fn fs_nearest(@builtin(position) position: vec4<f32>) -> @location(0) vec2<i32> {
    let here = vec2<i32>(position.xy);
    let size = vec2<i32>(textureDimensions(rows));
    let r = radius();
    var best = vec2<i32>(NONE, NONE);
    if !is_near(here) {
        return best;
    }
    var best_squared = r * r + 1;
    for (var step = 0; step <= r && step * step < best_squared; step++) {
        for (var side = -1; side <= 1; side += 2) {
            let dy = step * side;
            let dx = row_offset(here + vec2<i32>(0, dy), size);
            if dx != NONE && dx * dx + dy * dy < best_squared {
                best_squared = dx * dx + dy * dy;
                best = vec2<i32>(dx, dy);
            }
        }
    }
    return best;
}

// Whether a pixel is further than the radius from the mask. Beyond the picture's edge is.
fn is_away(at: vec2<i32>, size: vec2<i32>) -> bool {
    if !inside(at, size) {
        return true;
    }
    let r = radius();
    return distance_squared(textureLoad(nearest, at, 0).xy) > r * r;
}

// Pass 2': whether a tile has a pixel far from the mask. A tile at the picture's edge
// has, since beyond the edge is far from the mask.
@fragment
fn fs_away_tiles(@builtin(position) position: vec4<f32>) -> @location(0) u32 {
    let corner = vec2<i32>(position.xy) * TILE;
    let size = vec2<i32>(textureDimensions(nearest));
    if any(corner == vec2<i32>(0)) || any(corner + TILE >= size) {
        return 1u;
    }
    for (var y = 0; y < TILE; y++) {
        for (var x = 0; x < TILE; x++) {
            if is_away(corner + vec2<i32>(x, y), size) {
                return 1u;
            }
        }
    }
    return 0u;
}

// Whether a pixel far from the mask may be within the radius of a pixel.
fn is_near_away(here: vec2<i32>) -> bool {
    return textureLoad(near_away_tiles, here / TILE, 0).x != 0u;
}

// Pass 3: along the row, the distance to the nearest pixel far from the mask.
@fragment
fn fs_away(@builtin(position) position: vec4<f32>) -> @location(0) i32 {
    let here = vec2<i32>(position.xy);
    if !is_near(here) {
        return 0;
    }
    if !is_near_away(here) {
        return NONE;
    }
    let size = vec2<i32>(textureDimensions(nearest));
    for (var step = 0; step <= radius(); step++) {
        let right = is_away(here + vec2<i32>(step, 0), size);
        if right || is_away(here - vec2<i32>(step, 0), size) {
            return step;
        }
    }
    return NONE;
}

// The distance to the nearest pixel far from the mask, along the columns of pass 3, or -1
// when none is within the radius: then the pixel is inside the closed shape. The rows are
// taken outward, as in pass 2.
fn distance_away(here: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(away));
    let r = radius();
    var best_squared = r * r + 1;
    for (var step = 0; step <= r && step * step < best_squared; step++) {
        for (var side = -1; side <= 1; side += 2) {
            let at = here + vec2<i32>(0, step * side);
            // Beyond the picture's edge is far from the mask.
            var dx = 0;
            if inside(at, size) {
                dx = textureLoad(away, at, 0).x;
            }
            if dx != NONE {
                best_squared = min(best_squared, dx * dx + step * step);
            }
        }
    }
    if best_squared > r * r {
        return -1.0;
    }
    return sqrt(f32(best_squared));
}

// Whether the selection is seen at a pixel of the mask, or hidden behind something else.
fn is_seen(at: vec2<i32>) -> bool {
    return textureLoad(shape, at, 0) <= textureLoad(scene, at, 0) + 1e-7;
}

// Pass 4: the line, outside the closed shape, premultiplied.
@fragment
fn fs_line(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let here = vec2<i32>(position.xy);
    if !is_near(here) {
        discard;
    }
    let offset = textureLoad(nearest, here, 0).xy;
    let squared = distance_squared(offset);
    let r = radius();
    // On the mask, or far from it.
    if squared == 0 || squared > r * r {
        discard;
    }
    // Deep inside the closed shape.
    if !is_near_away(here) {
        discard;
    }
    let to_away = distance_away(here);
    if to_away < 0.0 {
        discard;
    }
    // How far the pixel's centre is out from the closed shape: where the closing changes
    // nothing, the distance to the mask. The shape's edge lies half a pixel out from the
    // centres of its last pixels, so a pixel at `out` from them is covered from
    // `out - 0.5` to `out + 0.5`.
    let out = f32(r + 1) - to_away;
    let width = outline.sizes.x;
    let coverage = clamp(out, 0.0, 1.0) * clamp(width + 1.0 - out, 0.0, 1.0);
    var alpha = coverage;
    if !is_seen(here + offset) {
        alpha *= outline.colour.a;
    }
    if alpha <= 0.0 {
        discard;
    }
    return vec4<f32>(outline.colour.rgb * alpha, alpha);
}
