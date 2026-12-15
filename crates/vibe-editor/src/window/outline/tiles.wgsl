// The passes that work out the distances, over tiles of 8 by 8 pixels (REQ-EDITOR-240).
// The tiles near the mask go into list A, and those of them near a pixel far from the mask
// into list B; the passes over pixels are dispatched for the tiles of a list only. A list
// holds its count first, then its tiles.

// The counts of the lists, and the arguments of the indirect dispatches and draw.
struct Lists {
    count_a: atomic<u32>,
    count_b: atomic<u32>,
    a_x: u32,
    a_y: u32,
    a_z: u32,
    b_x: u32,
    b_y: u32,
    b_z: u32,
    vertices: u32,
    instances: u32,
    first_vertex: u32,
    first_instance: u32,
}

@group(0) @binding(6) var<storage, read_write> flags: array<vec4<u32>>;
@group(0) @binding(7) var<storage, read_write> lists: Lists;
@group(0) @binding(8) var<storage, read_write> list_a: array<u32>;
@group(0) @binding(9) var<storage, read_write> list_b: array<u32>;
@group(0) @binding(10) var rows_out: texture_storage_2d<r32sint, write>;
@group(0) @binding(11) var nearest_out: texture_storage_2d<rg32sint, write>;
@group(0) @binding(12) var away_out: texture_storage_2d<r32sint, write>;

// The most workgroups of a dispatch across; more go down.
const WIDE: u32 = 32768u;

var<workgroup> any_in: atomic<u32>;
var<workgroup> all_in: atomic<u32>;

// Pass 1, one workgroup for each tile: whether it has a pixel of the mask, and whether all
// its pixels are.
@compute @workgroup_size(8, 8)
fn cs_classify(
    @builtin(workgroup_id) tile: vec3<u32>,
    @builtin(local_invocation_id) local: vec3<u32>,
) {
    if all(local.xy == vec2<u32>(0u)) {
        atomicStore(&any_in, 0u);
        atomicStore(&all_in, 1u);
    }
    workgroupBarrier();
    let at = vec2<i32>(tile.xy) * TILE + vec2<i32>(local.xy);
    if in_mask(at) {
        atomicOr(&any_in, 1u);
    } else {
        atomicAnd(&all_in, 0u);
    }
    workgroupBarrier();
    if all(local.xy == vec2<u32>(0u)) {
        let found = select(0u, ANY, atomicLoad(&any_in) != 0u);
        let whole = select(0u, ALL, atomicLoad(&all_in) != 0u);
        flags[tile_index(vec2<i32>(tile.xy))].x = found | whole;
    }
}

// Whether a tile within the radius of `tile` has a pixel of the mask (`away` false), or a
// pixel far from it (`away` true).
fn near_flag(tile: vec2<i32>, away: bool) -> bool {
    let reach = radius() / TILE + 1;
    for (var y = -reach; y <= reach; y++) {
        for (var x = -reach; x <= reach; x++) {
            let other = tile + vec2<i32>(x, y);
            if !inside(other, tiles_across()) {
                continue;
            }
            // Only the words that the passes before wrote.
            let index = tile_index(other);
            var found = flags[index].x & ANY;
            if away {
                found = (flags[index].y | flags[index].z) & AWAY;
            }
            if found != 0u {
                return true;
            }
        }
    }
    return false;
}

// The tile of the thread `id` of a pass with one thread for each tile, if there is one.
fn tile_of_thread(id: u32) -> vec2<i32> {
    let across = u32(tiles_across().x);
    let count = across * u32(tiles_across().y);
    if id >= count {
        return vec2<i32>(-1);
    }
    return vec2<i32>(i32(id % across), i32(id / across));
}

// Pass 2, one thread for each tile: whether the mask is near; the tiles near it and not
// wholly in it go into list A. A tile far from the mask, or at the picture's edge, has
// pixels far from the mask.
@compute @workgroup_size(64)
fn cs_near(@builtin(global_invocation_id) id: vec3<u32>) {
    let tile = tile_of_thread(id.x);
    if tile.x < 0 {
        return;
    }
    let near = near_flag(tile, false);
    let edge = any(tile == vec2<i32>(0)) || any(tile == tiles_across() - 1);
    var found = select(0u, NEAR, near);
    if !near || edge {
        found |= AWAY;
    }
    let index = tile_index(tile);
    flags[index].y = found;
    // Set again by pass 5 for the tiles of list A that have a pixel far from the mask.
    flags[index].z = 0u;
    if near && (flags[index].x & ALL) == 0u {
        list_a[1u + atomicAdd(&lists.count_a, 1u)] = index;
    }
}

