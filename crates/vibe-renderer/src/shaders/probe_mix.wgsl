// The light of the probes as surfaces read it: what was measured, passed on evenly.
//
// While the picture passes from older probes (ADR-0140), the light of the copy and of the probes
// being measured is mixed here, so that surfaces read one set of probes (issue #1324). Whatever
// that light is, the shown light goes towards it by a small step in each frame, so that nothing
// that happens to the probes changes a part of the picture at once (ADR-0184).
//
// Only the light is mixed. What a probe sees, and where it stands, is read from one set: as it is
// measured now, or from the copy while the probe is of no use yet. With depths mixed from both, a
// probe behind an object that arrived seems to see half through it, and its light comes out as a
// bright patch on the dark side.

@group(0) @binding(0) var<uniform> probe_grids: ProbeGrids;
@group(0) @binding(1) var<storage, read_write> probe_states: array<ProbeState>;
// Layer 0 for the probes being measured, layer 1 for the copy.
@group(0) @binding(2) var light_sets: texture_2d_array<f32>;
@group(0) @binding(3) var light_picture: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var<storage, read> probe_tables: ProbeTables;
// The shown light, as in the picture, which cannot be read here: three numbers a pixel. They are
// whole floats: a small step would be lost in those of the picture.
@group(0) @binding(5) var<storage, read_write> shown_light: array<f32>;

// The depths of the probes being measured and of the copy.
@group(0) @binding(6) var probe_depth: texture_2d_array<f32>;
// The factor of the automatic exposure of the frame before (x).
@group(0) @binding(7) var<uniform> automatic: vec4<f32>;
// Not 0 when something that is shown is still on its way after the pass (`report.rs`).
@group(0) @binding(8) var<storage, read_write> on_its_way: atomic<u32>;

const PIXELS: u32 = 64u;

/// How much a probe counts in the picture, and the part of it that is newly measured.
struct Shares {
    whole: f32,
    new_part: f32,
}

fn of_use(state: ProbeState, cell: vec3<i32>) -> bool {
    return state.samples >= 1.0 && (state.flags & 1u) != 0u && all(state.cell == cell);
}

/// Whether the probes of the grid stand where those of the copy do.
fn same_grid() -> bool {
    let old = probe_grids.old;
    let now = probe_grids.now;
    return old.spacing == now.spacing && all(old.count == now.count);
}

/// How much the probe of the copy counts that stands where a probe being measured does, or 0.
/// The copy was the shown set. While its volumes are others, only its grid can be the same.
fn share_of_copy(index: u32, cell: vec3<i32>) -> f32 {
    let same_place = probe_grids.mixed != 0u || (index < VOLUME_PROBES_FROM && same_grid());
    let state = probe_states[probe_grids.old_states + index];
    let shown = (state.flags & 1u) != 0u && all(state.cell == cell);
    return select(0.0, state.samples, probe_grids.weight < 1.0 && same_place && shown);
}

/// The shares of a probe: each set counts by its weight, if the probe is of use in it.
fn shares_of(index: u32) -> Shares {
    let cell = probe_place(index).name;
    let copied = share_of_copy(index, cell);
    // When the scene changed, a probe looks for its place anew, and is of no use while it is in
    // a wall. Until then it is shown where it was.
    if !of_use(probe_states[index], cell) {
        return Shares(copied, select(0.0, 1.0, copied <= 0.0));
    }
    // A copy with its probes at other places is read apart.
    let weight = select(1.0, probe_grids.weight, probe_grids.mixed != 0u);
    let whole = (1.0 - weight) * copied + weight;
    return Shares(whole, weight / whole);
}

/// The state of a probe as it was shown in the frame before.
fn shown_before(index: u32) -> ProbeState {
    return probe_states[2u * probe_grids.old_states + index];
}

/// Whether light of the probe was shown in the frame before, and goes on evenly.
fn goes_on(before: ProbeState, cell: vec3<i32>) -> bool {
    return probe_grids.at_once == 0u && before.samples > 0.0 && all(before.cell == cell);
}

/// The light around which contrast changes nothing, as in `tonemapping.wgsl`.
const MIDDLE_GREY: f32 = 0.18;

/// What a stored light is multiplied by until it is in the picture.
fn exposure_of_picture() -> f32 {
    return PROBE_LIGHT_UNIT * probe_grids.exposure * probe_grids.picture * automatic.x;
}

/// What a picture without a tone curve holds for a light.
fn as_seen(light: vec3<f32>) -> vec3<f32> {
    let from_grey = max(light, vec3<f32>(0.0)) * exposure_of_picture() / MIDDLE_GREY;
    return pow(MIDDLE_GREY * pow(from_grey, vec3<f32>(probe_grids.contrast)), vec3<f32>(1.0 / 2.2));
}

