// The base brightness of the picture for local exposure (ADR-0125): a bilateral grid
// (Chen, Paris and Durand 2007) and a wide blur of the brightness.
//
// `gather` counts the brightness of the pixels of each cell of the picture in bins of stops.
// A pixel adds to the two bins around its brightness, by how close it is to each. `blur`
// smooths the grid a little across cells and bins, and `wide` blurs the brightness of whole
// cells over a larger distance. Both store a sum of stops and a sum of weights, so that a
// filter between cells reads their average.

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
// The same summed over the bins of each cell
@group(0) @binding(3) var<storage, read_write> columns: array<vec2<f32>>;
@group(0) @binding(4) var grid: texture_storage_3d<rgba16float, write>;
@group(0) @binding(5) var wide_blur: texture_storage_2d<rgba16float, write>;
// The grid between two steps of the blur
@group(0) @binding(6) var<storage, read_write> spare: array<vec2<f32>>;

var<workgroup> sums: array<atomic<u32>, DEPTH>;
var<workgroup> weights: array<atomic<u32>, DEPTH>;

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
    if bin == 0u {
        var total = vec2<f32>(0.0);
        for (var b = 0u; b < DEPTH; b += 1u) {
            total += vec2<f32>(
                f32(atomicLoad(&sums[b])) / STOP_UNIT,
                f32(atomicLoad(&weights[b])),
            ) * norm;
        }
        columns[cell_index(cell)] = total;
    }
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
// highlight and narrower than a window that fills a tenth of the picture.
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
            total += weight * columns[cell_index(vec2<u32>(at))];
        }
    }
    textureStore(wide_blur, id.xy, vec4<f32>(total, 0.0, 1.0));
}