// Pass 3, one thread for each tile: whether a pixel far from the mask is near; the tiles of
// list A near one go into list B.
@compute @workgroup_size(64)
fn cs_near_away(@builtin(global_invocation_id) id: vec3<u32>) {
    let tile = tile_of_thread(id.x);
    if tile.x < 0 {
        return;
    }
    let index = tile_index(tile);
    let near_away = near_flag(tile, true);
    flags[index].w = select(0u, NEAR_AWAY, near_away);
    if near_away && (flags[index].y & NEAR) != 0u && (flags[index].x & ALL) == 0u {
        list_b[1u + atomicAdd(&lists.count_b, 1u)] = index;
    }
}

// The arguments of the dispatches over list A, and of those over list B with the draw of
// the line, from their counts.
@compute @workgroup_size(1)
fn cs_arguments_a() {
    let count = atomicLoad(&lists.count_a);
    list_a[0] = count;
    lists.a_x = min(count, WIDE);
    lists.a_y = (count + WIDE - 1u) / WIDE;
    lists.a_z = 1u;
}

@compute @workgroup_size(1)
fn cs_arguments_b() {
    let count = atomicLoad(&lists.count_b);
    list_b[0] = count;
    lists.b_x = min(count, WIDE);
    lists.b_y = (count + WIDE - 1u) / WIDE;
    lists.b_z = 1u;
    lists.vertices = 6u;
    lists.instances = count;
    lists.first_vertex = 0u;
    lists.first_instance = 0u;
}

@group(0) @binding(13) var line_out: texture_storage_2d<r32float, write>;
// The lists again, read only: the passes over their tiles read them, and a count read from
// them is the same for a whole workgroup.
@group(0) @binding(14) var<storage, read> tiles_a: array<u32>;
@group(0) @binding(15) var<storage, read> tiles_b: array<u32>;

// The values of a strip of pixels along the rows or the columns of a tile, kept in the
// workgroup's shared memory: the 8 rows or columns of the tile, each `8 + 2r` long.
var<workgroup> strip: array<i32, TILE * STRIP>;

// The slot in a list of the workgroup `group` of a dispatch over it.
fn slot_of(group: vec3<u32>) -> u32 {
    return group.y * WIDE + group.x;
}

// The corner of the tile `index`.
fn corner_of(index: u32) -> vec2<i32> {
    let across = u32(tiles_across().x);
    return vec2<i32>(i32(index % across), i32(index / across)) * TILE;
}

// Where the value `i` of the strip lies: along the rows of the tile at `corner`
// (`along_rows`), each of `8 + 2r`, or along its columns.
fn strip_pixel(corner: vec2<i32>, i: i32, along_rows: bool) -> vec2<i32> {
    let length = TILE + 2 * radius();
    let along = i % length - radius();
    let across = i / length;
    if along_rows {
        return corner + vec2<i32>(along, across);
    }
    return corner + vec2<i32>(across, along);
}

// The value of the strip at `step` along the line of `local`, from its own pixel.
fn strip_at(local: vec2<i32>, step: i32, along_rows: bool) -> i32 {
    let length = TILE + 2 * radius();
    if along_rows {
        return strip[local.y * length + local.x + radius() + step];
    }
    return strip[local.x * length + local.y + radius() + step];
}

// The number of values in a strip.
fn strip_count() -> i32 {
    return TILE * (TILE + 2 * radius());
}

// How many values of a strip a thread loads at most: a fixed count, so that the loads are
// issued together rather than one after the other.
const LOADS: i32 = (TILE * STRIP + 63) / 64;

// Pass 4, over list A: along the row, the offset to the nearest pixel of the mask.
@compute @workgroup_size(8, 8)
fn cs_rows(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) thread: u32,
    @builtin(local_invocation_id) local3: vec3<u32>,
) {
    let slot = slot_of(group);
    if slot >= tiles_a[0] {
        return;
    }
    let corner = corner_of(tiles_a[1u + slot]);
    let count = strip_count();
    for (var k = 0; k < LOADS; k++) {
        let i = i32(thread) + 64 * k;
        if i < count {
            strip[i] = select(0, 1, in_mask(strip_pixel(corner, i, true)));
        }
    }
    workgroupBarrier();
    let local = vec2<i32>(local3.xy);
    var found = NONE;
    for (var step = 0; step <= radius(); step++) {
        if strip_at(local, step, true) != 0 {
            found = step;
            break;
        }
        if strip_at(local, -step, true) != 0 {
            found = -step;
            break;
        }
    }
    textureStore(rows_out, corner + local, vec4<i32>(found, 0, 0, 0));
}

