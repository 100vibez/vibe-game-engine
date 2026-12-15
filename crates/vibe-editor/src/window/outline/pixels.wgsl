// The pass of `tiles.wgsl` over the picture's own pixels (REQ-EDITOR-240): how much of each
// pixel of the tiles near the closed shape's edge the line covers. It follows `tiles.wgsl` in
// the same shader.

// Whether the selection is seen at a pixel of the mask, or hidden behind something else.
fn is_seen(at: vec2<i32>) -> bool {
    return textureLoad(shape, at, 0) <= textureLoad(scene, at, 0) + 1e-7;
}

// The most pixels across the block of a workgroup of the line and the distance around it
// that it looks for the mask: 8 and 8 on each side.
const BLOCK: i32 = 8 + 2 * 8;
// Whether each pixel of the block and around it is in the mask.
var<workgroup> block_mask: array<u32, BLOCK * BLOCK>;

// The distance of the cell `at` to the nearest cell of the mask, up to the radius and 1.
fn cell_mask_distance(at: vec2<i32>) -> f32 {
    let r = radius();
    let squared = distance_squared(nearest_offset(clamp(at, vec2<i32>(0), cells() - 1)));
    return select(sqrt(f32(squared)), f32(r + 1), squared > r * r);
}

// The place of the pixel `at` among the centres of the cells: the cell below and left of it,
// and how far it is towards the next ones.
fn place_among_cells(at: vec2<i32>) -> vec4<f32> {
    let place = (vec2<f32>(at) + 0.5) / f32(factor()) - 0.5;
    return vec4<f32>(floor(place), place - floor(place));
}

// A value of the cells, read at the pixel between the centres of the four nearest cells.
fn between_cells(place: vec4<f32>, a: f32, b: f32, c: f32, d: f32) -> f32 {
    return mix(mix(a, b, place.z), mix(c, d, place.z), place.w);
}

// How far the pixel `at` is out from the closed shape in cells: its distance to the cells
// far from the mask, read between the centres of the four nearest cells, from the radius
// and 1.
fn cells_out_of_closed_shape(at: vec2<i32>) -> f32 {
    let place = place_among_cells(at);
    let low = vec2<i32>(place.xy);
    let a = closing_distance(low);
    let b = closing_distance(low + vec2<i32>(1, 0));
    let c = closing_distance(low + vec2<i32>(0, 1));
    let d = closing_distance(low + vec2<i32>(1, 1));
    return f32(radius() + 1) - between_cells(place, a, b, c, d);
}

// How far the pixel `at` is out from the mask in cells, read the same way.
fn cells_out_of_mask(at: vec2<i32>) -> f32 {
    let place = place_among_cells(at);
    let low = vec2<i32>(place.xy);
    let a = cell_mask_distance(low);
    let b = cell_mask_distance(low + vec2<i32>(1, 0));
    let c = cell_mask_distance(low + vec2<i32>(0, 1));
    let d = cell_mask_distance(low + vec2<i32>(1, 1));
    return between_cells(place, a, b, c, d);
}

// How far the pixel `at` is out from the closed shape, in pixels between pixel centres, as
// the cells give it. A cell's centre `F` cells out from the shape lies `factor * (F - 1/2)`
// pixels out from its edge, and a pixel's centre half a pixel more than its edge.
fn out_of_closed_shape(at: vec2<i32>) -> f32 {
    let f = f32(factor());
    return f * (cells_out_of_closed_shape(at) - 0.5) + 0.5;
}

// A pixel of the mask in the cell `cell` of the mask.
fn mask_pixel_of(cell: vec2<i32>) -> vec2<i32> {
    let f = factor();
    for (var y = 0; y < f; y++) {
        for (var x = 0; x < f; x++) {
            if in_mask(cell * f + vec2<i32>(x, y)) {
                return cell * f + vec2<i32>(x, y);
            }
        }
    }
    return clamp(cell * f, vec2<i32>(0), picture() - 1);
}

// Whether the line may cover a pixel that is `out` pixels out from the closed shape, as the
// cells give it: outside the shape, and no further out than the line's width and the margins
// by which the cells may be off.
fn may_be_on_line(out: f32) -> bool {
    return out > outline.grid.w && out <= outline.sizes.x + 1.0 + 2.0 * outline.grid.z;
}