fn from_seen(seen: vec3<f32>) -> vec3<f32> {
    let from_grey = pow(seen, vec3<f32>(2.2)) / MIDDLE_GREY;
    return pow(from_grey, vec3<f32>(1.0 / probe_grids.contrast)) * MIDDLE_GREY / exposure_of_picture();
}

/// How much larger a step may be for a light. A light above white can be seen on a dark surface,
/// which gives back a part of it: above half of white, the step that such a surface shows stays
/// the same when the step grows with the light.
fn room_for_step(seen: vec3<f32>) -> vec3<f32> {
    return max(vec3<f32>(1.0), 2.0 * seen);
}

/// `shown`, moved towards `measured` by no more than a step. All colours arrive together.
fn step_towards(shown: vec3<f32>, measured: vec3<f32>) -> vec3<f32> {
    let from_here = as_seen(shown);
    let way = as_seen(measured) - from_here;
    let steps = abs(way) / room_for_step(from_here);
    let longest = max(steps.x, max(steps.y, steps.z));
    if longest <= probe_grids.light_step {
        return measured;
    }
    return from_seen(from_here + way * (probe_grids.light_step / longest));
}

/// Where the shown light of a pixel is stored.
fn stored(index: u32, inside: vec2<u32>) -> u32 {
    return 3u * (index * PIXELS + inside.y * u32(PROBE_LIGHT_SIZE) + inside.x);
}

struct Way {
    new_part: f32,
    // Whether there is light to go towards, and light to go on from.
    measured: u32,
    shown: u32,
}

var<workgroup> way: Way;

// The probes around one that comes into use, whose light it starts from: a bit for each of the
// 27 places around it, and `FROM_GRID` or `FROM_COPY` if these are places there. 0 is none.
var<workgroup> around: u32;

// A probe of a volume that has no probe beside it in the volume starts from the grid.
const FROM_GRID: u32 = 0x08000000u;
// When the grid is another than before, its probes start from the one of the copy.
const FROM_COPY: u32 = 0x10000000u;
// A probe at a surface starts from the one beside it that `surface_beside` names, or the grid.
const FROM_BESIDE: u32 = 0x20000000u;

fn place_around(i: u32) -> vec3<i32> {
    return vec3<i32>(vec3<u32>(i % 3u, (i / 3u) % 3u, i / 9u)) - 1;
}

/// The probe of a cell of the grid, or of the volume that `index` belongs to, or none: the
/// number after the last.
fn probe_beside(index: u32, cell: vec3<i32>) -> u32 {
    var count = probe_grids.now.count;
    var first_cell = probe_grids.now.first_cell;
    var first = 0u;
    var wrapped = ((cell % count) + count) % count;
    if index >= VOLUME_PROBES_FROM {
        first_cell = vec3<i32>(0);
        wrapped = cell;
        for (var v = 0u; v < min(probe_grids.now.volume_count, MAX_PROBE_VOLUMES); v = v + 1u) {
            let volume = volume_at(v);
            let probes = u32(volume.count.x * volume.count.y * volume.count.z);
            if index >= volume.first_probe && index < volume.first_probe + probes {
                first = volume.first_probe;
                count = volume.count;
            }
        }
    }
    let inside = all(cell >= first_cell) && all(cell < first_cell + count);
    let probe = first + u32(wrapped.x + count.x * (wrapped.y + count.y * wrapped.z));
    return select(probe_grids.old_states, probe, inside);
}

/// Whether a probe that is shown sees a place that is `away` from it. Through a wall it does
/// not: a probe in a closed room must not start from the light outside.
fn sees(probe: u32, layer: i32, away: vec3<f32>) -> bool {
    let distance = length(away);
    let inner = PROBE_DEPTH_SIZE - 2.0;
    let unfolded = (oct_encode(away / max(distance, 1e-5)) * 0.5 + 0.5) * inner;
    let inside = vec2<u32>(min(unfolded, vec2<f32>(inner - 1.0))) + 1u;
    let tile = vec2<u32>(probe % PROBE_COLUMNS, probe / PROBE_COLUMNS) * u32(PROBE_DEPTH_SIZE);
    let seen = textureLoad(probe_depth, tile + inside, layer, 0).xy;
    return distance <= seen.x + sqrt(abs(seen.y - seen.x * seen.x));
}

/// Where a probe that comes into use stands.
fn new_place(index: u32) -> vec3<f32> {
    let now = probe_states[index];
    let place = probe_place(index);
    let old = probe_states[probe_grids.old_states + index];
    return probe_position(place, select(old.offset, now.offset, of_use(now, place.name)));
}

