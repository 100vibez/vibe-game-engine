// Reading the light of the probes at the surfaces around the camera (ADR-0191). Joined with
// probe_tables.wgsl and probes.wgsl.

// The last part of a level over which the light passes to the next one (`gi/surfaces.rs`).
const LEVEL_OVERLAP: f32 = 0.2;
// A share of the clock of the cells (`gi/surfaces/fade.rs`), and the bits of a time.
const WHOLE_SHARE: f32 = 1024.0;
const TIME_MASK: u32 = 0xffffffu;
const CELL_COMES: u32 = 1u;
const CELL_LEAVES: u32 = 2u;
const CELL_WAITS: u32 = 3u;
// In a row: narrower cells are in the place of this one, and it has the width for its room.
const LEADS_ON: u32 = 1u << (LEVEL_BITS + 2u);
const OF_ROOM: u32 = 2u << (LEVEL_BITS + 2u);

/// The level of a place, and how much the next one counts there.
struct SurfaceLevel {
    level: u32,
    next: f32,
}

fn surface_level(position: vec3<f32>) -> SurfaceLevel {
    let away = distance(probe_tables.eye, position);
    let level = level_of_distance(away);
    if level == LAST_LEVEL {
        return SurfaceLevel(level, 0.0);
    }
    let part = away * PART_OF_DISTANCE / surface_spacing(level);
    return SurfaceLevel(level, clamp((part - 1.0 + LEVEL_OVERLAP) / LEVEL_OVERLAP, 0.0, 1.0));
}

/// The first row in which a cell can be, as `row_of` in `gi/surfaces/tables.rs`.
fn first_surface_row(level: u32, at: vec3<i32>) -> u32 {
    var hash = level * 0x9e3779b9u;
    for (var i = 0u; i < 3u; i = i + 1u) {
        hash = (hash ^ bitcast<u32>(at[i])) * 0x85ebca6bu;
        hash ^= hash >> 15u;
    }
    return hash & (SURFACE_ROWS - 1u);
}

/// The row of a cell, or `SURFACE_ROWS` when it has no probes.
fn surface_row(level: u32, at: vec3<i32>) -> u32 {
    var row = first_surface_row(level, at);
    // The table is at most half full, and has a free row long before the end.
    for (var step = 0u; step < SURFACE_ROWS; step = step + 1u) {
        let state = probe_tables.rows[row].state;
        if state == NO_CELL {
            break;
        }
        if (state & ((1u << LEVEL_BITS) - 1u)) == level && all(probe_tables.rows[row].at == at) {
            return row;
        }
        row = (row + 1u) & (SURFACE_ROWS - 1u);
    }
    return SURFACE_ROWS;
}

/// How much a cell counts, from 0 to 1. One that comes or goes counts more or less in each frame,
/// so that the picture does not change at once (ADR-0184).
fn surface_share(row: u32) -> f32 {
    if row >= SURFACE_ROWS {
        return 0.0;
    }
    let state = probe_tables.rows[row].state;
    let kind = (state >> LEVEL_BITS) & 3u;
    let time = state >> (LEVEL_BITS + 4u);
    if kind == CELL_WAITS {
        return 0.0;
    }
    if kind == CELL_COMES {
        return min(f32((probe_tables.clock - time) & TIME_MASK) / WHOLE_SHARE, 1.0);
    }
    if kind == CELL_LEAVES {
        let left = (time - probe_tables.clock) & TIME_MASK;
        return select(min(f32(left) / WHOLE_SHARE, 1.0), 0.0, left > TIME_MASK / 2u);
    }
    return 1.0;
}

/// A place in a cell of probes at surfaces.
struct SurfaceCell {
    row: u32,
    level: u32,
    // The cell, and the place in it.
    at: vec3<i32>,
    between: vec3<f32>,
}

/// The cell of `level` around a place.
fn surface_cell(level: u32, place: vec3<f32>) -> SurfaceCell {
    let scaled = (place - LATTICE_AT) / surface_spacing(level);
    let at = vec3<i32>(floor(scaled));
    return SurfaceCell(surface_row(level, at), level, at, scaled - floor(scaled));
}

/// The narrowest level of the cells at a place whose level by its distance is `level`: under a
/// roof, wide cells lead on to narrower ones. The light is read away from the place by `way` for
/// each metre of the width of a cell, and at most for `most` metres.
fn narrowest_level(level: u32, position: vec3<f32>, way: vec3<f32>, most: f32) -> u32 {
    var narrowest = level;
    while narrowest > 0u {
        let cell = surface_cell(narrowest, position + way * min(surface_spacing(narrowest), most));
        if cell.row >= SURFACE_ROWS {
            break;
        }
        if (probe_tables.rows[cell.row].state & LEADS_ON) == 0u {
            break;
        }
        narrowest -= 1u;
    }
    return narrowest;
}

