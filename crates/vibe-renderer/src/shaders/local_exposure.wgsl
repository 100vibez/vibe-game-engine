// The base brightness of the picture for local exposure (ADR-0125): a bilateral grid
// (Chen, Paris and Durand 2007) and a wide blur of the brightness.
//
// `gather` counts the brightness of the pixels of each cell of the picture in bins of stops.
// A pixel adds to the two bins around its brightness, by how close it is to each. `blur`
// smooths the grid a little across cells and bins, and `wide` blurs the brightness of whole
// cells over a larger distance. Both store a sum of stops and a sum of weights, so that a
// filter between cells reads their average. `gather` also finds the level of each cell, the
// brightness of its brightest fifth, and `wide` the level of the bright region around each
// cell, from which the tone mapping keeps the contrast inside such a region.

// Cells across and down the picture, and bins of each cell. As in `local_exposure.rs`.
const WIDTH: u32 = 64u;
const HEIGHT: u32 = 32u;
const DEPTH: u32 = 64u;
// Brightness of the first and the last bin, in stops of the light of the picture
const DARKEST: f32 = -14.0;
const BRIGHTEST: f32 = 14.0;
// Every how many pixels one counts, in both directions
const STEP: u32 = 2u;
// Fixed point of the sums in a group: weights in 1/256, stops in 1/16
const WEIGHT_UNIT: f32 = 256.0;
const STOP_UNIT: f32 = 16.0;
const LUMA = vec3<f32>(0.2126, 0.7152, 0.0722);
// The level of a cell: the brightness that this part of its pixels reaches or exceeds
const LEVEL_PART: f32 = 0.2;
// The level of the region around a cell: a soft maximum of the levels of the cells around
// it, weighed by a Gaussian of LEVEL_CELLS cells over LEVEL_REACH, as soft as LEVEL_SOFTNESS
// stops
const LEVEL_CELLS: f32 = 1.5;
const LEVEL_REACH: i32 = 5;
const LEVEL_SOFTNESS: f32 = 0.5;

struct Params {
    // Pixels of the picture
    size: vec2<u32>,
    _padding: vec2<u32>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var picture: texture_2d<f32>;
// Each bin: sum of weight times stops above DARKEST (x) and sum of weights (y), for each
// pixel counted. Bins of a cell follow each other.
@group(0) @binding(2) var<storage, read_write> cells: array<vec2<f32>>;
// The same summed over the bins of each cell (xy), and the level of the cell (z), in stops
// above DARKEST
@group(0) @binding(3) var<storage, read_write> columns: array<vec4<f32>>;
@group(0) @binding(4) var grid: texture_storage_3d<rgba16float, write>;
@group(0) @binding(5) var wide_blur: texture_storage_2d<rgba16float, write>;
// The grid between two steps of the blur
@group(0) @binding(6) var<storage, read_write> spare: array<vec2<f32>>;

var<workgroup> sums: array<atomic<u32>, DEPTH>;
var<workgroup> weights: array<atomic<u32>, DEPTH>;
// The sums of each bin and of the brighter ones, while they are added up, and the level of
// the cell
var<workgroup> above: array<vec2<f32>, DEPTH>;
var<workgroup> cell_level: f32;

fn cell_index(cell: vec2<u32>) -> u32 {
    return cell.y * WIDTH + cell.x;
}

fn bin_index(cell: vec2<u32>, bin: u32) -> u32 {
    return cell_index(cell) * DEPTH + bin;
}

fn add(bin: u32, weight: f32, stops: f32) {
    let w = u32(weight * WEIGHT_UNIT + 0.5);
    atomicAdd(&weights[bin], w);
    atomicAdd(&sums[bin], u32(f32(w) * stops * STOP_UNIT + 0.5));
}

// One group for each cell, one thread for each bin.
@compute @workgroup_size(64)
fn gather(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) bin: u32) {
    atomicStore(&sums[bin], 0u);
    atomicStore(&weights[bin], 0u);
    workgroupBarrier();
    let cell = group.xy;
    let low = cell * params.size / vec2<u32>(WIDTH, HEIGHT);
    let high = (cell + 1u) * params.size / vec2<u32>(WIDTH, HEIGHT);
    let samples = (max(high, low + 1u) - low + STEP - 1u) / STEP;
    let count = samples.x * samples.y;
    for (var k = bin; k < count; k += DEPTH) {
        let pixel = min(low + vec2<u32>(k % samples.x, k / samples.x) * STEP, params.size - 1u);
        let light = dot(textureLoad(picture, vec2<i32>(pixel), 0).rgb, LUMA);
        let stops = clamp(log2(max(light, exp2(DARKEST))), DARKEST, BRIGHTEST) - DARKEST;
        let place = stops / (BRIGHTEST - DARKEST) * f32(DEPTH - 1u);
        let below = min(u32(place), DEPTH - 1u);
        let part = place - f32(below);
        add(below, 1.0 - part, stops);
        add(min(below + 1u, DEPTH - 1u), part, stops);
    }
    workgroupBarrier();
    // Per pixel counted, so that the grid does not depend on the size of the picture.
    let norm = 1.0 / (WEIGHT_UNIT * f32(max(count, 1u)));
    let value = vec2<f32>(
        f32(atomicLoad(&sums[bin])) / STOP_UNIT,
        f32(atomicLoad(&weights[bin])),
    ) * norm;
    cells[bin_index(cell, bin)] = value;
    let total = cell_sums(bin, value);
    if bin == 0u {
        columns[cell_index(cell)] = vec4<f32>(total, cell_level, 0.0);
    }
}