/// The cell of a grid whose probe is nearest to a place.
fn cell_at(place: vec3<f32>, spacing: f32) -> vec3<i32> {
    return vec3<i32>(round(place / spacing));
}

/// The way from a shown probe to a place.
fn way_from(probe: u32, place: vec3<f32>) -> vec3<f32> {
    return place - probe_position(probe_place(probe), shown_before(probe).offset);
}

/// The probes around `cell`, in the cage of the probe `beside`, that were shown in the frame
/// before and see `place`.
fn shown_around(beside: u32, cell: vec3<i32>, place: vec3<f32>) -> u32 {
    var found = 0u;
    for (var i = 0u; i < 27u; i = i + 1u) {
        let there = cell + place_around(i);
        let probe = probe_beside(beside, there);
        if probe >= probe_grids.old_states {
            continue;
        }
        let state = shown_before(probe);
        let layer = select(0, 1, (state.flags & READS_OLD_DEPTHS) != 0u);
        if goes_on(state, there) && sees(probe, layer, way_from(probe, place)) {
            found |= 1u << i;
        }
    }
    return found;
}

/// The probe of a cell of the grid of the copy. A cell outside gets one of another cell.
fn probe_of_copy(cell: vec3<i32>) -> u32 {
    let count = probe_grids.old.count;
    let wrapped = ((cell % count) + count) % count;
    return u32(wrapped.x + count.x * (wrapped.y + count.y * wrapped.z));
}

/// The way from the probe of a cell of the copy to a place.
fn way_from_copy(cell: vec3<i32>, place: vec3<f32>) -> vec3<f32> {
    let state = probe_states[probe_grids.old_states + probe_of_copy(cell)];
    return place - (vec3<f32>(cell) + state.offset) * probe_grids.old.spacing;
}

/// The probes of the copy around a place that see it.
fn copied_around(place: vec3<f32>) -> u32 {
    var found = 0u;
    for (var i = 0u; i < 27u; i = i + 1u) {
        let there = cell_at(place, probe_grids.old.spacing) + place_around(i);
        let probe = probe_of_copy(there);
        let state = probe_states[probe_grids.old_states + probe];
        let shown = (state.flags & 1u) != 0u && all(state.cell == there);
        if shown && sees(probe, 1, way_from_copy(there, place)) {
            found |= 1u << i;
        }
    }
    return found;
}

/// The light at a place from the probes that were found there. Close ones count more.
fn light_around(index: u32, inside: vec2<u32>, which: u32) -> vec3<f32> {
    if which == FROM_BESIDE {
        return kept_light(stored(beside_surface(index), inside));
    }
    let place = new_place(index);
    let from_copy = (which & FROM_COPY) != 0u;
    let from_grid = (which & FROM_GRID) != 0u;
    let beside = select(index, 0u, from_grid);
    let grid_cell = cell_at(place, select(probe_grids.now.spacing, probe_grids.old.spacing, from_copy));
    let cell = select(probe_place(index).cell, grid_cell, from_grid || from_copy);
    var sum = vec3<f32>(0.0);
    var weights = 0.0;
    for (var i = 0u; i < 27u; i = i + 1u) {
        if (which & (1u << i)) == 0u {
            continue;
        }
        let there = cell + place_around(i);
        var away = vec3<f32>(0.0);
        var light = vec3<f32>(0.0);
        if from_copy {
            away = way_from_copy(there, place);
            light = textureLoad(light_sets, pixel_of(probe_of_copy(there), inside), 1, 0).rgb;
        } else {
            let probe = probe_beside(beside, there);
            away = way_from(probe, place);
            light = kept_light(stored(probe, inside));
        }
        let weight = 1.0 / max(dot(away, away), 1e-4);
        sum += weight * light;
        weights += weight;
    }
    return sum / weights;
}

fn kept_light(place: u32) -> vec3<f32> {
    return vec3<f32>(shown_light[place], shown_light[place + 1u], shown_light[place + 2u]);
}

fn keep_light(place: u32, light: vec3<f32>) {
    shown_light[place] = light.r;
    shown_light[place + 1u] = light.g;
    shown_light[place + 2u] = light.b;
}

/// Whether a probe is one of those at surfaces.
fn is_at_surface(index: u32) -> bool {
    return surface_probes() > 0u && index >= VOLUME_PROBES_FROM + probe_grids.now.volume_probes;
}

/// The probe beside one at a surface. Without one, the number after the last.
fn beside_surface(index: u32) -> u32 {
    let beside = surface_beside(index - VOLUME_PROBES_FROM);
    return select(probe_grids.old_states, VOLUME_PROBES_FROM + beside, beside < SURFACE_PROBES);
}