/// The probe at corner `i` of a cell, and how much it counts, as `probe_of_corner` (probes.wgsl).
fn probe_of_surface(
    which: ProbeSet,
    cell: SurfaceCell,
    position: vec3<f32>,
    biased: vec3<f32>,
    normal: vec3<f32>,
    i: u32,
    depth_size: vec2<f32>,
) -> ProbeOfCorner {
    let corner = vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u);
    let number = (probe_tables.rows[cell.row].probes[i >> 1u] >> (16u * (i & 1u))) & 0xffffu;
    let index = number & ~HIDDEN;
    let at = cell.at + vec3<i32>(corner);
    let state = probe_states[which.states + index];
    let current = !PROBE_RAYS || !begins_anew(state, index);
    let share = select(state.samples, 1.0, which.layer == 0);
    let measured = which.layer != 0 || state.samples >= 1.0;
    let named = all(state.cell == surface_name(cell.level, at));
    let in_sight = number < HIDDEN;
    let probe = LATTICE_AT + (vec3<f32>(at) + state.offset) * surface_spacing(cell.level);
    // No light comes to a surface from behind it: beside a window, a probe outside is there. The
    // share grows with the angle, or a line would show on round things.
    let before = clamp(5.0 * dot(normalize(probe - position), normal), 0.0, 1.0);
    let used = in_sight && measured && (state.flags & 1u) != 0u && named && current;
    let close = max(mix(1.0 - cell.between, cell.between, vec3<f32>(corner)), vec3<f32>(0.001));
    let kept = i32((state.flags & READS_OLD_DEPTHS) / READS_OLD_DEPTHS);
    let depth_layer = select(which.layer, kept, which.layer == SHOWN_LAYER);
    let seen = probe_visibility(index, depth_layer, probe, position, biased, normal, depth_size);
    return ProbeOfCorner(index, select(0.0, before * share * seen * close.x * close.y * close.z, used));
}

/// What a surface asks the probes for: its place, its normal, where the viewer is, and two
/// directions, unfolded.
struct AskedLight {
    position: vec3<f32>,
    normal: vec3<f32>,
    to_viewer: vec3<f32>,
    first: vec2<f32>,
    second: vec2<f32>,
    both: bool,
}

/// How far from its place a surface reads the light, for each metre of the width of a cell.
fn read_from(asked: AskedLight) -> vec3<f32> {
    return (asked.normal * 0.2 + asked.to_viewer * 0.8) * 0.225;
}

/// The light from the cell of `level` around a place, as `light_in_cage` (probes.wgsl). It is
/// trusted as far as the cell counts.
fn light_in_surface_cell(which: ProbeSet, level: u32, at: SurfaceLevel, asked: AskedLight) -> ProbeLight {
    let biased = asked.position + read_from(asked) * surface_spacing(level);
    let cell = surface_cell(level, biased);
    let trust = weight_of_cell(at, cell);
    if trust <= 0.0 {
        return ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    }
    let sum = sum_of_cell(which, cell, biased, asked);
    if sum.trust <= 0.0 {
        return ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    }
    let first = sum.first / sum.trust;
    return ProbeLight(first, select(first, sum.second / sum.trust, asked.both), trust);
}

/// The light from the cells beside that of `level` around a place, for one whose own cell is not
/// there yet or still comes: a wall that comes into view has about the light of the wall beside it,
/// and a wide cell can have its probes at a window. It is trusted as far as the one that counts most.
fn light_beside_surface_cell(which: ProbeSet, level: u32, asked: AskedLight) -> ProbeLight {
    let biased = asked.position + read_from(asked) * surface_spacing(level);
    let scaled = (biased - LATTICE_AT) / surface_spacing(level);
    let own = vec3<i32>(floor(scaled));
    var sum = ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    var trust = 0.0;
    for (var i = 0u; i < 6u; i = i + 1u) {
        let axis = vec3<u32>(i >> 1u) == vec3<u32>(0u, 1u, 2u);
        let at = own + select(vec3<i32>(0), vec3<i32>(i32(i & 1u) * 2 - 1), axis);
        let row = surface_row(level, at);
        let share = surface_share(row);
        if share <= 0.0 {
            continue;
        }
        let between = clamp(scaled - vec3<f32>(at), vec3<f32>(0.0), vec3<f32>(1.0));
        let light = sum_of_cell(which, SurfaceCell(row, level, at, between), biased, asked);
        sum = ProbeLight(sum.first + share * light.first, sum.second + share * light.second, sum.trust + share * light.trust);
        trust = max(trust, select(0.0, share, light.trust > 0.0));
    }
    let scale = 1.0 / max(sum.trust, 1e-9);
    let first = sum.first * scale;
    return ProbeLight(first, select(first, sum.second * scale, asked.both), trust);
}