// Pass 5, over list A: along the column, the offset to the nearest pixel of the mask, the
// rows taken outward until they are further than the nearest found. A pixel further than
// the radius marks its tile as having one far from the mask.
@compute @workgroup_size(8, 8)
fn cs_nearest(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) thread: u32,
    @builtin(local_invocation_id) local3: vec3<u32>,
) {
    let slot = slot_of(group);
    if slot >= tiles_a[0] {
        return;
    }
    let index = tiles_a[1u + slot];
    let corner = corner_of(index);
    let count = strip_count();
    for (var k = 0; k < LOADS; k++) {
        let i = i32(thread) + 64 * k;
        if i < count {
            strip[i] = row_offset(strip_pixel(corner, i, false));
        }
    }
    workgroupBarrier();
    let local = vec2<i32>(local3.xy);
    let r = radius();
    var best = vec2<i32>(NONE);
    var best_squared = r * r + 1;
    for (var step = 0; step <= r && step * step < best_squared; step++) {
        for (var side = -1; side <= 1; side += 2) {
            let dy = step * side;
            let dx = strip_at(local, dy, false);
            if dx != NONE && dx * dx + dy * dy < best_squared {
                best_squared = dx * dx + dy * dy;
                best = vec2<i32>(dx, dy);
            }
        }
    }
    textureStore(nearest_out, corner + local, vec4<i32>(best, 0, 0));
    if best.x == NONE && inside(corner + local, picture()) {
        // Every thread that writes, writes the same.
        flags[index].z = AWAY;
    }
}

// Pass 6, over list B: along the row, the distance to the nearest pixel far from the mask.
@compute @workgroup_size(8, 8)
fn cs_away(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) thread: u32,
    @builtin(local_invocation_id) local3: vec3<u32>,
) {
    let slot = slot_of(group);
    if slot >= tiles_b[0] {
        return;
    }
    let corner = corner_of(tiles_b[1u + slot]);
    let count = strip_count();
    for (var k = 0; k < LOADS; k++) {
        let i = i32(thread) + 64 * k;
        if i < count {
            strip[i] = select(0, 1, is_away(strip_pixel(corner, i, true)));
        }
    }
    workgroupBarrier();
    let local = vec2<i32>(local3.xy);
    var found = NONE;
    for (var step = 0; step <= radius(); step++) {
        if strip_at(local, step, true) != 0 || strip_at(local, -step, true) != 0 {
            found = step;
            break;
        }
    }
    textureStore(away_out, corner + local, vec4<i32>(found, 0, 0, 0));
}

// Whether the selection is seen at a pixel of the mask, or hidden behind something else.
fn is_seen(at: vec2<i32>) -> bool {
    return textureLoad(shape, at, 0) <= textureLoad(scene, at, 0) + 1e-7;
}

// How much of a pixel the line covers, and how opaque it is there; 0 off the line. The
// pixel is in a tile of list B, whose column strip of distances along the rows to the
// pixels far from the mask is in `strip`.
fn coverage(at: vec2<i32>, local: vec2<i32>) -> f32 {
    let offset = nearest_offset(at);
    let squared = distance_squared(offset);
    let r = radius();
    // In the mask, or far from it.
    if squared == 0 || squared > r * r || !inside(at, picture()) {
        return 0.0;
    }
    // Along the column, the distance to the nearest pixel far from the mask, taken
    // outward; none within the radius means inside the closed shape.
    var best_squared = r * r + 1;
    for (var step = 0; step <= r && step * step < best_squared; step++) {
        for (var side = -1; side <= 1; side += 2) {
            let dx = strip_at(local, step * side, false);
            if dx != NONE {
                best_squared = min(best_squared, dx * dx + step * step);
            }
        }
    }
    if best_squared > r * r {
        return 0.0;
    }
    // How far the pixel's centre is out from the closed shape: where the closing changes
    // nothing, the distance to the mask. The shape's edge lies half a pixel out from the
    // centres of its last pixels, so a pixel at `out` from them is covered from
    // `out - 0.5` to `out + 0.5`.
    let out = f32(r + 1) - sqrt(f32(best_squared));
    let width = outline.sizes.x;
    let alpha = clamp(out, 0.0, 1.0) * clamp(width + 1.0 - out, 0.0, 1.0);
    return select(alpha * outline.colour.a, alpha, is_seen(at + offset));
}

// Pass 7, over list B: the line's coverage of each pixel.
@compute @workgroup_size(8, 8)
fn cs_line(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) thread: u32,
    @builtin(local_invocation_id) local3: vec3<u32>,
) {
    let slot = slot_of(group);
    if slot >= tiles_b[0] {
        return;
    }
    let corner = corner_of(tiles_b[1u + slot]);
    let count = strip_count();
    for (var k = 0; k < LOADS; k++) {
        let i = i32(thread) + 64 * k;
        if i < count {
            strip[i] = away_offset(strip_pixel(corner, i, false));
        }
    }
    workgroupBarrier();
    let local = vec2<i32>(local3.xy);
    let at = corner + local;
    textureStore(line_out, at, vec4<f32>(coverage(at, local), 0.0, 0.0, 0.0));
}