/// Whether the probe beside one at a surface is shown, and sees `place`.
fn starts_beside(index: u32, place: vec3<f32>) -> bool {
    let beside = beside_surface(index);
    if beside >= probe_grids.old_states {
        return false;
    }
    let state = shown_before(beside);
    let layer = select(0, 1, (state.flags & READS_OLD_DEPTHS) != 0u);
    return goes_on(state, probe_place(beside).name) && sees(beside, layer, way_from(beside, place));
}

/// The probes that a probe starts from which comes into use in this frame, or 0.
fn comes_into_use(index: u32) -> u32 {
    let probe = probe_place(index);
    let shown = goes_on(shown_before(index), probe.name);
    if shown || probe_grids.at_once != 0u || shares_of(index).whole <= 0.0 {
        return 0u;
    }
    let place = new_place(index);
    if probe_grids.weight < 1.0 && !same_grid() {
        let copied = copied_around(place);
        if copied != 0u {
            return copied | FROM_COPY;
        }
    }
    let at_surface = is_at_surface(index);
    if at_surface && starts_beside(index, place) {
        return FROM_BESIDE;
    }
    var beside = 0u;
    if !at_surface {
        beside = shown_around(index, probe.cell, place);
    }
    if beside != 0u || index < VOLUME_PROBES_FROM {
        return beside;
    }
    let of_grid = shown_around(0u, cell_at(place, probe_grids.now.spacing), place);
    return select(0u, of_grid | FROM_GRID, of_grid != 0u);
}

/// Gives each probe that comes into use the light that is shown around it, before `mix_light`
/// changes that.
@compute @workgroup_size(8, 8)
fn start_light(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) inside: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
) {
    let index = probe_in_order(group.x);
    if local == 0u {
        around = comes_into_use(index);
    }
    let beside = workgroupUniformLoad(&around);
    if beside != 0u {
        keep_light(stored(index, inside.xy), light_around(index, inside.xy, beside));
    }
}

fn pixel_of(probe: u32, inside: vec2<u32>) -> vec2<u32> {
    let tile = vec2<u32>(probe % PROBE_COLUMNS, probe / PROBE_COLUMNS);
    return tile * u32(PROBE_LIGHT_SIZE) + inside;
}

@compute @workgroup_size(8, 8)
fn mix_light(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_id) inside: vec3<u32>,
    @builtin(local_invocation_index) local: u32,
) {
    let index = probe_in_order(group.x);
    if local == 0u {
        let shares = shares_of(index);
        let shown = goes_on(shown_before(index), probe_place(index).name) || comes_into_use(index) != 0u;
        way = Way(shares.new_part, u32(shares.whole > 0.0), u32(shown));
    }
    let probe = workgroupUniformLoad(&way);
    let pixel = pixel_of(index, inside.xy);
    let now = textureLoad(light_sets, pixel, 0, 0).rgb;
    let old = textureLoad(light_sets, pixel, 1, 0).rgb;
    let measured = min(mix(old, now, probe.new_part), vec3<f32>(65504.0));
    var light = measured;
    let place = stored(index, inside.xy);
    if probe.shown != 0u {
        let shown = kept_light(place);
        light = select(shown, step_towards(shown, measured), probe.measured != 0u);
        if probe.measured != 0u && any(light != measured) {
            atomicStore(&on_its_way, 1u);
        }
    }
    keep_light(place, light);
    textureStore(light_picture, pixel, vec4<f32>(light, 1.0));
}

/// The states of the shown set. `samples` holds how much a probe counts, from 0 to 1, and a flag
/// says whose depths it has. A probe that comes into use or falls out of it counts more or less
/// in each frame; the probes around it make up for the rest.
@compute @workgroup_size(64)
fn mix_states(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= measured_probes() {
        return;
    }
    let index = probe_in_order(id.x);
    let shares = shares_of(index);
    let cell = probe_place(index).name;
    let before = shown_before(index);
    let now = probe_states[index];
    let now_of_use = of_use(now, cell);
    var next = ProbeState(now.offset, shares.whole, cell, 0u);
    if probe_grids.at_once == 0u {
        let from_share = select(0.0, before.samples, goes_on(before, cell));
        next.samples = clamp(shares.whole, from_share - probe_grids.share_step, from_share + probe_grids.share_step);
    }
    if !now_of_use && shares.whole > 0.0 {
        next.offset = probe_states[probe_grids.old_states + index].offset;
        next.flags = READS_OLD_DEPTHS;
    } else if !now_of_use {
        // It still counts for a while, with what it saw from there.
        next.offset = before.offset;
        next.flags = before.flags & READS_OLD_DEPTHS;
    }
    if next.samples != shares.whole {
        atomicStore(&on_its_way, 1u);
    }
    next.flags |= select(0u, 1u, next.samples > 0.0);
    probe_states[2u * probe_grids.old_states + index] = next;
}