// How much of the pixel `at` the line covers, and how opaque it is there; `out` is how far
// out from the closed shape the cells put it. `here` is its place in `block_mask`, whose
// rows are `side` long.
fn coverage(at: vec2<i32>, here: vec2<i32>, side: i32, cells_out: f32) -> f32 {
    let f = factor();
    var out = cells_out;
    var nearest_mask = vec2<i32>(-1);
    if f > 1 {
        // Near the mask, the exact distance to it at the pixels: the cells' mask reaches
        // up to a pixel further out than the pixels'.
        let h = i32(outline.grid.y);
        var to_mask = 0x7fffffff;
        for (var y = -h; y <= h; y++) {
            for (var x = -h; x <= h; x++) {
                let squared = x * x + y * y;
                let index = (here.y + y) * side + here.x + x;
                if squared < to_mask && block_mask[index] != 0u {
                    to_mask = squared;
                    nearest_mask = at + vec2<i32>(x, y);
                }
            }
        }
        // How much nearer the closing brings the shape's edge than the mask, as the cells
        // give it: 0 where it changes nothing.
        let closer = f32(f) * max(cells_out_of_mask(at) - cells_out_of_closed_shape(at), 0.0);
        if to_mask <= h * h {
            // The exact distance to the mask, less that: where the closing changes nothing,
            // the line is that of the pixels.
            out = sqrt(f32(to_mask)) - closer;
        } else if closer > 0.5 {
            // Across a closed gap, further from the mask than the line reaches.
            out += outline.grid.z;
        } else {
            // Further from the mask than the line reaches, and the closing changes nothing.
            return 0.0;
        }
    } else {
        // The cells are the pixels: the exact distance to the mask, where the closing does
        // not bring the shape's edge nearer. The distance to the far cells alone measures to
        // their centres, which lie from r to r + 1 out, and reads up to a pixel more.
        let offset = nearest_offset(at);
        let squared = distance_squared(offset);
        if squared <= radius() * radius() {
            out = min(out, sqrt(f32(squared)));
        }
    }
    let width = outline.sizes.x;
    let alpha = clamp(out, 0.0, 1.0) * clamp(width + 1.0 - out, 0.0, 1.0);
    if alpha <= 0.0 {
        return 0.0;
    }
    if nearest_mask.x < 0 {
        let cell = at / f;
        let offset = nearest_offset(cell);
        if offset.x == NONE {
            return 0.0;
        }
        nearest_mask = mask_pixel_of(cell + offset);
    }
    return select(alpha * outline.colour.a, alpha, is_seen(nearest_mask));
}

// Whether a pixel of the workgroup's block may be on the line.
var<workgroup> any_on_line: atomic<u32>;

// Pass 8, over the pixels of the tiles of list B, a block of 8 by 8 pixels to a workgroup:
// how much of each pixel the line covers.
@compute @workgroup_size(8, 8)
fn cs_line(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) thread: u32,
    @builtin(local_invocation_id) local3: vec3<u32>,
) {
    let f = u32(factor());
    let block_slot = slot_of(group);
    let slot = block_slot / (f * f);
    if slot >= tiles_b[0] {
        return;
    }
    let sub = i32(block_slot % (f * f));
    let corner = corner_of(tiles_b[1u + slot]) * factor() + vec2<i32>(sub % factor(), sub / factor()) * 8;
    let h = i32(outline.grid.y);
    let side = 8 + 2 * h;
    let at = corner + vec2<i32>(local3.xy);
    // Most pixels of the tiles near the closed shape's edge are further from it than the
    // line reaches: they read the cells only.
    let cells_out = out_of_closed_shape(at);
    let candidate = inside(at, picture()) && may_be_on_line(cells_out) && !in_mask(at);
    if thread == 0u {
        atomicStore(&any_on_line, 0u);
    }
    workgroupBarrier();
    if candidate {
        atomicOr(&any_on_line, 1u);
    }
    workgroupBarrier();
    let needed = f > 1u && atomicLoad(&any_on_line) != 0u;
    if needed {
        for (var k = 0; k < 9; k++) {
            let i = i32(thread) + 64 * k;
            if i < side * side {
                block_mask[i] = select(0u, 1u, in_mask(corner - h + vec2<i32>(i % side, i / side)));
            }
        }
    }
    workgroupBarrier();
    if !inside(at, picture()) {
        return;
    }
    var alpha = 0.0;
    if candidate {
        alpha = coverage(at, vec2<i32>(local3.xy) + h, side, cells_out);
    }
    textureStore(line_out, at, vec4<f32>(alpha, 0.0, 0.0, 0.0));
}