/// The light of the probes of a cell times how much each counts, and the sum of these weights in
/// place of the trust.
fn sum_of_cell(which: ProbeSet, cell: SurfaceCell, biased: vec3<f32>, asked: AskedLight) -> ProbeLight {
    var sum = ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    let light_size = vec2<f32>(textureDimensions(probe_light));
    let depth_size = vec2<f32>(textureDimensions(probe_depth));
    let layer = select(which.layer, rays_layer, PROBE_RAYS);
    var weights = 0.0;
    for (var i = 0u; i < 8u; i = i + 1u) {
        let near = probe_of_surface(which, cell, asked.position, biased, asked.normal, i, depth_size);
        let first_uv = probe_uv(near.index, asked.first, PROBE_LIGHT_SIZE, light_size);
        sum.first += near.weight * textureSampleLevel(probe_light, probe_sampler, first_uv, layer, 0.0).rgb;
        if asked.both {
            let second_uv = probe_uv(near.index, asked.second, PROBE_LIGHT_SIZE, light_size);
            sum.second += near.weight * textureSampleLevel(probe_light, probe_sampler, second_uv, layer, 0.0).rgb;
        }
        weights += near.weight;
    }
    let scale = PROBE_LIGHT_UNIT * probe_grids.exposure;
    return ProbeLight(sum.first * scale, sum.second * scale, weights);
}

/// Adds a light to a sum of lights times their shares, as far as `sum` leaves room.
fn add_shared(sum: ProbeLight, light: ProbeLight) -> ProbeLight {
    let share = (1.0 - sum.trust) * light.trust;
    return ProbeLight(sum.first + share * light.first, sum.second + share * light.second, sum.trust + share);
}

/// How much a cell counts at a place, of what the narrower ones leave. Its light passes to the next
/// level with the distance, unless it has the width for its room.
///
/// The probes of a wide cell in a room can stand behind its walls. On the screen their light is
/// better than none, where a narrow cell is not there yet. A ray of the probes goes on instead
/// (`light_beyond_probes`), or it would carry the light of the open into the room from every place
/// that the camera does not see.
fn weight_of_cell(at: SurfaceLevel, cell: SurfaceCell) -> f32 {
    let share = surface_share(cell.row);
    if share <= 0.0 {
        return 0.0;
    }
    let state = probe_tables.rows[cell.row].state;
    if PROBE_RAYS && (state & LEADS_ON) != 0u {
        return 0.0;
    }
    let passes = cell.level == at.level && (state & OF_ROOM) == 0u;
    return select(share, share * (1.0 - at.next), passes);
}

/// Adds the light of the probes at surfaces: of the narrowest cells first, and under a roof of those
/// beside them where one is not there yet; then of each wider one as far as the narrower ones have no probes, or the light passes to it there.
fn add_surface_light(so_far: ProbeLight, which: ProbeSet, asked: AskedLight) -> ProbeLight {
    var sum = so_far;
    let at = surface_level(asked.position);
    let widest = min(at.level + 1u, LAST_LEVEL);
    let narrowest = narrowest_level(at.level, asked.position, read_from(asked), 1e9);
    for (var level = narrowest; level <= widest && sum.trust < 1.0; level = level + 1u) {
        sum = add_shared(sum, light_in_surface_cell(which, level, at, asked));
        if !PROBE_RAYS && level == narrowest && level < at.level && sum.trust < 1.0 {
            sum = add_shared(sum, light_beside_surface_cell(which, level, asked));
        }
    }
    // Far away, a small step of the camera is enough for a floor to read other cells than before.
    if !PROBE_RAYS && sum.trust < 1.0 {
        sum = add_shared(sum, light_beside_surface_cell(which, at.level, asked));
    }
    return sum;
}

/// `light_of_set` (probes_volumes.wgsl) in a scene with probes at its surfaces: the volumes count
/// first, then these probes, and the grid for what they leave.
fn light_with_surfaces(which: ProbeSet, asked: AskedLight) -> ProbeLight {
    let count = min(which.grid.volume_count, MAX_PROBE_VOLUMES);
    let covering = covering_volumes(asked.position, which);
    var sum = ProbeLight(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    for (var i = 0u; i < 3u; i = i + 1u) {
        if i == 2u {
            sum = add_surface_light(sum, which, asked);
        }
        let chosen = select(count, covering.chosen[min(i, 1u)], i < 2u);
        if sum.trust >= 1.0 || (i < 2u && chosen == count) {
            continue;
        }
        var near = light_in_cage(cage_of(chosen, which), asked.position, asked.normal, asked.to_viewer, asked.first, asked.second, asked.both);
        near.trust *= select(1.0, covering.weights[min(i, 1u)], i < 2u);
        sum = add_shared(sum, near);
    }
    let scale = 1.0 / max(sum.trust, 1e-6);
    return ProbeLight(sum.first * scale, sum.second * scale, sum.trust);
}