// The sums of the bins of the cell, from the sums `value` of each thread's bin, and its level
// in `cell_level`: the brightness of the bin in which the brightest LEVEL_PART of its pixels
// end, the brightest part of the cell that is not a small highlight. The sums of each bin and
// of every brighter one are found in log2(DEPTH) steps, all threads at once.
fn cell_sums(bin: u32, value: vec2<f32>) -> vec2<f32> {
    if bin == 0u {
        cell_level = 0.0;
    }
    above[bin] = value;
    workgroupBarrier();
    for (var step = 1u; step < DEPTH; step *= 2u) {
        var sum = above[bin];
        if bin + step < DEPTH {
            sum += above[bin + step];
        }
        workgroupBarrier();
        above[bin] = sum;
        workgroupBarrier();
    }
    let total = above[0];
    let from_next = select(0.0, above[min(bin + 1u, DEPTH - 1u)].y, bin + 1u < DEPTH);
    let enough = LEVEL_PART * total.y;
    if value.y > 0.0 && above[bin].y >= enough && from_next < enough {
        cell_level = value.x / value.y;
    }
    workgroupBarrier();
    return total;
}

// A Gaussian blur of the grid, one axis after the other: 1 cell across the picture (`blur_x`,
// `blur_y`), and 2.5 bins (1.1 stops) of brightness (`blur_z`), so that detail of a stop or
// so stays detail on a base, while regions several stops apart, such as a window and the
// wall around it, keep bases of their own.

fn inside(id: vec3<u32>) -> bool {
    return all(id < vec3<u32>(WIDTH, HEIGHT, DEPTH));
}

fn bin_at(at: vec3<i32>) -> u32 {
    let most = vec3<i32>(i32(WIDTH) - 1, i32(HEIGHT) - 1, i32(DEPTH) - 1);
    let place = vec3<u32>(clamp(at, vec3<i32>(0), most));
    return bin_index(place.xy, place.z);
}

@compute @workgroup_size(4, 4, 4)
fn blur_x(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) {
        return;
    }
    var total = vec2<f32>(0.0);
    for (var d = -2; d <= 2; d += 1) {
        total += exp(-f32(d * d) / 2.0) * cells[bin_at(vec3<i32>(id) + vec3<i32>(d, 0, 0))];
    }
    spare[bin_index(id.xy, id.z)] = total;
}

@compute @workgroup_size(4, 4, 4)
fn blur_y(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) {
        return;
    }
    var total = vec2<f32>(0.0);
    for (var d = -2; d <= 2; d += 1) {
        total += exp(-f32(d * d) / 2.0) * spare[bin_at(vec3<i32>(id) + vec3<i32>(0, d, 0))];
    }
    cells[bin_index(id.xy, id.z)] = total;
}

@compute @workgroup_size(4, 4, 4)
fn blur_z(@builtin(global_invocation_id) id: vec3<u32>) {
    if !inside(id) {
        return;
    }
    var total = vec2<f32>(0.0);
    for (var d = -4; d <= 4; d += 1) {
        total += exp(-f32(d * d) / 12.5) * cells[bin_at(vec3<i32>(id) + vec3<i32>(0, 0, d))];
    }
    textureStore(grid, id, vec4<f32>(total, 0.0, 1.0));
}

// The brightness of whole cells, blurred with a Gaussian of 1.5 cells, wider than a small
// highlight and narrower than a window that fills a tenth of the picture (xy), and the level
// of the region around each cell (z).
@compute @workgroup_size(8, 8)
fn wide(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= vec2<u32>(WIDTH, HEIGHT)) {
        return;
    }
    let reach = 4;
    var total = vec2<f32>(0.0);
    for (var dy = -reach; dy <= reach; dy += 1) {
        for (var dx = -reach; dx <= reach; dx += 1) {
            let at = vec2<i32>(id.xy) + vec2<i32>(dx, dy);
            if any(at < vec2<i32>(0)) || any(at >= vec2<i32>(i32(WIDTH), i32(HEIGHT))) {
                continue;
            }
            let weight = exp(-f32(dx * dx + dy * dy) / 4.5);
            total += weight * columns[cell_index(vec2<u32>(at))].xy;
        }
    }
    textureStore(wide_blur, id.xy, vec4<f32>(total, region_level(id.xy), 1.0));
}

/// The level of the region around `cell`, in stops above DARKEST: a soft maximum of the
/// levels of the cells around it (the logarithm of a weighed mean of powers), which follows
/// the brightest large region nearby and changes smoothly across the picture. Inside a
/// window it is the street's level; on the wall around it, it falls off with distance.
fn region_level(cell: vec2<u32>) -> f32 {
    let top = columns[cell_index(cell)].z;
    var sum = 0.0;
    var weights = 0.0;
    for (var dy = -LEVEL_REACH; dy <= LEVEL_REACH; dy += 1) {
        for (var dx = -LEVEL_REACH; dx <= LEVEL_REACH; dx += 1) {
            let at = vec2<i32>(cell) + vec2<i32>(dx, dy);
            if any(at < vec2<i32>(0)) || any(at >= vec2<i32>(i32(WIDTH), i32(HEIGHT))) {
                continue;
            }
            let weight = exp(-f32(dx * dx + dy * dy) / (2.0 * LEVEL_CELLS * LEVEL_CELLS));
            let level = columns[cell_index(vec2<u32>(at))].z;
            // Relative to the cell's own level, so that the powers stay within a float
            sum += weight * exp2((level - top) / LEVEL_SOFTNESS);
            weights += weight;
        }
    }
    return top + LEVEL_SOFTNESS * log2(sum / weights);
}
